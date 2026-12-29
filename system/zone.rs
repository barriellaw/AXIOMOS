//! Dates and time zones: how far a place's clocks are from UTC at a moment, and when they first show a time. For the kernel and for programs, so
//! it takes no memory and imports nothing. `docs/specs/14-settings.md` has the rules.
//!
//! Zone files are as RFC 8536 describes them. Nothing here may panic, or loop for long, because of what is in one.

const DAY: i64 = 86400;
/// No place is further from UTC than this.
const FAR: i64 = 26 * 3600;
/// No rule is longer than this.
const LONGEST: usize = 256;

/// Days since 1970-01-01. Counts in years that begin in March, so that the odd day comes last.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let y = year - (month < 3) as i64;
    let (age, y) = (y.div_euclid(400), y.rem_euclid(400));
    age * 146_097 + y * 365 + y / 4 - y / 100 + (153 * ((month + 9) % 12) + 2) / 5 + day - 1 - 719_468
}
/// Year, month and day.
pub fn date(days: i64) -> (i64, i64, i64) {
    let days = days.saturating_add(719_468);
    let (age, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    (age * 400 + year + (month > 9) as i64, if month > 9 { month - 9 } else { month + 3 }, day - (153 * month + 2) / 5 + 1)
}
/// 0 is Sunday.
pub fn weekday(days: i64) -> i64 { (days.rem_euclid(7) + 4) % 7 }

/// How many seconds clocks are ahead of UTC at a moment. 0 when the file makes no sense, and for an empty one.
pub fn offset(zone_file: &[u8], unix_seconds: i64) -> i32 { read(zone_file, unix_seconds).filter(|o| o.abs() <= FAR).unwrap_or(0) as i32 }

/// The first moment at which clocks show this time or a later one. For a time that is left out when clocks go forward, that is the change; for
/// one that comes twice, the first of the two.
pub fn moment(zone_file: &[u8], local_seconds: i64) -> i64 {
    let (mut before, mut after) = (local_seconds.saturating_sub(FAR), local_seconds.saturating_add(FAR));
    let guess = |near: i64| { let o = offset(zone_file, near) as i64; let t = local_seconds.saturating_sub(o); (offset(zone_file, t) as i64 == o).then_some(t) };
    if let Some(t) = guess(before).into_iter().chain(guess(after)).min() { return t; }
    while after - before > 1 {
        let t = before + (after - before) / 2;
        if t.saturating_add(offset(zone_file, t) as i64) >= local_seconds { after = t; } else { before = t; }
    }
    after
}

fn number(b: &[u8]) -> i64 { b.iter().fold(if b.first().is_some_and(|b| *b > 127) { -1 } else { 0 }, |n, b| n << 8 | *b as i64) }
/// One block: the changes, the kind that begins with each, the kinds, and what follows the block. `wide` is how long a moment is.
fn block(b: &[u8], wide: usize) -> Option<(&[u8], &[u8], &[u8], &[u8])> {
    let head = b.get(..44).filter(|h| h.starts_with(b"TZif"))?;
    let n = |i: usize| head[20 + i * 4..][..4].iter().fold(0usize, |n, b| n << 8 | *b as usize);
    let (flags, leaps, changes, kinds, names) = (n(0).checked_add(n(1))?, n(2), n(3), n(4), n(5));
    let (moments, rest) = b[44..].split_at_checked(changes.checked_mul(wide)?)?;
    let (which, rest) = rest.split_at_checked(changes)?;
    let (kinds, rest) = rest.split_at_checked(kinds.checked_mul(6)?)?;
    Some((moments, which, kinds, rest.get(names.checked_add(leaps.checked_mul(wide + 4)?)?.checked_add(flags)?..)?))
}
/// The block that counts, with how long a moment is in it. A newer file has a second one, with longer moments.
fn newest(b: &[u8]) -> Option<(usize, (&[u8], &[u8], &[u8], &[u8]))> {
    let old = block(b, 4)?;
    if b[4] >= b'2' { Some((8, block(old.3, 8)?)) } else { Some((4, old)) }
}
/// The last line of a newer file, without its ends.
fn last_line(rest: &[u8]) -> Option<&[u8]> {
    let line = rest.strip_prefix(b"\n")?;
    // The kernel may ask, and has no time for a line of megabytes.
    Some(&line[..line.iter().take(LONGEST + 1).position(|b| *b == b'\n')?])
}
/// What a zone's clocks follow from now on: the rule in the last line, or the whole file if it has none. The same after the file was brought up to date.
pub fn lasting(zone_file: &[u8]) -> &[u8] {
    match newest(zone_file) { Some((8, (.., rest))) => last_line(rest).filter(|l| !l.is_empty()).unwrap_or(zone_file), _ => zone_file }
}
fn read(b: &[u8], t: i64) -> Option<i64> {
    let (wide, (moments, which, kinds, rest)) = newest(b)?;
    let (mut low, mut high) = (0, which.len());
    while low < high { let i = (low + high) / 2; if number(&moments[i * wide..][..wide]) <= t { low = i + 1; } else { high = i; } }
    // After the last change the rule holds.
    if wide == 8 && low == which.len() {
        let line = last_line(rest)?;
        if !line.is_empty() { return Some(rule(line)?.at(t)); }
    }
    let kind = if low == 0 { 0 } else { which[low - 1] as usize };
    Some(number(kinds.get(kind * 6..)?.get(..4)?))
}

/// What holds every year after the last change that a zone file lists. Offsets are seconds ahead of UTC. In most places the other offset is that of
/// summer and the larger one; in Dublin it is that of winter.
pub struct Yearly<'a> { pub usual: i64, pub name: &'a [u8], pub other: Option<Other<'a>> }
/// `from` is by the clocks before the change, and so is `to`. `moment_of` says what the numbers are.
pub struct Other<'a> { pub offset: i64, pub name: &'a [u8], pub from: [i64; 4], pub to: [i64; 4] }
pub fn yearly(zone_file: &[u8]) -> Option<Yearly<'_>> {
    let (wide, (.., rest)) = newest(zone_file)?;
    if wide != 8 { return None; }
    rule(last_line(rest)?)
}
impl Yearly<'_> {
    pub fn at(&self, t: i64) -> i64 {
        let Some(o) = &self.other else { return self.usual };
        // A change can lie up to a week from its day, so the years on both sides count too. The latest one that has been decides.
        let year = date(t.div_euclid(DAY)).0;
        let all = (year - 1..=year + 1).flat_map(|y| [(moment_of(o.from, y).saturating_sub(self.usual), o.offset), (moment_of(o.to, y).saturating_sub(o.offset), self.usual)]);
        all.filter(|c| c.0 <= t).max_by_key(|c| c.0).map_or(self.usual, |c| c.1)
    }
}
/// `WET0WEST,M3.5.0/1,M10.5.0`: the usual offset, the other one, when that begins and when it ends. Offsets are west of UTC there.
fn rule(mut s: &[u8]) -> Option<Yearly<'_>> {
    let s = &mut s;
    let usual_name = name(s)?;
    let usual = -time(s, 24)?;
    let only = Yearly { usual, name: usual_name, other: None };
    if s.is_empty() { return Some(only); }
    let name = name(s)?;
    let offset = if s.first().is_none_or(|c| *c == b',') { usual + 3600 } else { -time(s, 24)? };
    // The two rarer ways to name a day aren't in use anywhere.
    if s.is_empty() || matches!(s.get(1), Some(b'J' | b'0'..=b'9')) { return Some(only); }
    let (from, to) = (change(s)?, change(s)?);
    s.is_empty().then_some(Yearly { other: Some(Other { offset, name, from, to }), ..only })
}
fn eat(s: &mut &[u8], c: u8) -> Option<()> { *s = s.strip_prefix(&[c])?; Some(()) }
fn digits(s: &mut &[u8], most: i64) -> Option<i64> {
    let n = s.iter().take(3).take_while(|c| c.is_ascii_digit()).count();
    let (d, rest) = s.split_at(n);
    *s = rest;
    let v = d.iter().fold(0, |v, c| v * 10 + (c - b'0') as i64);
    (n > 0 && v <= most).then_some(v)
}
fn name<'a>(s: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = if s.first() == Some(&b'<') { s.iter().position(|c| *c == b'>')? + 1 } else { s.iter().take_while(|c| c.is_ascii_alphabetic()).count() };
    let (name, rest) = s.split_at(n);
    *s = rest;
    (n >= 3).then(|| name.strip_prefix(b"<").map_or(name, |n| &n[..n.len() - 1]))
}
/// Hours, and minutes and seconds if they are there.
fn time(s: &mut &[u8], most: i64) -> Option<i64> {
    let back = s.first() == Some(&b'-');
    if back || s.first() == Some(&b'+') { *s = &s[1..]; }
    let mut t = digits(s, most)? * 3600;
    for unit in [60, 1] { if eat(s, b':').is_none() { break; } t += digits(s, 59)? * unit; }
    Some(if back { -t } else { t })
}
/// `,M3.5.0/1`: month, week (5 is the last), weekday, and the time, which is 2:00 when it isn't there.
fn change(s: &mut &[u8]) -> Option<[i64; 4]> {
    eat(s, b',')?;
    eat(s, b'M')?;
    let month = digits(s, 12).filter(|n| *n > 0)?;
    eat(s, b'.')?;
    let week = digits(s, 5).filter(|n| *n > 0)?;
    eat(s, b'.')?;
    Some([month, week, digits(s, 6)?, if eat(s, b'/').is_some() { time(s, 167)? } else { 7200 }])
}
/// When a change is in a year, by the clocks there before it: its month, week (5 is the last), day of the week, and seconds after midnight.
pub fn moment_of([month, week, day, time]: [i64; 4], year: i64) -> i64 {
    let first = days(year, month, 1);
    let mut d = first + (day - weekday(first)).rem_euclid(7) + 7 * (week - 1);
    if d >= if month == 12 { days(year + 1, 1, 1) } else { days(year, month + 1, 1) } { d -= 7; }
    d.saturating_mul(DAY).saturating_add(time)
}
