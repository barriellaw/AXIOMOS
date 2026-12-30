//! Smaller Windows functions that real programs turned out to ask for.
use crate::{api, base::*, crt, kernel::*, time::GetLocalTime};
use userland::syscall;

fn date_text(p: usize, f: &str) -> String {
    let t: [u16; 8] = if p == 0 { unsafe { let mut t = [0u16; 8]; GetLocalTime(t.as_mut_ptr() as usize); t } } else { unsafe { rd(p) } };
    const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    const D: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    let c: Vec<char> = f.chars().collect();
    let (mut o, mut i) = (String::new(), 0);
    while i < c.len() {
        let k = c[i];
        if k == '\'' { i += 1; while i < c.len() && c[i] != '\'' { o.push(c[i]); i += 1; } i += 1; continue; }
        let n = c[i..].iter().take_while(|x| **x == k).count();
        let num = |v: u16| if n > 1 { format!("{v:02}") } else { v.to_string() };
        let (m, d) = (M[(t[1].max(1) as usize - 1) % 12], D[t[2] as usize % 7]);
        let h = if t[4] % 12 == 0 { 12 } else { t[4] % 12 };
        match k {
            'y' => o += &if n > 2 { t[0].to_string() } else { format!("{:02}", t[0] % 100) },
            'M' => o += &match n { 1 | 2 => num(t[1]), 3 => m[..3].into(), _ => m.to_string() },
            'd' => o += &match n { 1 | 2 => num(t[3]), 3 => d[..3].into(), _ => d.to_string() },
            'H' => o += &num(t[4]), 'h' => o += &num(h), 'm' => o += &num(t[5]), 's' => o += &num(t[6]),
            't' => o += if t[4] < 12 { "AM" } else { "PM" },
            _ => for _ in 0..n { o.push(k) },
        }
        i += n;
    }
    o
}
unsafe fn sized(s: &str, b: *mut u16, n: i32) -> i32 { let r = unsafe { out_w(s, b, n as u32) } as i32; if n > 0 && r > n { set_error(122); 0 } else if n == 0 || r > n { r } else { r + 1 } }
fn locale(t: u32) -> &'static str {
    match t & 0xFFFF { 0x2 | 0x1001 | 0x4 | 0x72 => "English", 0x3 => "ENU", 0x5 => "1", 0x6 | 0x1002 | 0x73 => "United States", 0x59 => "en", 0x5A => "US", 0x5C => "en-US", 0xB => "437", 0x1004 => "1252", 0xE | 0x16 => ".", 0xF | 0x17 => ",", 0x10 | 0x18 => "3;0", 0x11 | 0x19 => "2", 0x14 => "$", 0x15 => "USD", 0x1D => "/", 0x1E => ":", 0x1F => "M/d/yyyy", 0x20 => "dddd, MMMM d, yyyy", 0x1003 => "h:mm:ss tt", 0x28 => "AM", 0x29 => "PM", 0x51 => "-", 0x50 => "", _ => "" }
}
unsafe fn find_in(a: W, b: W, fold: bool, n: usize) -> usize {
    unsafe {
        let g = |p: W, n: usize| -> Vec<u16> { let l = wlen(p).min(n); std::slice::from_raw_parts(p, l).iter().map(|c| if fold && *c < 128 { (*c as u8).to_ascii_lowercase() as u16 } else { *c }).collect() };
        let (x, y) = (g(a, n), g(b, usize::MAX));
        if y.is_empty() { return 0; }
        x.windows(y.len()).position(|w| w == y).map_or(0, |i| a as usize + i * 2)
    }
}
unsafe fn change(p: *mut u16, n: usize, f: impl Fn(char) -> char) { for i in 0..n { unsafe { let c = *p.add(i); if let Some(ch) = char::from_u32(c as u32) { *p.add(i) = f(ch) as u32 as u16; } } } }
fn up(c: char) -> char { let mut u = c.to_uppercase(); let r = u.next().unwrap_or(c); if u.next().is_some() || r as u32 > 0xFFFF { c } else { r } }
fn low(c: char) -> char { let r = c.to_lowercase().next().unwrap_or(c); if r as u32 > 0xFFFF { c } else { r } }
unsafe fn number(s: W, e: *mut usize, base: i32, signed: bool) -> u64 {
    unsafe {
        let n = wlen(s);
        let t: Vec<u8> = std::slice::from_raw_parts(s, n).iter().map(|c| if *c < 128 { *c as u8 } else { b'?' }).chain([0]).collect();
        let mut end = std::ptr::null_mut();
        let v = if signed { libc::strtoll(t.as_ptr(), &mut end, base) as u64 } else { libc::strtoull(t.as_ptr(), &mut end, base) };
        give(e, s as usize + (end as usize - t.as_ptr() as usize) * 2);
        v
    }
}
thread_local! { static WTOKEN: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

/// What speaks for UTF-16 in these bytes and what against it, one bit for each of Windows' tests. Looks at the first 256 units.
fn signs(b: &[u8]) -> i32 {
    let u: Vec<u16> = b.chunks_exact(2).take(256).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    // An end mark says nothing about the text before it.
    let u = u.strip_suffix(&[0]).unwrap_or(&u);
    let one_way = |f: &dyn Fn(&u16) -> u16, mark: u16| {
        (!u.is_empty() && u.iter().all(|c| (1..128).contains(&f(c)))) as i32
            | ((u.iter().filter(|c| f(c) < 256).count() > u.len() / 2) as i32) << 1
            | (u.iter().any(|c| matches!(f(c), 9 | 10 | 13 | 32)) as i32) << 2
            | ((u.first() == Some(&mark)) as i32) << 3
    };
    one_way(&|c| *c, 0xFEFF) | one_way(&|c| c.swap_bytes(), 0xFFFE) << 4
        | (u.iter().skip(1).any(|c| matches!(c, 0 | 0xFFFE | 0xFFFF | 0x0A0D)) as i32) << 8
        | ((b.len() % 2) as i32) << 9
        | (u.iter().any(|c| c >> 8 == 0 || c & 255 == 0) as i32) << 12
}
api! {
    IsTextUnicode(p: *const u8, n: i32, asked: *mut i32) -> i32 {
        let found = if p.is_null() || n < 2 { 0 } else { signs(std::slice::from_raw_parts(p, n as usize)) };
        // Only what was asked for counts. Without a list all of it is.
        let found = if asked.is_null() { found } else { let f = asked.read_unaligned() & found; asked.write_unaligned(f); f };
        // Against it: the wrong way round, or what can't be. For it: any other sign.
        (found & 0xFF0 == 0 && found != 0) as i32
    }
    GetErrorMode() -> u32 { 0 }
    RtlGetCurrentPeb() -> usize { peb() }
    IsBadStringPtrW(p: usize, n: usize) -> i32 { (p < 4096) as i32 }
    IsBadStringPtrA(p: usize, n: usize) -> i32 { (p < 4096) as i32 }
    IsBadWritePtr(p: usize, n: usize) -> i32 { (p < 4096) as i32 }
    MulDiv(a: i32, b: i32, c: i32) -> i32 { if c == 0 { return -1; } let (n, c) = (a as i64 * b as i64, c as i64); let h = c.abs() / 2; let r = (n.abs() + h) / c.abs(); (if (n < 0) != (c < 0) { -r } else { r }) as i32 }
    GetSystemDirectoryA(b: *mut u8, n: u32) -> u32 { out_a("C:\\Windows\\System32", b, n) }
    SuspendThread(h: usize) -> u32 { set_error(120); u32::MAX }
    GetThreadContext(h: usize, c: usize) -> i32 { set_error(120); 0 }
    CreateMutexExW(s: usize, n: W, f: u32, a: u32) -> usize { CreateMutexW(s, (f & 1) as i32, n) }
    CreateSemaphoreExW(s: usize, i: i32, m: i32, n: W, f: u32, a: u32) -> usize { CreateSemaphoreW(s, i, m, n) }
    CreateWaitableTimerA(s: usize, m: i32, n: A) -> usize { CreateWaitableTimerExW(s, std::ptr::null(), 0, 0) }
    CreateWaitableTimerW(s: usize, m: i32, n: W) -> usize { CreateWaitableTimerExW(s, std::ptr::null(), 0, 0) }
    GetDiskFreeSpaceW(p: W, a: *mut u32, b: *mut u32, c: *mut u32, d: *mut u32) -> i32 { let mut s = [0u64; 14]; syscall(99, [s.as_mut_ptr() as u64, 0, 0, 0, 0, 0]); give(a, 8); give(b, 512); give(c, (s[5] / 4096) as u32); give(d, (s[4] / 4096) as u32); 1 }
    GetDiskFreeSpaceA(p: A, a: *mut u32, b: *mut u32, c: *mut u32, d: *mut u32) -> i32 { GetDiskFreeSpaceW(std::ptr::null(), a, b, c, d) }
    CompareFileTime(a: *const u64, b: *const u64) -> i32 { a.read_unaligned().cmp(&b.read_unaligned()) as i32 }
    GetDateFormatW(l: u32, f: u32, t: usize, p: W, b: *mut u16, n: i32) -> i32 { let p = if p.is_null() { if f & 2 != 0 { "dddd, MMMM d, yyyy".into() } else { "M/d/yyyy".to_string() } } else { wstr(p) }; sized(&date_text(t, &p), b, n) }
    GetTimeFormatW(l: u32, f: u32, t: usize, p: W, b: *mut u16, n: i32) -> i32 { let p = if p.is_null() { if f & 2 != 0 { "h:mm tt".into() } else { "h:mm:ss tt".to_string() } } else { wstr(p) }; sized(&date_text(t, &p), b, n) }
    GetDateFormatEx(l: W, f: u32, t: usize, p: W, b: *mut u16, n: i32, c: W) -> i32 { GetDateFormatW(0, f, t, p, b, n) }
    GetTimeFormatEx(l: W, f: u32, t: usize, p: W, b: *mut u16, n: i32) -> i32 { GetTimeFormatW(0, f, t, p, b, n) }
    GetLocaleInfoW(l: u32, t: u32, b: *mut u16, n: i32) -> i32 { if t & 0x2000_0000 != 0 { let v: u32 = match t & 0xFFFF { 0x1004 => 1252, 0xB => 437, 0x1 => 0x409, 0x11 | 0x19 => 2, _ => 0 }; if n >= 2 { wr(b as usize, v); } return 2; } sized(locale(t), b, n) }
    GetLocaleInfoEx(l: W, t: u32, b: *mut u16, n: i32) -> i32 { GetLocaleInfoW(0, t, b, n) }
    EnumSystemLocalesW(f: usize, k: u32) -> i32 { let f: extern "win64" fn(W) -> i32 = std::mem::transmute(f); f(wide("00000409").as_ptr()); 1 }
    GetUserNameExW(k: u32, b: *mut u16, n: *mut u32) -> i32 { let s = if k == 2 { "AXIOM\\axiom" } else { "axiom" }; let r = out_w(s, b, *n); let fine = r as usize == s.len(); *n = r; if !fine { set_error(234); } fine as i32 }
    GetWindowsDirectoryA(b: *mut u8, n: u32) -> u32 { out_a("C:\\Windows", b, n) }

    // Text
    IsCharAlphaW(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_alphabetic()) as i32 }
    IsCharAlphaNumericW(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_alphanumeric()) as i32 }
    CharUpperBuffW(p: *mut u16, n: u32) -> u32 { change(p, n as usize, up); n }
    CharLowerBuffW(p: *mut u16, n: u32) -> u32 { change(p, n as usize, low); n }
    _wcsupr(p: *mut u16) -> *mut u16 { change(p, wlen(p), up); p }
    _wcslwr(p: *mut u16) -> *mut u16 { change(p, wlen(p), low); p }
    _wcsrev(p: *mut u16) -> *mut u16 { std::slice::from_raw_parts_mut(p, wlen(p)).reverse(); p }
    iswprint(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| !c.is_control()) as i32 }
    iswxdigit(c: u16) -> i32 { char::from_u32(c as u32).is_some_and(|c| c.is_ascii_hexdigit()) as i32 }
    wcstol(s: W, e: *mut usize, b: i32) -> i32 { (number(s, e, b, true) as i64).clamp(i32::MIN as i64, i32::MAX as i64) as i32 }
    wcstoul(s: W, e: *mut usize, b: i32) -> u32 { let v = number(s, e, b, false); if v as i64 > u32::MAX as i64 || v == u64::MAX { u32::MAX } else { v as u32 } }
    _wcstoi64(s: W, e: *mut usize, b: i32) -> i64 { number(s, e, b, true) as i64 }
    _wcstoui64(s: W, e: *mut usize, b: i32) -> u64 { number(s, e, b, false) }
    _wtol(s: W) -> i32 { wcstol(s, std::ptr::null_mut(), 10) }
    _wtoi64(s: W) -> i64 { number(s, std::ptr::null_mut(), 10, true) as i64 }
    wcstod(s: W, e: *mut usize) -> f64 { let t = userland::cstr(&String::from_utf16_lossy(std::slice::from_raw_parts(s, wlen(s))).replace(|c: char| !c.is_ascii(), "?")); let mut end = std::ptr::null_mut(); let v = libc::strtod(t.as_ptr(), &mut end); give(e, s as usize + (end as usize - t.as_ptr() as usize) * 2); v }
    wcsspn(s: W, k: W) -> usize { let k = std::slice::from_raw_parts(k, wlen(k)); std::slice::from_raw_parts(s, wlen(s)).iter().take_while(|c| k.contains(c)).count() }
    wcscspn(s: W, k: W) -> usize { let k = std::slice::from_raw_parts(k, wlen(k)); std::slice::from_raw_parts(s, wlen(s)).iter().take_while(|c| !k.contains(c)).count() }
    wcspbrk(s: W, k: W) -> usize { let n = wcscspn(s, k); if n == wlen(s) { 0 } else { s as usize + n * 2 } }
    wcsncat(d: *mut u16, s: W, n: usize) -> *mut u16 { let l = wlen(s).min(n); let at = d.add(wlen(d)); std::ptr::copy(s, at, l); *at.add(l) = 0; d }
    wcsncpy_s(d: *mut u16, room: usize, s: W, n: usize) -> i32 { let l = wlen(s).min(n); if l >= room { if n != usize::MAX { if room > 0 { *d = 0; } return 34; } std::ptr::copy(s, d, room - 1); *d.add(room - 1) = 0; return 80; } std::ptr::copy(s, d, l); *d.add(l) = 0; 0 }
    wcsncat_s(d: *mut u16, room: usize, s: W, n: usize) -> i32 { let at = wlen(d); wcsncpy_s(d.add(at), room - at, s, n) }
    wcstok(s: *mut u16, k: W, keep: *mut usize) -> usize {
        // The newer form keeps its place in `keep`; the older one keeps it per thread.
        let own = (keep as usize) < 65536;
        let p = if !s.is_null() { s as usize } else if own { WTOKEN.with(|t| t.get()) } else { *keep };
        let save = |v| if own { WTOKEN.with(|t| t.set(v)) } else { *keep = v };
        if p == 0 { return 0; }
        let p = p + wcsspn(p as W, k) * 2;
        if rd::<u16>(p) == 0 { save(0); return 0; }
        let e = p + wcscspn(p as W, k) * 2;
        if rd::<u16>(e) == 0 { save(0); } else { wr(e, 0u16); save(e + 2); }
        p
    }
    wcstok_s(s: *mut u16, k: W, keep: *mut usize) -> usize { wcstok(s, k, keep) }
    StrStrIW(a: W, b: W) -> usize { find_in(a, b, true, usize::MAX) }
    StrStrW(a: W, b: W) -> usize { find_in(a, b, false, usize::MAX) }
    StrStrNIW(a: W, b: W, n: u32) -> usize { find_in(a, b, true, n as usize) }
    StrCmpNIW(a: W, b: W, n: i32) -> i32 { crt::_wcsnicmp(a, b, n as usize) }
    StrCmpNW(a: W, b: W, n: i32) -> i32 { crt::wcsncmp(a, b, n as usize) }
    StrCmpIW(a: W, b: W) -> i32 { crt::_wcsicmp(a, b) }
    StrCmpW(a: W, b: W) -> i32 { crt::wcscmp(a, b) }
    PathFindFileNameW(p: W) -> usize { let s = std::slice::from_raw_parts(p, wlen(p)); p as usize + s.iter().rposition(|c| matches!(*c, 92 | 47 | 58)).map_or(0, |i| i + 1) * 2 }
    PathFindExtensionW(p: W) -> usize { let s = std::slice::from_raw_parts(p, wlen(p)); p as usize + s.iter().rposition(|c| matches!(*c, 46 | 92 | 47)).filter(|i| s[*i] == 46).unwrap_or(s.len()) * 2 }
    PathFileExistsW(p: W) -> i32 { (GetFileAttributesW(p) != u32::MAX) as i32 }
    PathCombineW(o: *mut u16, d: W, f: W) -> *mut u16 { named(wname(d).and_then(|d| Ok((d, wname(f)?))), std::ptr::null_mut(), |(d, f)| { let r = if d.is_empty() || f.starts_with('\\') || f.get(1..2) == Some(":") { f } else { format!("{}\\{f}", d.trim_end_matches('\\')) }; if r.len() >= 260 { return std::ptr::null_mut(); } out_w(&r, o, 260); o }) }
    _wgetenv(n: W) -> usize { let k = userland::cstr(&wstr(n)); let v = crt::getenv(k.as_ptr()); if v == 0 { return 0; } static KEPT: std::sync::Mutex<Vec<(String, usize)>> = std::sync::Mutex::new(Vec::new()); let s = astr(v as A); let mut m = KEPT.lock().unwrap(); if let Some(x) = m.iter().find(|x| x.0 == s) { return x.1; } let p = wide(&s).leak().as_ptr() as usize; m.push((s, p)); p }
    _wsplitpath(p: W, d: *mut u16, r: *mut u16, n: *mut u16, e: *mut u16) { let s = crt::given(wname(p), String::new(), |p| p); let (dr, rest) = if s.as_bytes().get(1) == Some(&b':') { s.split_at(2) } else { ("", s.as_str()) }; let i = rest.rfind(['\\', '/']).map_or(0, |i| i + 1); let f = &rest[i..]; let j = f.rfind('.').unwrap_or(f.len()); for (o, t) in [(d, dr), (r, &rest[..i]), (n, &f[..j]), (e, &f[j..])] { if !o.is_null() { out_w(t, o, 260); } } }
    memmove_s(d: *mut u8, room: usize, s: *const u8, n: usize) -> i32 { if n > room { return 34; } std::ptr::copy(s, d, n); 0 }
    asinh(x: f64) -> f64 { x.asinh() }
    acosh(x: f64) -> f64 { x.acosh() }
    atanh(x: f64) -> f64 { x.atanh() }

    // Waiting for finished work
    CreateIoCompletionPort(f: usize, port: usize, key: usize, n: u32) -> usize { if f == usize::MAX && port == 0 { return new_port(); } set_error(87); 0 }
    PostQueuedCompletionStatus(p: usize, n: u32, key: usize, o: usize) -> i32 { port_put(p, (key, o, n)) as i32 }
    GetQueuedCompletionStatus(p: usize, n: *mut u32, key: *mut usize, o: *mut usize, ms: u32) -> i32 { match port_take(p, ms) { Some(x) => { give(key, x.0); give(o, x.1); give(n, x.2); 1 } None => { give(o, 0); 0 } } }
    GetQueuedCompletionStatusEx(p: usize, e: usize, max: u32, got: *mut u32, ms: u32, a: i32) -> i32 { let mut k = 0; while k < max { match port_take(p, if k == 0 { ms } else { 0 }) { Some(x) => { wr(e + k as usize * 32, (x.0, x.1, 0usize, x.2 as usize)); k += 1; } None => break } } give(got, k); (k > 0) as i32 }

    // Signing in to other computers: every way of doing it declines.
    InitSecurityInterfaceA() -> usize { security() }
    InitSecurityInterfaceW() -> usize { security() }
    RegOpenKeyW(k: usize, s: W, r: *mut usize) -> u32 { give(r, 0); 2 }
    RegEnumKeyExW(k: usize, i: u32, n: usize, l: usize, r: usize, c: usize, d: usize, t: usize) -> u32 { 259 }
    RegEnumValueW(k: usize, i: u32, n: usize, l: usize, r: usize, t: usize, d: usize, e: usize) -> u32 { 259 }
    RegDeleteValueW(k: usize, n: W) -> u32 { 2 }
    RegCreateKeyW(k: usize, s: W, r: *mut usize) -> u32 { give(r, 0); 5 }
}
/// The sign-in functions a networking library asks for: all of them decline.
fn security() -> usize { static T: std::sync::OnceLock<[usize; 32]> = std::sync::OnceLock::new(); T.get_or_init(|| { let mut t = [refuse as *const () as usize; 32]; t[0] = 4; t }).as_ptr() as usize }
extern "win64" fn refuse() -> u32 { 0x8009_0302 }
extern "win64" fn yes() -> usize { 1 }
extern "win64" fn no() -> usize { set_error(120); 0 }
fn more() -> Vec<(&'static str, usize)> {
    let mut v = Vec::new();
    for n in ["SetProcessPriorityBoost", "LockFile", "UnlockFile", "HeapCompact", "AreFileApisANSI", "SetThreadLocale", "AddVectoredContinueHandler", "RemoveVectoredContinueHandler", "SetInformationJobObject", "Wow64RevertWow64FsRedirection", "DelayLoadFailureHook"] { v.push((n, yes as *const () as usize)); }
    for n in ["WerSetFlags", "WerGetFlags", "EventRegister", "EventUnregister", "EventWriteTransfer", "CreateJobObjectW", "AssignProcessToJobObject", "IsProcessInJob", "QueryInformationJobObject", "SetThreadContext", "Wow64DisableWow64FsRedirection", "Process32First", "Process32Next", "Process32FirstW", "Process32NextW", "CopyFileExW", "Module32First", "Module32Next", "WaitNamedPipeA", "CertOpenStore", "CertEnumCertificatesInStore", "CertCloseStore", "CertFreeCertificateContext", "CertGetEnhancedKeyUsage", "CertGetIntendedKeyUsage", "CertGetNameStringA"] { v.push((n, no as *const () as usize)); }
    v
}
