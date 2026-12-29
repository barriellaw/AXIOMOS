//! What the watcher does when: who starts, who is tried again, who is given up, and what whoever asks hears. `docs/specs/63-services.md` has the
//! rules. Nothing here makes a system call: `main.rs` says what happened and does what it is told, so `tests/services.rs` can try a week in a second.
//! A service, a file or somebody who asks may be anything. None of them can make this panic, go on for ever, or run a service twice.

use std::collections::{BTreeMap, BTreeSet};
use super::read::{self, Again, Past, Refused, Service, Socket, When, Whose};

/// Milliseconds since the start, for waiting, and seconds since 1970, for writing down.
#[derive(Clone, Copy, Debug)]
pub struct Now { pub ms: u64, pub clock: i64 }
impl Now { fn shift(self) -> i64 { self.clock.saturating_sub((self.ms / 1000) as i64) } }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State { On, /** For another one, until it is ready, between two tries, or a job for its time. */ Waiting, Off, Ended, GivenUp }
/// How a service's main program ended, or that it couldn't be started, and why.
#[derive(Clone, Debug, PartialEq)]
pub enum End { Code(i32), Signal(i32), Cannot(String) }
/// What `main.rs` is to do, in this order. A number stays the same service's for as long as the watcher runs.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Open(usize), Shut(usize), Start(usize), /** To its whole group. */ Signal(usize, i32), Log(usize, String), /** A title and a text. */ Notice(String, String),
    /** Write `state` down. */ Remember, /** Read the folders, then call `read_again`. */ Read,
    /** To whom, whether it was done, and what to say. */ Answer(u64, bool, Vec<String>), List(u64), /** Nothing runs any more. */ Gone,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub i: usize, pub name: String, pub state: State, /** Since when. */ pub since: i64, pub whose: Whose, pub says: String, /** When it runs next, for a job. */ pub next: Option<i64> }

