//! What the watcher does when: who starts, who is tried again, who is given up, and what whoever asks hears. `docs/specs/63-services.md` has the
//! rules. Nothing here makes a system call: `main.rs` says what happened and does what it is told, so `tests/services.rs` can try a week in a second.
//! A service, a file or somebody who asks may be anything. None of them can make this panic, go on for ever, or run a service twice.

use std::collections::{BTreeMap, BTreeSet};
use super::read::{self, Again, Past, Refused, Service, Socket, When, Whose};

/// Milliseconds since the start, for waiting, and seconds since 1970, for writing down.
#[derive(Clone, Copy, Debug)]
pub struct Now { pub ms: u64, pub clock: i64 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State { On, /** For another one, until it is ready, or between two tries. */ Waiting, Off, Ended, GivenUp }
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
pub struct Row { pub i: usize, pub name: String, pub state: State, /** Since when. */ pub since: i64, pub whose: Whose, pub says: String }

/// How long a service has to say that it is ready, and how long to end when it is asked to.
const SILENT: u64 = 30_000;
const PATIENCE: u64 = 10_000;
/// Whoever ran this long wasn't a failure, and this many failures in a row are enough.
const LONG: u64 = 60_000;
const TRIES: u32 = 6;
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
    s: Service, /** Its file has changed. This counts from the next start. */ new: Option<Service>, /** Whether there is a file for it. */ here: bool, /** It is in a circle: why it can't start. */ stuck: Option<String>,
    choice: Option<bool>, past: Past, result: String, since: i64, phase: Phase, tries: u32, given_up: bool, open: bool, notes: Vec<String>,
}
impl Run {
    fn on(&self) -> bool { let s = self.new.as_ref().unwrap_or(&self.s); self.choice.filter(|_| s.stays_on.is_none()).unwrap_or(s.on) }
    fn state(&self) -> State {
        match &self.phase {
            Phase::Held | Phase::Pause(_) | Phase::Runs { ready: None, .. } => State::Waiting,
            Phase::Runs { .. } | Phase::Goes { then: Then::Nothing, .. } => State::On,
            Phase::Goes { .. } => State::Waiting,
            Phase::Idle if self.given_up => State::GivenUp,
            Phase::Idle if !self.on() => State::Off,
            Phase::Idle => if self.stuck.is_some() { State::GivenUp } else { State::Ended },
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Want { Runs, Gone }
struct Line { choice: Option<bool>, past: Past, result: String, when: String }
#[derive(Default)]
pub struct Watch { all: Vec<Run>, order: Vec<usize>, refused: Vec<Refused>, circles: Vec<String>, strangers: BTreeMap<String, Line>, ran: BTreeSet<String>, asks: Vec<(u64, usize, Want)>, /** Asked, and to be done once the folders are read. */ first: Vec<(u64, String, String)>, leaving: bool, gone: bool }

impl Watch {
    /// `state` is what `state` gave the last time. `ran` names those that ran since AXIOM started, when only the watcher starts again.
    pub fn new(all: Vec<Service>, refused: Vec<Refused>, state: &str, ran: &str, now: Now) -> (Watch, Vec<Do>) {
        let mut w = Watch::default();
        for l in state.lines() { if w.strangers.len() < STRANGERS && let Some((name, l)) = line(l) { w.strangers.entry(name).or_insert(l); } }
        w.ran = ran.lines().map(String::from).collect();
        let d = w.read_again(all, refused, now);
        w.ran.clear();
        (w, d)
    }
    /// The folders were read. What runs is left alone, unless its file is gone.
    pub fn read_again(&mut self, all: Vec<Service>, mut refused: Vec<Refused>, now: Now) -> Vec<Do> {
        let mut d = vec![];
        let (timed, all): (Vec<_>, Vec<_>) = all.into_iter().partition(|s| s.timed());
        refused.extend(timed.into_iter().map(|s| Refused { why: format!("{}.service isn't used: AXIOM can't start jobs at a time yet.", s.name), name: s.name, whose: s.whose, folder: s.folder }));
        let known: BTreeMap<String, usize> = self.all.iter().enumerate().map(|(i, r)| (r.s.name.clone(), i)).collect();
        let (there, broken): (BTreeSet<String>, BTreeSet<&str>) = (all.iter().map(|s| s.name.clone()).collect(), refused.iter().map(|r| &r.name[..]).collect());
        let mut fresh = vec![];
        for s in all {
            let Some(&i) = known.get(&s.name) else {
                let old = self.strangers.remove(&s.name).unwrap_or(Line { choice: None, past: Past { since: now.clock, start: None, end: None }, result: "-".into(), when: String::new() });
                fresh.push(self.all.len());
                self.all.push(Run { s, new: None, here: true, stuck: None, choice: old.choice, past: read::settled(old.past, now.clock), result: old.result, since: now.clock, phase: Phase::Idle, tries: 0, given_up: false, open: false, notes: vec![] });
                continue;
            };
            let r = &mut self.all[i];
            if !std::mem::replace(&mut r.here, true) { fresh.push(i); }
            r.new = (s != r.s).then_some(s);
        }
        for i in 0..self.all.len() {
            let r = &mut self.all[i];
            if there.contains(&r.s.name) || !r.here { continue; }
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
            for i in fresh.iter().copied() { if self.all[i].stuck.is_none() && (self.all[i].on() || matches!(self.all[i].s.socket, Some(Socket::Port(_)))) { self.open(i, &mut d); } }
            for i in fresh.iter().copied() { let r = &self.all[i]; if r.on() && (r.s.when == When::Always || !self.ran.contains(&r.s.name)) { self.wish(i, now); } }
            self.pump(now, &mut d);
        }
        if !fresh.is_empty() { d.push(Do::Remember); }
        for (who, what, name) in std::mem::take(&mut self.first) { 
            // One that was only now put in is on its way already.
            let what = if what == "again" && fresh.iter().any(|i| self.all[*i].s.name == name) { "start" } else { &what };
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
        r.past.start = Some(now.clock);
        r.past.end = None;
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
        let back = r.here && r.stuck.is_none();
        match then {
            Then::Start if back => { r.phase = Phase::Idle; self.tell(i, Want::Gone, true, |n| format!("{n} has ended."), &mut d); self.wish(i, now); }
            Then::Judge(how, long) if back && match r.s.again { Again::Always => true, Again::OnFailure => how != End::Code(0), Again::Never => false } => {
                r.tries = if long { 0 } else { r.tries + 1 };
                if r.tries >= TRIES {
                    r.given_up = true;
                    let mut name = r.s.name.clone();
                    if let Some(c) = name.get_mut(..1) { c.make_ascii_uppercase(); }
                    d.push(Do::Log(i, format!("given up: it ended {TRIES} times in a row within a minute")));
                    if r.s.whose == Whose::Axiom { d.push(Do::Notice(format!("{name} stopped working"), format!("{name} stopped working and couldn't be started again. {}", r.s.if_off.as_deref().unwrap_or("")).trim_end().into())); }
                    self.idle(i, now, &mut d);
                } else {
                    let wait = 1u64 << r.tries.saturating_sub(1);
                    r.phase = Phase::Pause(now.ms.saturating_add(wait * 1000));
                    r.since = now.clock;
                    d.push(Do::Log(i, format!("starts again in {wait} second{}", if wait == 1 { "" } else { "s" })));
                }
            }
            _ => self.idle(i, now, &mut d),
        }
        self.pump(now, &mut d);
        self.over(&mut d);
        d
    }
    pub fn tick(&mut self, now: Now) -> Vec<Do> {
        let mut d = vec![];
        for i in 0..self.all.len() {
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
        d
    }
    /// When `tick` has something to do.
    pub fn next(&self) -> Option<u64> { self.all.iter().filter_map(|r| match &r.phase { Phase::Pause(t) | Phase::Runs { until: Some(t), .. } | Phase::Goes { kill: t, .. } => Some(*t), _ => None }).min() }
    /// AXIOM turns off: everybody is asked to end at the same time, or a few who don't would take too long.
    pub fn leave(&mut self, now: Now) -> Vec<Do> {
        let mut d = vec![];
        if std::mem::replace(&mut self.leaving, true) { return d; }
        for i in 0..self.all.len() { self.stop(i, Then::Nothing, now, &mut d); }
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
    pub fn rows(&self) -> Vec<Row> { self.all.iter().enumerate().filter(|(_, r)| r.here || r.phase != Phase::Idle).map(|(i, r)| Row { i, name: r.s.name.clone(), state: r.state(), since: r.since, whose: r.s.whose, says: r.s.says.clone() }).collect() }
    /// What isn't used, and why.
    pub fn refused(&self) -> Vec<String> { self.refused.iter().map(|r| r.why.clone()).chain(self.circles.iter().cloned()).collect() }
    /// A line for each: `name on|off|- since last-start last-end result when`.
    pub fn state(&self) -> String {
        let time = |t: Option<i64>| t.map_or("-".to_string(), |t| t.to_string());
        let one = |name: &str, choice: Option<bool>, p: &Past, result: &str, when: &str| format!("{name} {} {} {} {} {result} {when}\n", match choice { None => "-", Some(true) => "on", Some(false) => "off" }, p.since, time(p.start), time(p.end));
        let mut all: Vec<String> = self.all.iter().map(|r| one(&r.s.name, r.choice, &r.past, &r.result, match r.s.when { When::Start => "start", When::SignIn => "sign-in", _ => "-" }))
            .chain(self.strangers.iter().map(|(n, l)| one(n, l.choice, &l.past, &l.result, &l.when))).collect();
        all.sort();
        all.concat()
    }

    /// Does what somebody asked, or says why not.
    fn order_to(&mut self, who: u64, what: &str, name: &str, now: Now, d: &mut Vec<Do>) {
        let mut say = |ok: bool, s: String| d.push(Do::Answer(who, ok, vec![s]));
        let away = matches!(what, "stop" | "off");
        // What runs can be stopped, also when there is something wrong with its file by now.
        let found = self.all.iter().position(|r| r.s.name == name && (r.here || away && r.phase != Phase::Idle));
        let Some(i) = found else { return say(false, self.refused.iter().find(|r| r.name == name).map_or_else(|| format!("There is no service called \"{name}\"."), |r| r.why.clone())) };
        let r = &mut self.all[i];
        if away && let Some(why) = &r.new.as_ref().unwrap_or(&r.s).stays_on { return say(false, why.clone()); }
        if !away && let Some(why) = &r.stuck { return say(false, why.clone()); }
        if matches!(what, "on" | "off") {
            if what == "on" && !r.on() { r.past.since = now.clock; }
            r.choice = Some(what == "on");
            d.push(Do::Remember);
        }
        if away {
            r.given_up = false;
            let idle = r.phase == Phase::Idle;
            self.asks.push((who, i, Want::Gone));
            self.tell(i, Want::Runs, false, |n| format!("{n} was stopped."), d);
            if idle { self.tell(i, Want::Gone, true, |n| format!("{n} isn't running."), d); } else { self.stop(i, Then::Nothing, now, d); }
            // One that waited for it doesn't have to any more.
            return self.pump(now, d);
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
        self.pump(now, d);
    }
    fn tell(&mut self, i: usize, want: Want, ok: bool, text: impl Fn(&str) -> String, d: &mut Vec<Do>) {
        let text = text(&self.all[i].s.name);
        self.asks.retain(|a| { let it = a.1 == i && a.2 == want; if it { d.push(Do::Answer(a.0, ok, vec![text.clone()])); } !it });
    }
    /// It is to run, as soon as those it waits for are there.
    fn wish(&mut self, i: usize, now: Now) {
        let r = &mut self.all[i];
        if r.phase == Phase::Idle && r.stuck.is_none() { (r.phase, r.given_up, r.since) = (Phase::Held, false, now.clock); }
    }
    /// Starts whoever has nobody left to wait for. Each start can only make others ready later, through `started`.
    fn pump(&mut self, now: Now, d: &mut Vec<Do>) {
        for k in 0..self.order.len() { let i = self.order[k]; if self.all[i].phase == Phase::Held && self.waits_for(i).iter().all(|j| !matches!(self.all[*j].state(), State::Waiting)) { self.start(i, now, d); } }
    }
    /// Whom it waits for: as `read::turns` has it, or a person's service could hold up AXIOM's own.
    fn waits_for(&self, i: usize) -> Vec<usize> {
        let s = &self.all[i].s;
        s.after.iter().filter_map(|a| self.all.iter().position(|o| o.here && o.s.name == *a && (o.s.whose < s.whose || o.s.folder == s.folder) && (o.s.user != "person" || s.user == "person"))).collect()
    }
    fn start(&mut self, i: usize, now: Now, d: &mut Vec<Do>) {
        if let Some(s) = self.all[i].new.take() {
            if self.all[i].open && (&s.socket, s.mode) != (&self.all[i].s.socket, self.all[i].s.mode) { self.all[i].open = false; d.push(Do::Shut(i)); }
            self.all[i].s = s;
        }
        self.open(i, d);
        let mut notes = std::mem::take(&mut self.all[i].notes);
        for j in self.waits_for(i) {
            let o = &self.all[j];
            let why = match o.state() { State::GivenUp => "was given up", State::Ended => "has ended", State::Off => "is off", _ => continue };
            let quoted = format!("\"{}\"", o.s.name);
            if !notes.iter().any(|n| n.contains(&quoted)) { notes.push(format!("It doesn't wait for {quoted}, which {why}.")); }
        }
        let r = &mut self.all[i];
        r.phase = Phase::Runs { ready: None, until: r.s.says_so.then_some(now.ms.saturating_add(SILENT)) };
        r.since = now.clock;
        d.push(Do::Start(i));
        d.extend(notes.into_iter().map(|n| Do::Log(i, n)));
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

#[derive(Debug, PartialEq)]
pub enum Room { Write, /** The log is full: put it aside and begin a new one. */ Turn, Drop }
/// What to do with `more` bytes, when the log has `size`, the old one `old`, those of all others `others`, and so much is `free` for everything.
/// Logs together never take more than an eighth of that: they must not keep a person's files from being saved.
pub fn room(size: u64, old: u64, others: u64, more: u64, free: u64) -> Room {
    let turn = size.saturating_add(more) > 1 << 20;
    let after = size.saturating_add(more).saturating_add(others).saturating_add(if turn { 0 } else { old });
    if after > free / 8 { Room::Drop } else if turn { Room::Turn } else { Room::Write }
}