/// How long a service has to say that it is ready, and how long to end when it is asked to.
const SILENT: u64 = 30_000;
const PATIENCE: u64 = 10_000;
/// Whoever ran this long wasn't a failure, and this many failures in a row are enough.
const LONG: u64 = 60_000;
const TRIES: u32 = 6;
/// How long a mistake that was put right in a file may stay unnoticed.
const LOOK: u64 = 600_000;
/// How many services that aren't there now are remembered.
const STRANGERS: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
enum Then { Nothing, Start, /** What `again` says, after this end. */ Judge(End, /** Whether it ran for long. */ bool) }
#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Idle, /** Until those in `after` are there. */ Held, /** Until then, before the next try. */ Pause(u64),
    /** `ready` is since when; `until` is when silence is too much. */ Runs { ready: Option<u64>, until: Option<u64> },
    /** On its way out: when it gets signal 9, whether the main program is gone, and what comes after the last of its group. */ Goes { kill: u64, main: bool, then: Then },
}
struct Run {
    s: Service, /** Its file has changed. This counts from the next start. */ new: Option<Service>, /** Whether there is a file for it that can be used. */ here: bool, /** Somebody took its file away, which is more than a mistake in it. */ gone: bool, /** It is in a circle: why it can't start. */ stuck: Option<String>,
    choice: Option<bool>, past: Past, result: String, since: i64, phase: Phase, tries: u32, given_up: bool, open: bool, notes: Vec<String>,
    /** When a job runs next. Never one that has passed while it runs. */ due: Option<i64>, /** Its log says already that a time came during this run. */ late: bool, /** So was the run before: whoever was told once needn't hear it every hour. */ lost: bool,
}
impl Run {
    /// What its file says now.
    fn file(&self) -> &Service { self.new.as_ref().unwrap_or(&self.s) }
    /// What is remembered of when it runs: `off` says that no time counts.
    /// A time of the day goes with the clocks it was meant by, `mark`: where others hold, it was never missed.
    fn seen(&self, mark: &str) -> String {
        if self.gone { return "-".into(); }
        if self.file().timed() && !self.on() { return "off".into(); }
        word(self.file().when) + if matches!(self.file().when, When::Day(_) | When::Week(..)) { mark } else { "" }
    }
    fn is_due(&self, now: Now) -> bool { matches!(self.phase, Phase::Idle | Phase::Pause(_)) && self.due.is_some_and(|t| t <= now.clock) }
    fn on(&self) -> bool { let s = self.file(); self.choice.filter(|_| s.stays_on.is_none()).unwrap_or(s.on) }
    fn state(&self) -> State {
        match &self.phase {
            Phase::Held | Phase::Pause(_) | Phase::Runs { ready: None, .. } => State::Waiting,
            Phase::Runs { .. } | Phase::Goes { then: Then::Nothing, .. } => State::On,
            Phase::Goes { .. } => State::Waiting,
            Phase::Idle if self.given_up => State::GivenUp,
            Phase::Idle if !self.on() => State::Off,
            Phase::Idle if self.stuck.is_none() && self.file().timed() => State::Waiting,
            Phase::Idle => if self.stuck.is_some() { State::GivenUp } else { State::Ended },
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Want { Runs, Gone }
struct Line { choice: Option<bool>, past: Past, result: String, when: String }
#[derive(Default)]
pub struct Watch { /** The rules that clocks here follow, as `zone.rs` reads them. */ zone: Vec<u8>, all: Vec<Run>, order: Vec<usize>, refused: Vec<Refused>, circles: Vec<String>, /** By whether they are a person's, and their names. */ strangers: BTreeMap<(bool, String), Line>, ran: BTreeSet<String>, asks: Vec<(u64, usize, Want)>, /** Asked, and to be done once the folders are read. */ first: Vec<(u64, String, String)>, leaving: bool, gone: bool, /** A job's time has come, and the folders are being read before it begins. */ due: bool, /** When to look whether what was wrong with a file has been put right. */ look: Option<u64>, /** The last time that clocks showed, and how far that is from the time since the start. */ clock: (i64, i64) }

impl Watch {
    /// `state` is what `state` gave the last time, for a person's as the second. `ran` names those that ran since AXIOM started, when only the watcher starts again.
    pub fn new(all: Vec<Service>, refused: Vec<Refused>, state: [&str; 2], ran: &str, zone: Vec<u8>, now: Now) -> (Watch, Vec<Do>) {
        let mut w = Watch { zone, clock: (now.clock, now.shift()), ..Watch::default() };
        for (person, state) in [false, true].into_iter().zip(state) {
            let most = w.strangers.len() + STRANGERS;
            for l in state.lines() { if w.strangers.len() < most && let Some((name, l)) = line(l) { w.strangers.entry((person, name)).or_insert(l); } }
        }
        w.ran = ran.lines().map(String::from).collect();
        let d = w.read_again(all, refused, now);
        w.ran.clear();
        (w, d)
    }
    /// Every folder was read at the start. Whoever has no file there any more has missed nothing if it comes back one day.
    pub fn gone(&mut self) -> Vec<Do> {
        let mut d = vec![];
        for ((_, name), l) in &mut self.strangers { if l.when != "-" && !self.refused.iter().any(|r| r.name == *name) { l.when = "-".into(); d = vec![Do::Remember]; } }
        d
    }
    /// Tells the rules that clocks here follow from others, in what is remembered.
    fn mark(&self) -> String {
        if self.zone.is_empty() { return String::new(); }
        format!("-{:08x}", super::zone::lasting(&self.zone).iter().fold(0x811C_9DC5u32, |h, b| (h ^ *b as u32).wrapping_mul(0x0100_0193)))
    }
    /// Clocks here follow other rules from now on. A time that has passed by the new ones wasn't missed, and none comes twice.
    pub fn moved(&mut self, zone: Vec<u8>, now: Now) -> Vec<Do> {
        let mut d = vec![];
        if zone == self.zone { return d; }
        self.zone = zone;
        for i in 0..self.all.len() {
            if !matches!(self.all[i].file().when, read::When::Day(_) | read::When::Week(..)) { continue; }
            self.all[i].past.since = now.clock;
            self.plan(i, now, &mut d);
            d.push(Do::Remember);
        }
        d
    }
    /// The folders were read. What runs is left alone, unless its file is gone.
    pub fn read_again(&mut self, all: Vec<Service>, refused: Vec<Refused>, now: Now) -> Vec<Do> {
        let (mut d, mut turned, mark) = (vec![], false, self.mark());
        // A person's isn't the administrator's of the same name: neither its `off` nor its last start goes with the name.
        let key = |s: &Service| (s.whose == Whose::Person, s.name.clone());
        let known: BTreeMap<(bool, String), usize> = self.all.iter().enumerate().map(|(i, r)| (key(&r.s), i)).collect();
        let (there, names): (BTreeSet<(bool, String)>, BTreeSet<String>) = (all.iter().map(key).collect(), all.iter().map(|s| s.name.clone()).collect());
        let broken: BTreeSet<&str> = refused.iter().map(|r| &r.name[..]).filter(|n| !names.contains(*n)).collect();
        let mut fresh = vec![];
        for s in all {
            let Some(&i) = known.get(&key(&s)) else {
                let old = self.strangers.remove(&key(&s)).unwrap_or(Line { choice: None, past: Past { since: now.clock, start: None, end: None }, result: "-".into(), when: String::new() });
                let (past, lost) = (read::settled(old.past, now.clock), s.timed() && old.result == LOST);
                fresh.push(self.all.len());
                let mut r = Run { s, new: None, here: true, gone: false, stuck: None, choice: old.choice, past, result: old.result, since: now.clock, phase: Phase::Idle, tries: 0, given_up: lost, open: false, notes: vec![], due: None, late: false, lost };
                // Another time than the one that was last seen, or it was off then: that one wasn't missed.
                if r.s.timed() && old.when != r.seen(&mark) { r.past.since = now.clock; }
                self.all.push(r);
                continue;
            };
            let r = &mut self.all[i];
            let back = !std::mem::replace(&mut r.here, true);
            if back { fresh.push(i); }
            let (was, old) = (r.file().timed(), r.seen(&mark));
            r.gone = false;
            // From now on it runs all the time, and nothing else would ever start it.
            if was && !s.timed() && r.phase == Phase::Idle { fresh.push(i); }
            let waits = !was && s.timed() && matches!(r.phase, Phase::Held | Phase::Pause(_));
            r.new = (s != r.s).then_some(s);
            if r.file().timed() && r.seen(&mark) != old { r.past.since = now.clock; turned = true; }
            if waits { self.idle(i, now, &mut d); }
            if self.all[i].phase == Phase::Idle { self.take_new(i, &mut d); }
        }
        for i in 0..self.all.len() {
            let r = &mut self.all[i];
            if there.contains(&key(&r.s)) { continue; }
            if !broken.contains(&r.s.name[..]) && !std::mem::replace(&mut r.gone, true) { d.push(Do::Remember); }
            if !r.here { continue; }
            // One with a mistake in its file goes on, but isn't started again.
            r.here = false;
            if !broken.contains(&r.s.name[..]) { self.stop(i, Then::Nothing, now, &mut d); } else if matches!(r.phase, Phase::Held | Phase::Pause(_)) { self.idle(i, now, &mut d); }
        }
        self.refused = refused;
        self.sort();
        // Whom it waits for waits for it by now.
        for i in 0..self.all.len() { if self.all[i].stuck.is_some() && matches!(self.all[i].phase, Phase::Held | Phase::Pause(_)) { self.idle(i, now, &mut d); } }
        if !self.leaving {
            // A port is held whether its service is on or not: whoever else sat there would be trusted (76).
            // Whoever starts only later, or not again, has nobody yet who would answer at any other socket.
            let begins: Vec<usize> = fresh.iter().copied().filter(|i| { let r = &self.all[*i]; r.on() && (r.s.when == When::Always || !r.s.timed() && !self.ran.contains(&r.s.name)) }).collect();
            for i in 0..self.all.len() { let r = &self.all[i]; if r.here && r.stuck.is_none() && (begins.contains(&i) || matches!(r.s.socket, Some(Socket::Port(_)))) { self.open(i, &mut d); } }
            for i in begins { self.wish(i, now); }
            for i in 0..self.all.len() { self.plan(i, now, &mut d); }
            if std::mem::take(&mut self.due) {
                for i in 0..self.all.len() {
                    if !self.all[i].is_due(now) { continue; }
                    // What comes between two tries counts them on, or a short job that always fails would never be given up.
                    if let Phase::Pause(_) = self.all[i].phase { self.all[i].phase = Phase::Idle; } else { self.all[i].tries = 0; }
                    self.wish(i, now);
                    self.plan(i, now, &mut d);
                }
            }
            self.pump(now, &mut d);
        }
        self.look = (!self.refused.is_empty() || !self.circles.is_empty()).then_some(now.ms.saturating_add(LOOK));
        if !fresh.is_empty() || turned { d.push(Do::Remember); }
        for (who, what, name) in std::mem::take(&mut self.first) { 
            // One that was only now put in is on its way already.
            let what = if what == "again" && fresh.iter().any(|i| self.all[*i].s.name == name && !self.all[*i].s.timed()) { "start" } else { &what };
            self.order_to(who, what, &name, now, &mut d);
        }
        self.over(&mut d);
        d
    }
    /// The program is there. One that doesn't say when it is ready is ready now.
    pub fn started(&mut self, i: usize, now: Now) -> Vec<Do> {
        let mut d = vec![];
        let Some(r) = self.all.get_mut(i) else { return d };
        if !matches!(r.phase, Phase::Runs { .. }) { return d; }
        // That of a job was written down when its run began: its tries don't count.
        if !r.s.timed() { (r.past.start, r.past.end) = (Some(now.clock), None); }
        let own = r.s.says_so;
        d.extend([Do::Log(i, "started".into()), Do::Remember]);
        if !own { d.extend(self.ready(i, now)); }
        d
    }
    pub fn ready(&mut self, i: usize, now: Now) -> Vec<Do> {
        let mut d = vec![];
        let Some(r) = self.all.get_mut(i) else { return d };
        let Phase::Runs { ready: ready @ None, until } = &mut r.phase else { return d };
        (*ready, *until) = (Some(now.ms), None);
        r.since = now.clock;
        self.tell(i, Want::Runs, true, |n| format!("{n} runs."), &mut d);
        self.pump(now, &mut d);
        d
    }
    /// The main program ended, or never began.
    pub fn ended(&mut self, i: usize, how: End, now: Now) -> Vec<Do> {
        let mut d = vec![];
        let Some(r) = self.all.get_mut(i) else { return d };
        let (kind, said) = match &how { End::Code(n) => (n.to_string(), format!("ended with {n}")), End::Signal(n) => (format!("signal-{n}"), format!("ended by signal {n}")), End::Cannot(why) => ("cannot".into(), format!("couldn't start: {why}")) };
        // In the log before anybody is told to look there.
        let log = Do::Log(i, said.clone());
        match &mut r.phase {
            // Nobody asked for this, so what it left behind would only be in the way.
            Phase::Runs { ready, .. } => {
                let long = ready.is_some_and(|t| now.ms.saturating_sub(t) >= LONG);
                r.phase = Phase::Goes { kill: now.ms.saturating_add(1000), main: true, then: Then::Judge(how.clone(), long) };
                d.extend([log, Do::Signal(i, 9)]);
                let more = if matches!(how, End::Cannot(_)) { said.clone() } else { format!("{said}. Type \"services log {}\" to see what it said.", r.s.name) };
                self.tell(i, Want::Runs, false, |n| format!("{n} {more}"), &mut d);
            }
            Phase::Goes { main: main @ false, .. } => { *main = true; d.push(log); }
            _ => return d,
        }
        let r = &mut self.all[i];
        (r.past.end, r.result) = (Some(now.clock), kind);
        d.push(Do::Remember);
        d
    }
    /// Nobody is left of its group.
    pub fn empty(&mut self, i: usize, now: Now) -> Vec<Do> {
        let mut d = vec![];
        let Some(r) = self.all.get_mut(i) else { return d };
        let Phase::Goes { main: true, then, .. } = &r.phase else { return d };
        let then = then.clone();
        let (back, was, job) = (r.here && r.stuck.is_none(), r.s.timed(), r.file().timed());
        match then {
            // Its file has turned one kind into the other meanwhile. A job waits for its time now, and what is no job any more runs all the time.
            Then::Judge(..) if back && was != job => { self.idle(i, now, &mut d); if was && self.all[i].on() { self.wish(i, now); } }
            Then::Start if back => { r.phase = Phase::Idle; self.tell(i, Want::Gone, true, |n| format!("{n} has ended."), &mut d); self.wish(i, now); }
            Then::Judge(how, long) if back && match r.s.again { Again::Always => true, Again::OnFailure => how != End::Code(0), Again::Never => false } => {
                // What isn't to run for ever would otherwise fail for ever, if only each run took long enough.
                r.tries = if long && (r.s.when == When::Always || r.s.again == Again::Always) { 0 } else { r.tries + 1 };
                if r.tries >= TRIES {
                    r.given_up = true;
                    if job { r.result = LOST.into(); d.push(Do::Remember); }
                    let told = std::mem::replace(&mut r.lost, true) && job;
                    let mut name = r.s.name.clone();
                    if let Some(c) = name.get_mut(..1) { c.make_ascii_uppercase(); }
                    d.push(Do::Log(i, if job { format!("given up until its next time: it failed {TRIES} times in a row") } else if r.s.when == When::Always { format!("given up: it ended {TRIES} times in a row within a minute") } else { format!("given up: it failed {TRIES} times in a row") }));
                    let (title, text) = if job { (format!("{name} failed"), format!("{name} failed {TRIES} times in a row. AXIOM tries again at its next time.")) } else { (format!("{name} stopped working"), format!("{name} stopped working and couldn't be started again.")) };
                    if r.s.whose == Whose::Axiom && !told { d.push(Do::Notice(title, format!("{text} {}", r.s.if_off.as_deref().unwrap_or("")).trim_end().into())); }
                    self.idle(i, now, &mut d);
                } else {
                    let wait = 1u64 << r.tries.saturating_sub(1);
                    r.phase = Phase::Pause(now.ms.saturating_add(wait * 1000));
                    r.since = now.clock;
                    d.push(Do::Log(i, format!("starts again in {wait} second{}", if wait == 1 { "" } else { "s" })));
                }
            }
            _ => { r.lost = false; self.idle(i, now, &mut d); }
        }
        self.plan(i, now, &mut d);
        self.pump(now, &mut d);
        self.over(&mut d);
        d
    }
    pub fn tick(&mut self, now: Now) -> Vec<Do> {
        let mut d = vec![];
        let old = std::mem::replace(&mut self.clock, (now.clock, now.shift()));
        // Somebody set the clock, or it has become one that can be believed.
        if old.1.abs_diff(self.clock.1) > 2 || old.0 < read::SET && now.clock >= read::SET {
            for i in 0..self.all.len() {
                let past = read::settled(self.all[i].past, now.clock);
                if past != self.all[i].past { self.all[i].past = past; d.push(Do::Remember); }
                self.all[i].due = None;
                self.plan(i, now, &mut d);
            }
        }
        for i in 0..self.all.len() {
            // Somebody may have deleted its file, or changed what it does, without a word. `read_again` begins it.
            if self.all[i].is_due(now) { if !std::mem::replace(&mut self.due, true) { d.push(Do::Read); } continue; }
            if self.all[i].due.is_some_and(|t| t <= now.clock) { self.plan(i, now, &mut d); }
            match &mut self.all[i].phase {
                Phase::Pause(t) if *t <= now.ms => self.start(i, now, &mut d),
                Phase::Runs { until: Some(t), .. } if *t <= now.ms => {
                    d.push(Do::Log(i, format!("It didn't say within {} seconds that it is ready.", SILENT / 1000)));
                    self.tell(i, Want::Runs, false, |n| format!("{n} didn't say within {} seconds that it is ready.", SILENT / 1000), &mut d);
                    // What it ends with now says nothing: it counts as a failure whatever that is.
                    self.stop(i, Then::Judge(End::Signal(15), false), now, &mut d);
                }
                Phase::Goes { kill, .. } if *kill <= now.ms => { *kill = now.ms.saturating_add(1000); d.push(Do::Signal(i, 9)); }
                _ => {}
            }
        }
        if !self.leaving && self.look.is_some_and(|t| t <= now.ms) { self.look = None; d.push(Do::Read); }
        self.pump(now, &mut d);
        d
    }
    /// When `tick` has something to do. While a job is on that is a minute away at most: nobody says when the clock was set.
    pub fn next(&self, now: Now) -> Option<u64> {
        let phase = |r: &Run| match &r.phase { Phase::Pause(t) | Phase::Runs { until: Some(t), .. } | Phase::Goes { kill: t, .. } => Some(*t), _ => None };
        let job = |r: &Run| (!self.leaving && r.here && r.on() && r.file().timed() && r.stuck.is_none()).then(|| now.ms.saturating_add(r.due.map_or(60, |t| t.saturating_sub(now.clock).clamp(0, 60)) as u64 * 1000));
        self.all.iter().flat_map(|r| [phase(r), job(r)]).flatten().chain(self.look.filter(|_| !self.leaving)).min()
    }
    /// AXIOM turns off: everybody is asked to end at the same time, or a few who don't would take too long.
    pub fn leave(&mut self, now: Now) -> Vec<Do> {
        let mut d = vec![];
        if std::mem::replace(&mut self.leaving, true) { return d; }
        for i in 0..self.all.len() { self.stop(i, Then::Nothing, now, &mut d); self.all[i].due = None; }
        for who in std::mem::take(&mut self.asks).into_iter().map(|a| a.0).chain(std::mem::take(&mut self.first).into_iter().map(|a| a.0)) { d.push(Do::Answer(who, false, vec![OFF.into()])); }
        self.over(&mut d);
        d
    }
    /// One line of somebody who asks.
    pub fn asked(&mut self, who: u64, line: &str, now: Now) -> Vec<Do> {
        let mut words = line.split_whitespace();
        let (what, name) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let no = |s: String| vec![Do::Answer(who, false, vec![s])];
        match what {
            "list" => return vec![Do::List(who)],
            "start" | "stop" | "again" | "on" | "off" => {}
            _ => return no(format!("\"{}\" isn't something services can do.", read::short(what))),
        }
        if name.is_empty() { return no(format!("A service's name is missing after \"{what}\".")); }
        if !read::named(name) { return no(format!("\"{}\" can't be a service's name.", read::short(name))); }
        if words.next().is_some() { return no(format!("There is something behind the name \"{name}\".")); }
        if self.leaving { return no(OFF.into()); }
        if matches!(what, "again" | "on" | "off") { self.first.push((who, what.into(), name.into())); return vec![Do::Read]; }
        let mut d = vec![];
        self.order_to(who, what, name, now, &mut d);
        d
    }
    /// Whoever asked has gone.
    pub fn forget(&mut self, who: u64) { self.asks.retain(|a| a.0 != who); self.first.retain(|a| a.0 != who); }
    pub fn service(&self, i: usize) -> &Service { &self.all[i].s }
    pub fn rows(&self) -> Vec<Row> { self.all.iter().enumerate().filter(|(_, r)| r.here || r.phase != Phase::Idle).map(|(i, r)| Row { i, name: r.s.name.clone(), state: r.state(), since: r.since, whose: r.s.whose, says: r.s.says.clone(), next: r.due }).collect() }
    /// What isn't used, and why.
    pub fn refused(&self) -> Vec<String> { self.refused.iter().map(|r| r.why.clone()).chain(self.circles.iter().cloned()).collect() }
    /// A line for each: `name on|off|- since last-start last-end result when`. A person's are apart: what is said there about AXIOM's own doesn't count.
    pub fn state(&self, person: bool) -> String {
        let mark = self.mark();
        let time = |t: Option<i64>| t.map_or("-".to_string(), |t| t.to_string());
        let one = |name: &str, choice: Option<bool>, p: &Past, result: &str, when: &str| format!("{name} {} {} {} {} {result} {when}\n", match choice { None => "-", Some(true) => "on", Some(false) => "off" }, p.since, time(p.start), time(p.end));
        let mut all: Vec<String> = self.all.iter().filter(|r| (r.s.whose == Whose::Person) == person).map(|r| one(&r.s.name, r.choice, &r.past, &r.result, &r.seen(&mark)))
            .chain(self.strangers.iter().filter(|(k, _)| k.0 == person).map(|(k, l)| one(&k.1, l.choice, &l.past, &l.result, &l.when))).collect();
        all.sort();
        all.concat()
    }

    /// Does what somebody asked, or says why not.
    fn order_to(&mut self, who: u64, what: &str, name: &str, now: Now, d: &mut Vec<Do>) {
        let mut say = |ok: bool, s: String| d.push(Do::Answer(who, ok, vec![s]));
        let away = matches!(what, "stop" | "off");
        // What runs can be stopped, also when there is something wrong with its file by now.
        let found = self.all.iter().position(|r| r.s.name == name && r.here).or(self.all.iter().position(|r| r.s.name == name && away && r.phase != Phase::Idle));
        let Some(i) = found else { return say(false, self.refused.iter().find(|r| r.name == name).map_or_else(|| format!("There is no service called \"{name}\"."), |r| r.why.clone())) };
        let r = &mut self.all[i];
        if away && let Some(why) = &r.new.as_ref().unwrap_or(&r.s).stays_on { return say(false, why.clone()); }
        if !away && let Some(why) = &r.stuck { return say(false, why.clone()); }
        if matches!(what, "on" | "off") {
            if what == "on" && !r.on() { r.past.since = now.clock; }
            r.choice = Some(what == "on");
            d.push(Do::Remember);
        }
        let (job, idle) = (r.file().timed(), r.phase == Phase::Idle);
        if away {
            // A run that was given up stays so until the next one begins.
            if !job || what == "off" { r.given_up = false; }
            self.asks.push((who, i, Want::Gone));
            // Its time has come and it still waits for another: without this it would be due again at once.
            let r = &mut self.all[i];
            if job && what == "stop" && r.phase == Phase::Held { (r.past.start, r.past.end) = (Some(now.clock), None); d.push(Do::Remember); }
            self.tell(i, Want::Runs, false, |n| format!("{n} was stopped."), d);
            if !idle { self.stop(i, Then::Nothing, now, d); } else {
                self.tell(i, Want::Gone, true, |n| if !job { format!("{n} isn't running.") } else if what == "off" { format!("{n} is off.") } else { format!("{n} isn't running. To leave out its times, type \"services off {n}\".") }, d);
            }
            self.plan(i, now, d);
            // One that waited for it doesn't have to any more.
            return self.pump(now, d);
        }
        // Only `start` runs a job that doesn't run. For the others it is enough that its times count.
        if job && (what == "on" || what == "again" && idle) {
            self.plan(i, now, d);
            let r = &self.all[i];
            return d.push(Do::Answer(who, true, vec![match r.due { _ if !r.on() => format!("{name} is off."), Some(t) if t <= now.clock => format!("{name} runs now."), Some(t) => format!("{name} runs next at {}.", minute(t, &self.zone)), None => format!("{name} waits until the clock is set.") }]));
        }
        r.tries = 0;
        match &mut r.phase {
            Phase::Runs { ready: Some(_), .. } if what != "again" => return d.push(Do::Answer(who, true, vec![format!("{name} runs already.")])),
            Phase::Runs { .. } if what == "again" => self.stop(i, Then::Start, now, d),
            Phase::Runs { .. } => {}
            Phase::Goes { then, .. } => *then = Then::Start,
            Phase::Held => {}
            Phase::Idle | Phase::Pause(_) => { r.phase = Phase::Idle; self.wish(i, now); }
        }
        self.asks.push((who, i, Want::Runs));
        self.plan(i, now, d);
        self.pump(now, d);
    }
    fn tell(&mut self, i: usize, want: Want, ok: bool, text: impl Fn(&str) -> String, d: &mut Vec<Do>) {
        let text = text(&self.all[i].s.name);
        self.asks.retain(|a| { let it = a.1 == i && a.2 == want; if it { d.push(Do::Answer(a.0, ok, vec![text.clone()])); } !it });
    }
    /// It is to run, as soon as those it waits for are there.
    fn wish(&mut self, i: usize, now: Now) {
        let r = &mut self.all[i];
        if r.phase == Phase::Idle && r.stuck.is_none() { (r.phase, r.given_up, r.since, r.late) = (Phase::Held, false, now.clock, false); }
    }
    /// Works out when a job runs next. A time that comes while it runs is left out, and its log says so once.
    fn plan(&mut self, i: usize, now: Now, d: &mut Vec<Do>) {
        let r = &mut self.all[i];
        let runs = !matches!(r.phase, Phase::Idle | Phase::Pause(_));
        if matches!(r.phase, Phase::Runs { .. } | Phase::Goes { .. }) && !r.late && r.due.is_some_and(|t| t <= now.clock) && r.past.start != Some(now.clock) { r.late = true; d.push(Do::Log(i, "Its time came while it was still running, so that one is left out.".into())); }
        // As if it ended now, or the time that has just come would come for ever.
        let past = if runs { Past { start: Some(r.past.start.map_or(now.clock, |t| t.min(now.clock))), end: Some(now.clock), ..r.past } } else { r.past };
        r.due = if self.leaving || !r.here || r.stuck.is_some() || !r.on() { None } else { read::next(r.file(), past, now.clock, &self.zone) };
    }
    /// Starts whoever has nobody left to wait for. Each start can only make others ready later, through `started`.
    fn pump(&mut self, now: Now, d: &mut Vec<Do>) {
        for k in 0..self.order.len() { let i = self.order[k]; if self.all[i].phase == Phase::Held && self.waits_for(i).iter().all(|j| !matches!(self.all[*j].state(), State::Waiting)) { self.start(i, now, d); } }
    }
    /// Whom it waits for: as `read::turns` has it, or a person's service could hold up AXIOM's own.
    fn waits_for(&self, i: usize) -> Vec<usize> {
        let s = &self.all[i].s;
        s.after.iter().filter_map(|a| self.all.iter().position(|o| o.here && o.s.name == *a && (o.s.whose < s.whose || o.s.folder == s.folder) && !o.file().timed() && !o.s.timed() && (o.s.user != "person" || s.user == "person"))).collect()
    }
    fn start(&mut self, i: usize, now: Now, d: &mut Vec<Do>) {
        self.take_new(i, d);
        self.open(i, d);
        let mut notes = std::mem::take(&mut self.all[i].notes);
        for j in self.waits_for(i) {
            let o = &self.all[j];
            let why = match o.state() { State::GivenUp => "was given up", State::Ended => "has ended", State::Off => "is off", _ => continue };
            let quoted = format!("\"{}\"", o.s.name);
            if !notes.iter().any(|n| n.contains(&quoted)) { notes.push(format!("It doesn't wait for {quoted}, which {why}.")); }
        }
        let r = &mut self.all[i];
        let begins = r.phase == Phase::Held;
        r.phase = Phase::Runs { ready: None, until: r.s.says_so.then_some(now.ms.saturating_add(SILENT)) };
        r.since = now.clock;
        // Also when there is no such program: a job that never started would be due for ever.
        if begins && r.s.timed() { (r.past.start, r.past.end) = (Some(now.clock), None); d.push(Do::Remember); }
        self.plan(i, now, d);
        d.push(Do::Start(i));
        d.extend(notes.into_iter().map(|n| Do::Log(i, n)));
    }
    /// From now on what its file says counts.
    fn take_new(&mut self, i: usize, d: &mut Vec<Do>) {
        let r = &mut self.all[i];
        let Some(s) = r.new.take() else { return };
        if r.open && (&s.socket, s.mode) != (&r.s.socket, r.s.mode) { r.open = false; d.push(Do::Shut(i)); }
        r.s = s;
    }
    fn stop(&mut self, i: usize, after: Then, now: Now, d: &mut Vec<Do>) {
        match &mut self.all[i].phase {
            Phase::Idle => {}
            Phase::Held | Phase::Pause(_) => self.idle(i, now, d),
            Phase::Runs { .. } => { self.all[i].phase = Phase::Goes { kill: now.ms.saturating_add(PATIENCE), main: false, then: after }; d.push(Do::Signal(i, 15)); }
            Phase::Goes { then, .. } => *then = after,
        }
    }
    fn idle(&mut self, i: usize, now: Now, d: &mut Vec<Do>) {
        let r = &mut self.all[i];
        (r.phase, r.since) = (Phase::Idle, now.clock);
        // Nobody will answer there, and whoever connects would wait for ever. A port is kept from others.
        if r.open && (!r.here || !matches!(r.s.socket, Some(Socket::Port(_)))) { r.open = false; d.push(Do::Shut(i)); }
        self.tell(i, Want::Gone, true, |n| format!("{n} has ended."), d);
        // Nobody starts it any more.
        let why = self.all[i].stuck.clone();
        self.tell(i, Want::Runs, false, |n| why.clone().unwrap_or_else(|| format!("{n} has ended.")), d);
    }
    fn open(&mut self, i: usize, d: &mut Vec<Do>) { let r = &mut self.all[i]; if r.s.socket.is_some() && !r.open { r.open = true; d.push(Do::Open(i)); } }
    /// Who starts before whom, and who can't at all.
    fn sort(&mut self) {
        let here: Vec<usize> = (0..self.all.len()).filter(|i| self.all[*i].here).collect();
        let all: Vec<Service> = here.iter().map(|i| { let r = &self.all[*i]; let mut s = r.new.as_ref().unwrap_or(&r.s).clone(); s.on = r.on(); s }).collect();
        let t = read::turns(&all);
        self.order = t.order.iter().map(|k| here[*k]).collect();
        let good: BTreeSet<usize> = self.order.iter().copied().collect();
        for i in here.iter().copied() {
            let name = &self.all[i].s.name;
            let why = (!good.contains(&i)).then(|| t.refused.iter().find(|r| r.split([' ', ',', '.', ':']).any(|w| w == name)).or(t.refused.first()).cloned().unwrap_or_default());
            let r = &mut self.all[i];
            (r.stuck, r.notes) = (why, vec![]);
        }
        for (k, n) in t.notes { self.all[here[k]].notes.push(n); }
        self.circles = t.refused;
    }
    fn over(&mut self, d: &mut Vec<Do>) { if self.leaving && !self.gone && self.all.iter().all(|r| r.phase == Phase::Idle) { self.gone = true; d.push(Do::Gone); } }
}
const OFF: &str = "AXIOM is turning off.";
/// The result of a job that failed six times, so that nobody is told every morning.
const LOST: &str = "given-up";

/// When it runs, in one word, for the list of what is remembered.
fn word(w: When) -> String {
    let time = |m: u32| format!("{:02}:{:02}", m / 60, m % 60);
    match w { When::Always => "-".into(), When::Start => "start".into(), When::SignIn => "sign-in".into(), When::Every(n) => format!("every-{n}"), When::Day(m) => time(m), When::Week(d, m) => format!("{}-{}", read::DAYS[d as usize % 7], time(m)) }
}
/// One line of what was remembered. Whatever doesn't make sense is as if it weren't there.
fn line(l: &str) -> Option<(String, Line)> {
    let w: Vec<&str> = l.split(' ').collect();
    let [name, choice, since, start, end, result, when] = w[..] else { return None };
    let time = |t: &str| if t == "-" { Some(None) } else { t.parse::<i64>().ok().filter(|t| *t >= 0).map(Some) };
    let plain = |s: &str| (1..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b':');
    let choice = match choice { "on" => Some(true), "off" => Some(false), "-" => None, _ => return None };
    if !read::named(name) || !plain(result) || !plain(when) { return None; }
    Some((name.into(), Line { choice, past: Past { since: time(since)??, start: time(start)?, end: time(end)? }, result: result.into(), when: when.into() }))
}

/// Cuts what a service prints into lines that can be shown. Keeps no more than one line of the longest kind.
#[derive(Default)]
pub struct Lines(Vec<u8>);
const WIDEST: usize = 4096;
impl Lines {
    pub fn push(&mut self, b: &[u8]) -> Vec<String> {
        let mut out = vec![];
        for part in b.split_inclusive(|b| *b == b'\n') {
            let (part, whole) = part.strip_suffix(b"\n").map_or((part, false), |p| (p, true));
            for piece in part.chunks(WIDEST) {
                self.0.extend_from_slice(piece);
                while self.0.len() > WIDEST {
                    // Not in the middle of a letter. No letter has more than three bytes behind its first.
                    let cut = (WIDEST - 3..=WIDEST).rev().find(|n| self.0[*n] & 0xC0 != 0x80).unwrap_or(WIDEST);
                    let rest = self.0.split_off(cut);
                    out.push(clean(&std::mem::replace(&mut self.0, rest)));
                }
            }
            if whole { out.push(clean(&std::mem::take(&mut self.0))); }
        }
        out
    }
    /// What came after the last line's end.
    pub fn rest(&mut self) -> Option<String> { (!self.0.is_empty()).then(|| clean(&std::mem::take(&mut self.0))) }
}
fn clean(b: &[u8]) -> String { String::from_utf8_lossy(b).chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| read::shows(*c)).collect() }

/// A time by the clocks here, without its seconds.
pub fn minute(t: i64, zone_file: &[u8]) -> String { stamp(t.saturating_add(super::zone::offset(zone_file, t) as i64))[..16].into() }
/// In UTC, for logs: an hour that comes twice would make their order unreadable.
pub fn stamp(t: i64) -> String { let (y, m, d) = super::zone::date(t.div_euclid(86400)); let s = t.rem_euclid(86400); format!("{y}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }

#[derive(Debug, PartialEq)]
pub enum Room { Write, /** The log is full: put it aside and begin a new one. */ Turn, Drop }
/// What to do with `more` bytes, when the log has `size`, the old one `old`, those of all others `others`, and so much is `free` for everything.
/// Logs together never take more than an eighth of that: they must not keep a person's files from being saved.
pub fn room(size: u64, old: u64, others: u64, more: u64, free: u64) -> Room {
    let turn = size.saturating_add(more) > 1 << 20;
    let after = size.saturating_add(more).saturating_add(others).saturating_add(if turn { 0 } else { old });
    if after > free / 8 { Room::Drop } else if turn { Room::Turn } else { Room::Write }
}
