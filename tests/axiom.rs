//! Starts AXIOM in a virtual computer, without a window, and uses it.
use std::{fs, io::Write, os::unix::net::UnixStream, path::{Path, PathBuf}, process::{Child, Command, Stdio}, time::{Duration, Instant}};

mod common;
#[path = "common/made_font.rs"]
mod made_font;
use common::*;

#[test]
fn linux_windows_and_dos_programs_run() {
    if !ready() { return; }
    // The same DOS program in the other form DOS knows: an .exe with a header in front.
    let com = fs::read(Path::new(axiom_host::SYSTEM).join("programs/hello-dos.com")).unwrap();
    let size = com.len() + 32;
    let head: [u16; 16] = [0x5A4D, (size % 512) as u16, size.div_ceil(512) as u16, 0, 2, 0x100, 0xFFFF, 0xFFF0, 0xFFFE, 0, 0x100, 0xFFF0, 0x1C, 0, 0, 0];
    let exe = temp("packed.exe");
    fs::write(&exe, head.iter().flat_map(|w| w.to_le_bytes()).chain(com).collect::<Vec<u8>>()).unwrap();
    let t = inside("run", "/programs/hello-linux\necho code $?\n/programs/hello-windows.exe one 'two words'\necho code $?\necho Ada | /programs/hello-dos.com\necho code $?\necho Grace | /programs/packed.exe\necho exe code $?\n", &[("/programs/packed.exe", &exe)]);
    let _ = fs::remove_file(exe);
    has(&t, &["Hello from a Linux program!", "Four threads added 1 to 1,000,000: 500000500000", "{\"one\": 1, \"three\": 3, \"two\": 2}", "code 0",
        "Hello from a Windows program!", "hello-windows.exe one \"two words\"", "Four threads added 0 to 999 and got 499500.", "A file gave back \"kept in a file\", and deleting it worked.", "The billionth second was 2001-09-09 01:46, weekday 0.", "code 7",
        "Hello from a DOS program!", "Nice to meet you, Ada.", "Adding up 1 to 100 gives 5050.", "code 3", "Nice to meet you, Grace.", "exe code 3", "script finished with 0", "disk 0 reads"]);
}

/// The same program runs on this computer's Linux and inside AXIOM and has to see the same things.
#[test]
fn waiting_works_as_it_does_on_linux() {
    if !ready() { return; }
    let here = Command::new(axiom_host::WAITS).output().unwrap();
    let here = String::from_utf8(here.stdout).unwrap();
    has(&here, &["wrong: -22 -22\n"]);
    let t = inside("waits", "echo start\n/programs/waits\necho code $?\n", &[("/programs/waits", Path::new(axiom_host::WAITS))]);
    has(&t, &[&format!("start\n{here}code 0\n")]);
}
#[test]
fn file_calls_do_what_they_say() {
    if !ready() { return; }
    let folder = temp("files");
    fs::create_dir_all(&folder).unwrap();
    let here = Command::new(axiom_host::FILES).arg(&folder).output().unwrap();
    let _ = fs::remove_dir_all(&folder);
    let here = String::from_utf8(here.stdout).unwrap();
    // A folder for temporary files on a file system without these calls would compare the wrong things.
    has(&here, &["swap two files: 0, two one\n", "clear 0x10: 0, 10 bytes, abc....hij\n", "deleted while listing: 0 left\n", "set: 0, 1000000000.123456789\n", "two more: 3 3 3\n", "two names: Ok(\"one\") Ok(\"two\"), [[61, fe], [61, ff]]\n", "not text: 0 -36, listed [255]\n", "[65, ff] [65, ff, 0, 6e, 61, 6d, 65, 64, 0]\ntold its name: 0\n", "folded away by a script: 8\n", "644: there (0, 0, 0), run (-13, -13, -13)\n", "one alone: 0, another: -11 -11, its copy: 0\n", "in a circle: -35, 0, then 0\n", "sendfile: 300000 true, places 300000 300000, at the end 0\n", "into a socket: 300000, 0, place 300000, the same there: true\n"]);
    let t = inside("files", "mkdir /tmp/f\necho start\n/programs/files /tmp/f\necho code $?\n", &[("/programs/files", Path::new(axiom_host::FILES))]);
    has(&t, &[&format!("start\n{here}code 0\n")]);
}
/// When files have filled the memory, deleting them has to work, and listing them comes before that.
#[test]
fn a_full_memory_can_be_emptied() {
    if !ready() || !tools() { return; }
    let t = inside("full", "busybox sh -c 'mkdir /tmp/big; cd /tmp/big; i=0; while head -c 4000000 /dev/zero > f$i 2> /dev/null; do i=$((i + 1)); done; echo stopped; ls | wc -l; echo listed; cd /; rm -r /tmp/big; echo gone $?; ls -d /tmp/big'\necho again > /tmp/again\ncat /tmp/again\n", &[]);
    has(&t, &["stopped\n", "listed\ngone 0\n", "/tmp/big: No such file or directory", "again\n", "script finished with 0"]);
    let many: u32 = t.split_once("stopped\n").unwrap().1.lines().next().unwrap().trim().parse().unwrap();
    assert!(many > 100, "{t}");
}
#[test]
fn local_sockets_work_as_they_do_on_linux() {
    if !ready() { return; }
    let here = Command::new(axiom_host::LOCALS).output().unwrap();
    let here = String::from_utf8(here.stdout).unwrap();
    has(&here, &["listen on datagrams: -95 -95\n"]);
    let t = inside("locals", "echo start\n/programs/locals\necho code $?\n", &[("/programs/locals", Path::new(axiom_host::LOCALS))]);
    has(&t, &[&format!("start\n{here}code 0\n")]);
}
/// Without the kernel's own messages: they come on the same line, between those of the programs.
fn unlogged(t: &str) -> String { t.split_inclusive('\n').filter(|l| !l.starts_with("[axiom] ")).collect() }
/// What a program of AXIOM's own that prints facts says to these words, here and inside AXIOM.
fn agrees(name: &str, program: &str, parts: &str, known: &str) {
    if !ready() { return; }
    let here = Command::new(program).args(parts.split(' ')).output().unwrap();
    let here = String::from_utf8(here.stdout).unwrap();
    has(&here, &[known]);
    let t = inside(name, &format!("echo start\n/programs/facts {parts}\necho code $?\n"), &[("/programs/facts", Path::new(program))]);
    has(&unlogged(&t), &[&format!("start\n{here}code 0\n")]);
}
#[test]
fn one_program_is_the_terminal_of_another() { agrees("terms", axiom_host::TERMS, "opening talking closing waiting filling typing", "the first end waited from before it was open: \"x\" error 5\n"); }
#[test]
fn whose_terminal_it_is() { agrees("terms-whose", axiom_host::TERMS, "sizes owning leaving ended numbers", "in front, when the leader has ended: \"1+18\"\n"); }

/// Memory that programs hand to each other relies on what a seal forbids.
#[test]
fn seals_hold() { agrees("seals", axiom_host::SEALS, "seals busy", "another program has it: -16\nit let go: 0\n"); }
#[test]
fn a_number_is_opened_again() { agrees("opened", axiom_host::SEALS, "opened", "to read: \"one\" 0 -9 1 then \"two\"\n"); }
#[test]
fn a_program_lists_its_threads() { agrees("threads", axiom_host::SEALS, "threads", "four: 6 true\n"); }

/// A program that forbids itself something is held to it, as on Linux. Every browser's pages sit behind that.
#[test]
fn filters_hold() {
    agrees("filters", axiom_host::FILTERS, "arguments lists answers signal", "answer 4711, ran 31, saw [1f, 1234, 1, 1, 6e, c000003e, 6e, 1]\n");
    agrees("filters-heirs", axiom_host::FILTERS, "heirs together threads", "another program's thread: [-3, -3, -3]\n");
    agrees("filters-ends", axiom_host::FILTERS, "ends odd", "all at once after exec: 0\n");
    if !ready() { return; }
    let t = inside("filters-own", "/programs/filters own\necho code $?\n/programs/filters end\necho code $?\n", &[("/programs/filters", Path::new(axiom_host::FILTERS))]);
    has(&unlogged(&t), &["rooms: [-22, -22, -22, -22, -22, -22]\nrooms, by itself: [-22, -22, -22, -22, -22, -22, -22]\nby itself: 0 0\nno other kinds of numbers: -38\nafter the end: [0, 0, 0]\nnot done: [-22, -22, -22, -22, -22]\n\
        not offered: [-22, -22, -22, -22, -22]\nanswers without anybody: [-95, -95]\nAXIOM's own: [-40, -40, -40, -40]\na file is still there: 0\ncode 0",
        "filters tried something it had forbidden itself and was closed. AXIOM and your other programs are fine.", "code 159"]);
}

/// Which programs and threads have one folder, one root and one mask for new files, and when they part. A browser puts itself into an empty root through a helper that shares them.
#[test]
fn folders_are_shared() { agrees("rooms-folders", axiom_host::ROOMS, "folders", "a thread that doesn't share: 0, then /tmp 22\n"); }

/// What a program in a user room is called, by every call that says it, who writes the maps, and which rights it has. From user_namespaces(7) and
/// capabilities(7): this computer gives a program in a new user room no rights, so nothing can be compared.
#[test]
fn user_rooms() {
    if !ready() { return; }
    let t = inside("rooms-users", "/programs/rooms users\necho code $?\n", &[("/programs/rooms", Path::new(axiom_host::ROOMS))]);
    has(&unlogged(&t), &[r#"outside: [0, 0, 0, 0] [0, 0, 0, 0, 0, 0] stat [0, 0] statx [0, 0] peer [0, 0] signal 0 ["Uid: 0 0 0 0", "Gid: 0 0 0 0"] | [0, 0, 0] | 0 0 4294967295 allow
a new room: 0, [65534, 65534, 65534, 65534] [65534, 65534, 65534, 65534, 65534, 65534] stat [65534, 65534] statx [65534, 65534] peer [65534, 65534] signal 65534 ["Uid: 65534 65534 65534 65534", "Gid: 65534 65534 65534 65534"]
  [1ffffffffff, 1ffffffffff, 0] |  |  allow
another before the map: -1
the maps: [-1, -22, -22, -1] [4, 9, 9] [-1, -1, -1]
with them: [1000, 1001, 1000, 1001] [1000, 1000, 1000, 1001, 1001, 1001] stat [1000, 1001] statx [1000, 1001] peer [1000, 1001] signal 1000 ["Uid: 1000 1000 1000 1000", "Gid: 1001 1001 1001 1001"]
  1000 0 1 | 1001 0 1 deny
setting them: [(0, -22), (0, -22), (0, -22)] [(0, -22), (0, -22), (0, -22)]
groups: -1 0
giving away: [0, -22, 0, -22]
another room: [0, 4, -1, 9], Some("[5, 65534, 5, 65534] [5, 5, 5, 65534, 65534, 65534]")
a room at once: 0
started: [1000, 1000, 1000, 1000] [0, 0, 0]
started: [0, 0, 0, 0] [1ffffffffff, 1ffffffffff, 0]
started: [0, 0, 0, 0] [200000, 200000, 0]
rights: [0, -1, -1, -1] then [200001, 200000, 0]
by number: [-1, 0]
a thread has its own: [0, 0, 0], [200001, 200000, 0]
without them: [-1300, -1]
from outside: [4, 5, 5] 7 0 1
called now: 7 8
it ended: 0
not together: [-22, -22] -22
one that shares a folder and goes: 0, then /tmp 22
deep: 32, then [-28, 4, -1, -1]
others in /proc: [-1300, -1300, -1300, -200]
in pieces: [-22, -22, 4, -22]
not in a user room: [-1, -1, -1]
code 0
"#]);
}

/// A program that went into an empty root finds nothing by any path, makes nothing, and doesn't get out by what it had open. From chroot(2) and path_resolution(7);
/// where AXIOM says no to more than Linux, spec 46 says so.
#[test]
fn an_empty_root_is_empty() {
    if !ready() { return; }
    let t = inside("rooms-root", "/programs/rooms root\n/programs/rooms numbers\necho code $?\n", &[("/programs/rooms", Path::new(axiom_host::ROOMS))]);
    has(&unlogged(&t), &[r#"without a right: [-1, -1, -1, -2, -20]
elsewhere: [-1, -1, -1, -1, -1, -2, -20, -2]
the helper: 0, now in / 22
through what is no folder: [-20, -20, -20]
the root itself: [[1, 1, 0, 0, 0, 0, -22, -1, 0, -1], [1, 1, 0, 0, 0, 0, -22, -1, 0, -1], [1, 1, 0, 0, 0, 0, -22, -1, 0, -1], [1, 1, 0, 0, 0, 0, -22, -1, 0, -1], [1, 1, 0, 0, 0, 0, -22, -1, 0, -1], [1, 1, 0, 0, 0, 0, -22, -1, 0, -1]]
a name in it: [[-2, -2, -2, -2, -2, -2, -2, -2, -2, -2], [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2], [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2], [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2], [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2], [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2]]
taking it away: [[-17, -17], [-2, -2], [-2, -2]]
making one: [[-13, -13, -13, -13, -13], [-13, -13, -13, -13, -13], [-2, -2, -2, -2, -2]]
listed: [".", ".."], through it: [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2] [-2, -2, -2, -2, -2, -2, -2, -2, -2, -2] [-13, -13, -13, -13, -13]
its rights and times: [-1, -1, 0]
moved into it: [-13, -13, -2]
an older folder: [1, 1, 0, 0, 0, 0, -22, 0, 0, 0] [1, 1, 0, 0, 0, 0, -22, 0, 0, 0]
older /proc: [0, 0, -2, -2, -2, -2]
read: ["(unreachable)/", "/programs/rooms"]
by its number: [0, -2, -2]
back in: 0 (unreachable)/etc 22
from there: 0 -2 0
and back: 0 / 22
sockets: [-2, -2]
programs: [-2, -2]
a loader that is there, and one that isn't: [[-8, -8], [-8, -8]]
another room, another root: -1 2 -1
AXIOM's own calls: [-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1]
a child: -2 / 22
/ 22
it looks: -2 0
one that parts first: 0, /tmp 22 true
handed out: [".", ".."] -2 0 (unreachable)/ 22
in it, with a root of one's own: -2 0
"#, "its name is its own: 0\nanother has it: 512\nnobody has it: 512, a pipe: 512\ncode 0\n"]);
}

/// Programs in a room with numbers of their own: what they are called, whom they can name, reach and see, what number 1 hears and takes over, and that all ends with it.
/// From pid_namespaces(7), clone(2), kill(2), wait(2), unix(7). `/proc` has the outermost numbers until 89, and `kill(0)` stays in the room, which Linux lets out.
#[test]
fn process_rooms() {
    if !ready() { return; }
    let t = inside("rooms-counts", "/programs/rooms counts\necho code $?\n", &[("/programs/rooms", Path::new(axiom_host::ROOMS))]);
    has(&unlogged(&t), &[r#"without a right: [-1, -22, -22]
later children only: -22
made and taken away in /proc: [-2, -2, -2, -1, -1, -20]
with the sender's own words: [[-1, -1, 0], [0, 0, 0]]
a lock outside: 0
a letter with another's name: -1, with its own: 1 true
made: true
number 1 is [1, 1, 0, 0, 0], set_tid_address 1
reaches out: [-3, -3, -3, -3, -3, -3, -3, -3, -3, -3, -10, -3]
to all and to its group: [-3, 0, 1]
a letter from outside: 0, the peer 0, one with outer names: -1, 1
a lock of somebody outside: (0, 0)
a session: 1, [1, 1, 0, 1, 1]
a child is [2, 2, 1, 1, 1], and was told 2
signals to number 1: [0, 0, 0, 0]
its maker calls it 2 2, it ended: code 0, heard 2
a thread: 3, a child of it: 5
in groups: [0, 6, 0, 1, -1, 0, 9]
deeper it is [1, 1, 0, 0, 0], told 1
another room in it: 7, code 0
from a child: [10, 1, 0], the first end that nobody asked about: [17, 1, 2, 0]
in /proc: (1, 1) (1, 1), self is true, who made it: -2
by a folder from outside: -2
a folder outside, and nobody's: [[-2, -2, -2, -2], [-2, -2, -2, -2]]
started through it: [[-8, -8], [-8, -8]]
a listing's places are those of what it shows: true
words of a child that calls itself 5: [-1, 1, 0]
a letter from inside: true, heard 0
words from outside: [34, -1, 0, 0]
now one from outside: [10, 0, 0, 0]
it ended: code 0
told outside: [17, 1, 1]
AXIOM's own calls: [-1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1], the clock's page: -14
to all: -3
number 1 heard 0
15: goes on, then ended by 9
1: goes on, then ended by 9
2: goes on, then ended by 9
9: ended
9 and 19 from a child to its group: [(0, "ended by 9"), (0, "ended by 9")], and number 1 goes on
a timer of its own with 9: 0 0
a timer of its own with 19: 0 0
and it goes on
the first thread has gone: /tmp 22, others see "/tmp"

rooms touched memory that isn't its own and was closed. AXIOM and your other programs are fine.
number 1 crashes: ended by 11
it is still there

rooms did something it isn't allowed to and was closed. AXIOM and your other programs are fine.
it aborts: ended by 11
filter: 0
its own filter: ended by 31
a child of the child: code 0, then 1, it is number 3
the end: code 0, and then the pipe says 0
told to a newer thread: code 0, and then the pipe says 0
so many in each other, and then: 3228
nobody is left: -10
code 0
"#]);
}

/// Programs in a room with a network of its own: no way out, ports and names of its own, and sockets that stay where they were made. From network_namespaces(7), unix(7), ip(7).
#[test]
fn network_rooms() {
    if !ready() { return; }
    let t = inside("rooms-nets", "/programs/rooms nets\necho code $?\n", &[("/programs/rooms", Path::new(axiom_host::ROOMS))]);
    has(&unlogged(&t), &[r#"without a right: -1 -1
outside: [0, 0, 0, 0, 0, 0, 0]
a connection from outside: 0
a room of its own: true
ways out: [[-101, -101, -101], [-101, -101, -101], [-101, -101, -101], [-101, -101, -101], [-101, -13, -13]]
an echo: -101
addresses: [-99, -99, 0, 0, -98, 0, 0]
names without a file: [-111, 0, 0, 0, -98, 0]
names with one: 0
one from outside: 1 1 true
AXIOM's own calls: [-1, -1, -1, -1], turning off: -1, no call at all: [-38, -38]
it is in the same: true
a child: 0 -101
ports only it has: [0, 0, 0]
to its ports: -111 [1, 1]
from outside: [0, -111, -111, 1, 0]
what came to them: -11 -11
it ended: code 0
alone: [0, 4, 6, 6] 0, 1 -101
once more: 0
a thread that goes: [0, -101]
the first one stays: 1 true
one that has ended: [Ok(0), Ok(0), Err(Some(2))]
looked at by name only: [[-13, -13], [-13, -13], [-13, -13]]
code 0
"#]);
}

/// A browser stops when it is the administrator, which every program here is until 50. This starts one as somebody else.
#[test]
fn as_person_starts_a_program() {
    if !ready() { return; }
    let script = "/axiom/as-person busybox id\n/axiom/as-person /programs/rooms values\n/axiom/as-person busybox sh -c 'echo $HOME $USER $LOGNAME; exit 7'\necho code $?\n/axiom/as-person\necho code $?\n\
        /axiom/as-person nothing-like-it\necho code $?\n/axiom/as-person /etc/hostname\necho code $?\n/axiom/as-person /tmp\necho code $?\n/axiom/as-person /programs/hello.exe\n/axiom/as-person /axiom/as-person busybox id\necho code $?\nbusybox id -u\n";
    let t = inside("as-person", script, &[("/programs/rooms", Path::new(axiom_host::ROOMS))]);
    has(&unlogged(&t), &["uid=1000 gid=1000", "started: [1000, 1000, 1000, 1000] [0, 0, 0]\n", "/home person person\ncode 7\n",
        "as-person starts a program as somebody who isn't the administrator: as-person PROGRAM and what it is to do.\ncode 2\n", "There is no program called nothing-like-it.\ncode 127\n",
        "/etc/hostname couldn't be started", "code 126\n", "/tmp couldn't be started", "uid=1000 gid=1000", "\n0\n"]);
}

/// A program takes the steps of Chromium's zygote itself, and then what comes out tries everything to get at files, programs, sockets and AXIOM's own calls outside: with rooms alone, and
/// with a filter too. The same tries without either get through by the dozen, or this would prove nothing. Those that are named here do. Some of the others can't get through anywhere, and say
/// nothing about rooms: mounting, a child for its parent, going back out of an empty root, raising rights that nobody outside has, and addresses beyond a network that leads nowhere.
#[test]
fn a_room_holds() {
    if !ready() { return; }
    let t = unlogged(&inside("rooms-holds", "/programs/rooms holds\necho code $?\n", &[("/programs/rooms", Path::new(axiom_host::ROOMS))]));
    let quiet = "  and it noticed: (0, false, false, false, false, false, Some(\"untouched\"))\n";
    has(&t, &["doors: [0, 0, 0, 0, 0, 0, 0]\n", &format!("rooms alone: 0 through: \n{quiet}the filter is on: 0\nrooms and a filter: 0 through: \n{quiet}neither: "), "it goes on to the end: code 0\ncode 0"]);
    let free = t.split("neither: ").nth(1).unwrap().split('\n').next().unwrap();
    for what in ["read /etc/hostname", "list /", "ask /home", "change /tmp/rooms-goal", "empty /tmp/rooms-goal", "make in /tmp", "go to /etc", "start /bin/busybox", "signal it", "see it", "change it", "join it", "signal its parent", "signal all", "call @rooms-goal", "call /tmp/rooms-goal-sock", "call [127, 0, 0, 1]", "AXIOM's a00b", "be somebody else", "a room"] {
        assert!(format!(", {},", free.split_once("through: ").unwrap().1).contains(&format!(", {what},")), "even without walls this doesn't work: {what}\n{free}");
    }
    // By signals, at each of its doors, in its limits and in its file.
    let noticed = t.split("neither: ").nth(1).unwrap().split('\n').nth(1).unwrap();
    assert!(noticed.ends_with(", true, true, true, true, true, Some(\"untou\"))") && !noticed.contains("(0,"), "without walls it should have noticed all of it: {noticed}");
}

/// `prctl`: each request does what it says or is refused. Browsers build their protection on that.
#[test]
fn prctl_tells_the_truth() {
    agrees("asks", axiom_host::ASKS, "flags names", "lines about memory: 1\n");
    agrees("asks-family", axiom_host::ASKS, "signals makers children", "signal 17 for the one handed on true, code 1, status 5\n");
    if !ready() { return; }
    // Linux answers these otherwise: nobody has rights in AXIOM.
    let t = inside("asks-own", "/programs/asks list\necho code $?\n", &[("/programs/asks", Path::new(axiom_host::ASKS))]);
    has(&t, &["filters: 0 -14 -13 -14 -22 -13\nstill answered: true\nrights: [(0, -1), (0, -1), (-22, -1), (-22, -1), (-22, -1)]\ncounted with 23: 41\ncounted with 47: 41\nbits: 0 -1 16 -1\n\
        rights that stay: [0, -22, -1, -22, 0, -22, 0, -22, -22, -22, -22, -22]\n\
        answered otherwise than 22: [1, 2, 3, 4, 7, 8, 15, 16, 21, 23, 24, 27, 28, 36, 37, 39]\ncode 0"]);
    assert!(!t.contains("told yes to system call 157"), "{t}");
    let t = inside("asks-crowd", "/programs/asks crowd\necho code $?\n", &[("/programs/asks", Path::new(axiom_host::ASKS))]);
    has(&t, &["ended with 0: [\"ended with 11\"]\ntop, true: 300, left 0\nbottom, true: 300, left 0\nall, true: 300, left 0\ntop, false: 300, left 0\nbottom, false: 300, left 0\nall, false: 300, left 0\n\
        until there were no more: true\nthe others go on: true true\nended with 0\nroom again: ended with 5\ncode 0"]);
}
/// Many threads or programs that end at once end in one round, and until then nobody else has a turn, neither the mouse nor sound.
#[test]
fn others_go_on_when_many_end() {
    if !ready() { return; }
    let t = inside("asks-others", "/programs/asks others\necho code $?\n", &[("/programs/asks", Path::new(axiom_host::ASKS))]);
    has(&t, &["threads: no wait\nthreads and 18: no wait\nprograms: no wait\nprograms that take over: no wait\nprograms that take over, and 18: no wait\nfilters: no wait\ncode 0"]);
}
/// A service chooses its name, and what `services` says about its memory comes from the same file.
#[test]
fn a_name_says_nothing_about_memory() {
    if !ready() { return; }
    let of = |name: &str| { let (at, b) = service(name, "", ""); (at, String::from_utf8(b).unwrap().replace("/t/serves ", &format!("/t/asks poses {name}")).into_bytes()) };
    let t = with_services("poses", "/axiom/services watch /t/half.service /t/lines.service &\nbusybox sleep 1\nservices\n", &[of("half"), of("lines"), ("/t/asks".into(), fs::read(axiom_host::ASKS).unwrap())], None);
    for name in ["half", "lines"] {
        let l = t.lines().find(|l| l.starts_with(name)).unwrap_or_else(|| panic!("{t}"));
        let memory: f64 = l.split(" MB").next().unwrap().rsplit(' ').next().unwrap().parse().unwrap_or_else(|_| panic!("{l}"));
        assert!(l.contains(" on ") && memory > 0.1, "{l}");
    }
}

/// A program and those it starts have one memory until somebody writes, and nobody can tell, except by how little it takes.
#[test]
fn memory_is_shared_until_written() {
    agrees("pages", axiom_host::PAGES, "family rights system threads files", "first [1, 2, 30, 4], its child [10, 2, 3, 4], and that one's [10, 20, 3, 4], ended 0\n");
    if !ready() { return; }
    // QEMU's own processor keeps a page's old rights until it is told that they changed. KVM hid it when AXIOM forgot to say so.
    let here = Command::new(axiom_host::PAGES).args(["family", "rights", "system", "files"]).output().unwrap();
    let (t, _) = changed_run("pages-tcg", "echo start\n/programs/pages family rights system files\necho code $?\n", &[("/programs/pages", Path::new(axiom_host::PAGES))], &[("kvm", "tcg"), ("host", "max")], &[], false, ("script finished", 1));
    has(&t, &[&format!("start\n{}code 0\n", String::from_utf8(here.stdout).unwrap())]);
    let bash = Path::new("/usr/bin/bash");
    let extra = [("/programs/pages", Path::new(axiom_host::PAGES)), ("/programs/bash", bash)];
    let t = inside("pages-cost", "/programs/pages cost\necho code $?\n", &extra[..1 + bash.exists() as usize]);
    has(&t, &["large 1\ncode 0"]);
    let line = |first: &str| t.lines().find(|l| l.starts_with(first)).unwrap_or_else(|| panic!("no {first}\n{t}")).split(' ').filter_map(|w| w.parse().ok()).collect::<Vec<i64>>();
    let ([started, read, wrote, right, left], [a, b, c]) = (line("child ")[..].try_into().unwrap(), line("lost ")[..].try_into().unwrap());
    // In KB: 128 MB in use, of which the child wrote 4.
    assert!(started < 2048 && read < 2048 && (4096..6144).contains(&wrote) && right == 1 && left < 64, "{t}");
    assert!([a, b, c].iter().all(|l| l.abs() < 64), "{t}");
    // The second and later copies of a program with libraries.
    if bash.exists() { let each = line("each "); assert!(each.len() == 10 && each[1..].iter().all(|k| *k < 500), "{t}"); }
}

/// Stopping, going on, what a parent hears of it, and the time that was used.
#[test]
fn stopping_works_as_it_does_on_linux() { agrees("jobs", axiom_host::JOBS, "calls reports details used orphans", "its shell ended, stopped: 1 came Some(1), 18 came Some(1)\n"); }

#[test]
fn who_may_use_a_terminal() { agrees("behind", axiom_host::JOBS, "keys behind groups", "goes on behind: stopped by 21\n"); }

/// What a program may have, and what it hears when it has all of that.
#[test]
fn limits_work_as_they_do_on_linux() { agrees("limits", axiom_host::LIMITS, "numbers files size memory written", "in parts: 100, signal 0; again -27, signal 25\n"); }
/// Timers that send a signal, and what a program is told of who sent one.
#[test]
fn timers_ring_as_they_do_on_linux() { agrees("rings", axiom_host::RINGS, "making setting ringing", "somebody, then the timer: [0, -2]\nthe timer, then somebody: [-2]\n"); }
/// Vulkan's library waits like this for a picture. Told that the time was over, it showed one that nobody had drawn, again and again.
#[test]
fn far_ahead_is_not_over() { agrees("rings-far", axiom_host::RINGS, "far", "a number, until: far [(-4, 1), (-4, 1), (-4, 1)], no time [(-22, 0), (-22, 0)]\n"); }
/// Where AXIOM's timers say no and Linux doesn't.
#[test]
fn some_timers_there_are_not() {
    if !ready() { return; }
    let t = inside("rings-own", "/programs/facts own\n", &[("/programs/facts", Path::new(axiom_host::RINGS))]);
    has(&t, &["clocks: [-95, -95, -95, -95, -95, -95], [-1, -1]\nsilent and off: 0, (0, 0)\nthe most: 0 31 -11, one place free again: 0 5\nended with 0\n"]);
}
#[test]
fn who_sent_a_signal() {
    let real = format!("{:?}", axiom_host::computer(Path::new("x")).unwrap()).contains("kvm");
    agrees("rings-who", axiom_host::RINGS, if real { "who waiting faults chip" } else { "who waiting faults" }, "a function: (0, 0), three times true, deleted 0\n");
}
#[test]
fn programs_and_threads_have_a_limit() {
    if !ready() { return; }
    let t = inside("limits-own", "/programs/facts others\n/programs/facts with 6 1 /axiom/shell -c 'busybox echo oops'\n/programs/facts with 7 3 /axiom/shell -c 'echo oops > /home/x'\n", &[("/programs/facts", Path::new(axiom_host::LIMITS))]);
    has(&t, &["none: -11 true\nthree more: true, and no fourth: -11\none that ended still counts: -11, closed by 9, and then not: true\nwhat is too large doesn't start, and this goes on: ended with 12\nmuch of it shared: a child ended with 7\n(true, -12, true, -12)\nover what is reserved: ended with 7\nthe most is one for each MB: true\nended with 0\n",
        "too many programs are running already. Close one of them, or restart AXIOM.", "too many files are open already"]);
    assert!(!t.contains("oops"), "{t}");
    // The kernel started it, but it never hears of those that ended. What is kept back isn't for them.
    has(&inside("limits-unheard", "unheard", &[("/axiom/shell", Path::new(axiom_host::LIMITS))]), &["no more than others may: true, but many: true"]);
    // What `exec` sets aside for the stack is 8 MB and isn't counted.
    if !tools() { return; }
    has(&inside("limits-small", "/programs/facts with 9 6291456 /bin/busybox echo it fits\n/programs/facts with 2 1048576 /bin/busybox echo it fits here too\n", &[("/programs/facts", Path::new(axiom_host::LIMITS))]), &["\nit fits\n", "\nit fits here too\n"]);
    // Somebody has all of them. A program that the kernel started, like this shell, still gets a few: eight that live, and no ninth.
    let t = inside("limits-all", &format!("/programs/facts fill &\nbusybox sleep 1\nbusybox echo first\n{}busybox echo second\nbusybox sh -c 'busybox echo oops; busybox echo oops'\nbusybox sleep 60 &\nbusybox echo oops\n", "busybox sleep 60 &\n".repeat(6)), &[("/programs/facts", Path::new(axiom_host::LIMITS))]);
    has(&t, &["all are taken\nfirst\nsecond\n", "too many programs are running already."]);
    assert!(!t.contains("oops"), "{t}");
}
/// Each one starts two more, and nobody waits for them. A person has to be able to end that, and must not notice it much until then.
#[test]
fn a_program_that_starts_others_without_end() {
    if !ready() || !tools() { return; }
    let data = save_disk("without-end", 4096);
    let mut d = desk_with("without-end", &data, &[("/t/s", b"f() { f | f & }\nf\nbusybox sleep 1000\n"), ("/t/n", b"set -- /proc/[0-9]*\necho $# >> /home/n\necho counted\n")]);
    d.r.but = vec!["Terminal".into()];
    d.terminal("b u s y b o x spc s h spc slash t slash s");
    std::thread::sleep(Duration::from_secs(5));
    let mut slowest = Duration::ZERO;
    // As a person sees it: each question would take another turn.
    d.r.blind = true;
    for _ in 0..5 {
        for there in [true, false] {
            let at = Instant::now();
            d.r.click(58, 776, 1);
            while shown(&d.r.picture(), "Restart", &draw::UI).is_some() != there { d.r.wait("the menu"); }
            slowest = slowest.max(at.elapsed());
        }
    }
    d.r.blind = false;
    eprintln!("the menu took {slowest:?} at most");
    keep_picture(&mut d, "without-end");
    // A second with KVM, and more where all goes slower.
    assert!(slowest < limit() / 50, "the menu took {slowest:?}");
    // Another terminal can still start something.
    d.terminal("b u s y b o x spc s h spc slash t slash n");
    shows(&mut d, "The other terminal", &["counted"], &draw::MONO);
    d.keys("alt+f4");
    // The first one is in front again. Closing it ends all of them.
    while shown(&d.r.picture(), "counted", &draw::MONO).is_some() { d.r.wait("the other terminal to close"); }
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_millis(500));
    d.terminal("b u s y b o x spc s h spc slash t slash n");
    shows(&mut d, "The third terminal", &["counted"], &draw::MONO);
    let at = Instant::now();
    d.r.ends = true;
    d.keys("p o w e r o f f ret");
    d.off("turning off after a program that starts others without end");
    assert!(at.elapsed() < Duration::from_secs(15), "turning off took {:?}", at.elapsed());
    let t = inside_with("without-end2", "cat /home/n\n", &[], Some(&data));
    let n: Vec<u32> = t.lines().filter_map(|l| l.parse().ok()).collect();
    eprintln!("programs then, and after: {n:?}");
    assert!(n.len() == 2 && n[0] > 500 && n[1] < 20, "{t}");
    let _ = fs::remove_file(data);
}

/// AXIOM's own shell at a terminal. `typed` waits until the screen is still before each of these.
fn typed(name: &str, extra: &[(&str, &Path)], keys: &[&str]) -> String {
    let line = keys.iter().map(|k| quoted(k)).collect::<Vec<_>>().join(" ");
    inside(name, &format!("/programs/facts at /axiom/shell {line}\n"), &[&[("/programs/facts", Path::new(axiom_host::JOBS))], extra].concat())
}
/// A program that stops itself, as some editors do, used to freeze the shell for good.
#[test]
fn a_stopped_program_can_go_on_from_the_shell() {
    if !ready() { return; }
    let t = typed("shell-jobs", &[], &["cd /programs\\r", "fg\\r", "facts stops\\r", "jobs\\r", "echo still here\\r", "fg\\r", "jobs\\r", "facts idle &\\r", "facts stops | facts idle\\r", "^C", "fg 7\\r", "facts stops\\r", "bg\\r", "facts stops\\r", "jobs\\r", "exit\\r", "exit\\r"]);
    let stopped = "facts stops is stopped.\nType fg to go on with it, or bg to let it go on in the background.\n/programs > ";
    has(&t, &["/programs > fg\nThere is nothing to go on with.\n", &format!("/programs > facts stops\nit stops\n\n{stopped}jobs\n[1] stopped  facts stops\n/programs > echo still here\nstill here\n/programs > fg\nfacts stops\nit goes on\n/programs > jobs\n/programs > facts idle &\n[1] running  facts idle\n"),
        "/programs > fg 7\nThere is no job 7. Type jobs for a list.\n", "/programs > bg\n[3] running  facts stops\n", "[1] running  facts idle\n[2] stopped  facts stops | facts idle\n[4] stopped  facts stops\n/programs > exit\nfacts stops | facts idle is stopped and would be closed. Type exit again to close it.\n/programs > exit\n", "the shell: ended with 0\n"]);
}

/// Control+Z in AXIOM's shell: with one program, with several, with one that reads, and for Windows and DOS programs, where it means something else.
#[test]
fn control_z_stops_and_fg_goes_on() {
    if !ready() || !tools() { return; }
    let t = typed("control-z", &[], &["cd /programs\\r", "busybox sleep 100\\r", "^Z", "jobs\\r", "echo back\\r", "bg\\r", "jobs\\r", "fg\\r", "^C", "jobs\\r", "busybox sleep 100 | busybox cat\\r", "^Z", "fg\\r", "^C", "busybox cat\\r", "one\\r", "^Z", "fg\\r", "two\\r", "^D", "busybox cat &\\r", "echo next\\r", "fg\\r", "three\\r", "^D", "exit\\r"]);
    let stopped = |n: &str| format!("^Z\n{n} is stopped.\nType fg to go on with it, or bg to let it go on in the background.\n/programs > ");
    has(&t, &[&format!("/programs > busybox sleep 100\n{}jobs\n[1] stopped  busybox sleep 100\n/programs > echo back\nback\n/programs > bg\n[1] running  busybox sleep 100\n/programs > jobs\n[1] running  busybox sleep 100\n/programs > fg\nbusybox sleep 100\n/programs > jobs\n/programs > ", stopped("busybox sleep 100")),
        &stopped("busybox sleep 100 | busybox cat"), &format!("busybox cat\none\none\n{}fg\nbusybox cat\ntwo\ntwo\n/programs > busybox cat &\n[1] running  busybox cat\n", stopped("busybox cat")), "[1] stopped  busybox cat\n", "/programs > fg\nbusybox cat\nthree\nthree\n/programs > exit\n", "the shell: ended with 0\n"]);
}

/// A program that stops in the middle, having changed how the terminal takes keys. The next one gets it as it was, and the first one again as it had made it.
#[test]
fn a_stopped_program_leaves_the_terminal_in_order() {
    if !ready() || !tools() { return; }
    let t = typed("modes", &[], &["busybox sh -c 'busybox stty -echo; kill -STOP 0; busybox stty; busybox stty echo'\\r", "busybox cat\\r", "seen\\r", "^D", "fg\\r", "exit\\r"]);
    has(&t, &["/home > busybox cat\nseen\nseen\n/home > fg\n"]);
    assert!(t.rsplit("/home > fg\n").next().unwrap().contains("\n-echo"), "{t}");
    // Also when it went on behind in between.
    let t = typed("modes2", &[], &["busybox sh -c 'busybox stty -echo; kill -STOP 0; read x; busybox stty; busybox stty echo'\\r", "bg\\r", "jobs\\r", "fg\\r", "x\\r", "exit\\r"]);
    has(&t, &["/home > jobs\n[1] running"]);
    assert!(t.rsplit("/home > fg\n").next().unwrap().contains("\n-echo"), "{t}");
}
/// What can't start, or not all of it, in every place of a line. The terminal has to come back to the shell, and nothing may be run as if it were a script.
#[test]
fn a_line_that_fails_leaves_the_shell_in_front() {
    if !ready() || !tools() { return; }
    let write = |n: &str, b: &[u8]| { let p = temp(n); fs::write(&p, b).unwrap(); p };
    let mut old = vec![0u8; 128];
    old[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    old.extend(b"\necho ran as a script > /home/oops\n");
    let files = [write("line-old32", &old), write("line-loop", b"#!/programs/loop\n"), write("line-lost", b"#!/nowhere/python\necho ran as a script > /home/oops\n")];
    let t = typed("line-fails", &[("/programs/old32", &files[0]), ("/programs/loop", &files[1]), ("/programs/lost", &files[2])], &["busybox yes | busybox cat > /nowhere/x\\r", "busybox yes | busybox cat < /nowhere/y\\r", "busybox yes 2> /nowhere/z\\r", "busybox sleep 100 |\\r",
        "old32\\r", "loop\\r", "lost\\r", "loop | busybox echo after\\r", "busybox echo before | loop\\r", "busybox sleep 100 | nosuch\\r", "^C", "jobs\\r", "ls /home\\r", "echo still here\\r", "exit\\r"]);
    for f in files { let _ = fs::remove_file(f); }
    has(&t, &["\n/nowhere/x: ", "\n/nowhere/y: ", "\n/nowhere/z: ", "There's an empty command in the middle of that line.\n", "old32: It was made for 32-bit computers.", "\nafter\n", "nosuch: there's no program", "/home > jobs\n/home > ls /home\n", "/home > echo still here\nstill here\n/home > exit\n"]);
    assert!(!t.contains("oops") && !t.contains("not found"), "{t}");
    // One that ends while a command of the shell's own, later in the line, waits for something else. Nobody may wait for it again.
    let t = typed("line-early", &[], &["busybox sleep 100 &\\r", "busybox cat &\\r", "busybox true | fg\\r", "seen\\r", "^D", "echo still here\\r", "exit\\r"]);
    has(&t, &["busybox true | fg\nbusybox cat\nseen\nseen\n", "echo still here\nstill here\n", "the shell: ended with 0\n"]);
}
/// Only a person is asked to say it again.
#[test]
fn a_script_ends_where_it_says() {
    if !ready() || !tools() { return; }
    let t = inside("script-exit", "busybox printf '/programs/facts stops &\\nbusybox sleep 1\\nexit 3\\necho went on\\n' > /home/s\n/axiom/shell /home/s\necho gave $?\nbusybox killall -9 facts\n", &[("/programs/facts", Path::new(axiom_host::JOBS))]);
    has(&t, &["it stops\n", "gave 3\n"]);
    assert!(!t.contains("went on") && !t.contains("Type exit again"), "{t}");
}

/// In Windows, Control+Z is the end of what is typed. For DOS programs it is a key like others.
#[test]
fn control_z_ends_what_a_windows_program_reads() {
    if !ready() { return; }
    let t = typed("windows-end", &[], &["cd /programs\\r", "hello-windows.exe reads\\r", "one\\r", "^Z", "echo gave $?\\r", "facts idle\\r", "^Z", "exit\\r", "exit\\r"]);
    // Afterwards the key means what it meant before.
    // Ended in the middle of it, for a shell that doesn't look after the terminal.
    if tools() { has(&typed("windows-cut", &[], &["cd /programs\\r", "busybox sh\\r", "./hello-windows.exe reads\\r", "^C", "busybox stty -a\\r", "exit\\r", "exit\\r"]), &["eof = ^D;", "susp = ^Z;"]); }
    has(&t, &["exe readsone\n\nread 4\nthe end of what was typed\n/programs > echo gave $?\ngave 3\n", "facts idle is stopped.\nType fg to go on with it"]);
}
/// The keyboard of this computer, the terminal's window and the shell.
#[test]
fn control_z_stops_a_program_in_a_window() {
    if !ready() || !tools() { return; }
    let data = save_disk("window-z", 1024);
    let mut d = desk("window-z", &data);
    d.terminal("b u s y b o x spc s l e e p spc 1 0 0");
    std::thread::sleep(Duration::from_millis(1000));
    d.keys("ctrl+z");
    std::thread::sleep(Duration::from_millis(500));
    d.keys("j o b s spc shift+dot spc slash h o m e slash j ret f g ret");
    std::thread::sleep(Duration::from_millis(500));
    d.keys("ctrl+c");
    std::thread::sleep(Duration::from_millis(500));
    d.keys("e c h o spc d o n e spc shift+dot spc slash h o m e slash d ret");
    keep_picture(&mut d, "control-z");
    d.r.ends = true;
    d.keys("p o w e r o f f ret");
    d.off("turning off after Control+Z");
    has(&inside_with("window-z2", "cat /home/j /home/d\n", &[], Some(&data)), &["\n[1] stopped  busybox sleep 100\ndone\n"]);
    let _ = fs::remove_file(data);
}

/// Unmodified programs from this computer have to print exactly what they print here.
#[test]
fn everyday_linux_programs_agree_with_this_computer() {
    if !ready() { return; }
    let bash = r#"a=(x y z); for i in "${!a[@]}"; do echo "$i=${a[i]}"; done; echo $((2**40)); printf "%05.2f\n" 3.14159; echo "${a[@]^^}"; while read x; do echo "got $x"; done < <(echo one; echo two)"#;
    let perl = r#"my %h=(a=>1,b=>2); print join(",", map {"$_=$h{$_}"} sort keys %h), "\n"; print 2**0.5, "\n"; print join(" ", sort { $a <=> $b } (10, 9, 100, 1)), "\n"; $SIG{ALRM} = sub { print "rang\n" }; alarm 1; sleep 3; print "after\n"; print alarm(9), alarm(0), "\n"; $| = 1; my $at = pack("Sa*x", 1, "/tmp/axiom-perl-$$"); socket(L, 1, 1, 0); bind(L, $at) or die "bind: $!"; listen(L, 1); if (!fork) { socket(C, 1, 1, 0); connect(C, $at) or die "connect: $!"; syswrite(C, "one\ntwo\n"); shutdown(C, 1); print "echoed $_" while <C>; exit } accept(A, L); my @l; while (<A>) { print "heard $_"; push @l, uc } syswrite(A, join("", @l)); close A; wait; unlink "/tmp/axiom-perl-$$""#;
    let (mut script, mut extra, mut wanted) = (String::new(), vec![], vec![]);
    for (from, at, flag, code) in [("/usr/bin/bash", "/programs/bash", "-c", bash), ("/usr/bin/perl", "/programs/perl", "-e", perl)] {
        if !Path::new(from).exists() { skip(&format!("{from} isn't on this computer")); continue; }
        script += &format!("{at} {flag} {}\n", quoted(code));
        extra.push((at, Path::new(from)));
        wanted.push(Command::new(from).args([flag, code]).env("LC_ALL", "C").output().unwrap().stdout);
    }
    if let Some(b) = ["/usr/bin/busybox", "/bin/busybox"].into_iter().find(|b| Path::new(b).exists()) {
        for c in ["seq 1 100000 | md5sum", "seq 1 3000 | sort -r | gzip -c | gunzip -c | sha256sum", "awk 'BEGIN{for(i=0;i<5;i++)s+=i*1.5; print s}'",
            "d=$(mktemp -d); cd $d; touch -d @1000000000 x; stat -c %Y x; ln x b; stat -c %h x; test -x x || echo no; chmod +x x; test -x x && echo yes; cd /; rm -r $d"] {
            script += &format!("busybox sh -c {}\n", quoted(c));
            wanted.push(Command::new(b).args(["sh", "-c", c]).output().unwrap().stdout);
        }
        // This computer's own log says something else, so only what AXIOM prints is looked at.
        script += "busybox sh -c 'echo ready lines: $(dmesg | grep -c \"kernel ready\")'\n";
        wanted.push(b"ready lines: 1\n".to_vec());
    } else { skip("BusyBox isn't on this computer"); }
    // It starts a shell in a terminal of its own, and ends when a signal, read as a file, says that the shell has.
    if Path::new("/usr/bin/script").exists() {
        script += "/programs/script -qec 'echo inside; exit 3' /dev/null\necho script gave $?\n";
        extra.push(("/programs/script", Path::new("/usr/bin/script")));
        wanted.push(b"inside\n".to_vec());
        wanted.push(b"script gave 3\n".to_vec());
    } else { skip("script"); }
    let t = inside("agree", &script, &extra);
    for w in wanted { let w = String::from_utf8(w).unwrap(); assert!(!w.is_empty()); has(&t, &[&w]); }
}

#[test]
fn trouble_is_explained_and_stays_contained() {
    if !ready() { return; }
    let write = |n: &str, b: &[u8]| { let p = temp(n); fs::write(&p, b).unwrap(); p };
    // The first bytes are enough to tell these kinds of files apart.
    let mut arm = vec![0u8; 128];
    arm[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    (arm[16], arm[18]) = (2, 0xB7);
    let mut mac = vec![0u8; 128];
    mac[..8].copy_from_slice(&[0xCF, 0xFA, 0xED, 0xFE, 7, 0, 0, 1]);
    let mut old = vec![0u8; 512];
    old[..2].copy_from_slice(b"MZ");
    old[0x80..0x86].copy_from_slice(b"PE\0\0\x4C\x01");
    (old[0x3C], old[0x94], old[0x98], old[0x99]) = (0x80, 0xE0, 0x0B, 1);
    // A Linux program whose only instruction is one that isn't allowed (ud2), and a DOS
    // program that divides by zero.
    let mut bad = vec![0u8; 0x80];
    bad[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    (bad[16], bad[18], bad[20], bad[24], bad[26], bad[32], bad[52], bad[54], bad[56]) = (2, 62, 1, 0x78, 0x40, 64, 64, 56, 1);
    (bad[64], bad[68], bad[82], bad[90], bad[96], bad[104], bad[113]) = (1, 5, 0x40, 0x40, 0x80, 0x80, 0x10);
    bad[0x78..0x7A].copy_from_slice(&[0x0F, 0x0B]);
    let files = [write("arm", &arm), write("mac", &mac), write("old", &old), write("bad", &bad), write("div", &[0x31, 0xDB, 0xF7, 0xF3]), write("backup", b"name = \"backup\"\nsays = \"Copies\"\nrun = \"/bin/cp /home /backup\"\nrestart = \"always\"\n"), write("cat", b"\x89PNG\r\n\x1A\nmiau")];
    let t = inside("trouble", "/programs/cat.png\necho cat gave $?\nbusybox timeout 3 /axiom/viewer /programs/cat.png\nbusybox timeout 3 /axiom/viewer /home/gone.png\n/axiom/viewer\necho none gave $?\n/programs/arm\n/programs/mac\n/programs/old.exe\n/programs/div.com\n/programs/nothing-here\n/programs/bad\necho bad gave $?\nservices\nservices check /etc/axiom/services/backup.service\n/programs/hello-linux\n",
        &[("/etc/axiom/services/backup.service", &files[5]), ("/programs/arm", &files[0]), ("/programs/mac", &files[1]), ("/programs/old.exe", &files[2]), ("/programs/bad", &files[3]), ("/programs/div.com", &files[4]), ("/programs/cat.png", &files[6])]);
    for f in files { let _ = fs::remove_file(f); }
    has(&t, &["This is a picture, not a program. Double-click it in Files to look at it.", "cat gave 126", "cat.png: This picture is damaged.", "gone.png: There is no such file.", "Say which picture: viewer cat.png", "none gave 1", "different kind of processor", "macOS programs are planned for a later version", "32-bit Windows", "divided by zero", "there's no program or command with that name", "AXIOM and your other programs are fine", "bad gave 132", "Services aren't running, so there is nothing to list.", "backup.service line 4: AXIOM doesn't know \"restart\". Did you mean \"again\"?", "Hello from a Linux program!"]);
}

/// Whether AXIOM reads its start-up disk as it needs it. With `AXIOM_READ_ALL=1` it reads everything first, and the next tests have nothing to look at.
fn as_needed() -> bool { let all = std::env::var_os("AXIOM_READ_ALL").is_some(); if all { eprintln!("not looked at: AXIOM_READ_ALL is set"); } ready() && !all }
/// A script in a computer with this much memory in MB, whose start-up disk can't be read at some places: a file and how far into it.
fn hard_times(name: &str, memory: u32, broken: &[(&str, u64)], script: &str, extra: &[(&str, &Path)], data: Option<&Path>) -> String {
    let [disk, conf, sc, out] = ["img", "conf", "sh", "txt"].map(|e| temp(&format!("{name}.{e}")));
    axiom_host::make_disk(&disk, extra).unwrap();
    let mut from = disk.clone();
    if !broken.is_empty() {
        let b = fs::read(&disk).unwrap();
        // In the disk's list a path comes after its length, and that after the file's sector and length.
        let sector = |path: &str| { let own = [&(path.len() as u16).to_le_bytes()[..], path.as_bytes()].concat(); let at = b.windows(own.len()).position(|w| w == own).expect("it isn't in the disk's list") - 16; u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) };
        let rule = |(path, off): &(&str, u64)| format!("[inject-error]\nevent = \"read_aio\"\nerrno = \"5\"\nsector = \"{}\"\nonce = \"off\"\n\n", axiom_host::image::START as u64 + sector(path) + off / 512);
        fs::write(&conf, broken.iter().map(rule).collect::<String>()).unwrap();
        from = format!("blkdebug:{}:{}", conf.display(), disk.display()).into();
    }
    fs::write(&sc, script).unwrap();
    // AXIOM refuses a computer with less than 900 MB; these tests are about what happens when memory runs short.
    let mut c = axiom_host::scripted(&from, &sc, data).unwrap().args(["-fw_cfg", "name=opt/axiom/anymemory,string=1", "-m", &memory.to_string(), "-serial"]).arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    let done = ended(&mut c, limit());
    let text = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, conf, sc, out] { let _ = fs::remove_file(f); }
    assert!(done, "AXIOM didn't finish: {name}\n--- AXIOM printed ---\n{text}");
    text
}
/// A file with no two pieces alike.
fn pattern(name: &str, mb: u64) -> std::path::PathBuf { let p = temp(name); fs::write(&p, (0..mb << 17).flat_map(|n| (n.wrapping_mul(0x9E37_79B9_7F4A_7C15)).to_le_bytes()).collect::<Vec<u8>>()).unwrap(); p }
fn sum(p: &Path) -> String { String::from_utf8(Command::new("busybox").arg("md5sum").arg(p).output().unwrap().stdout).unwrap()[..32].to_string() }

#[test]
fn a_disk_larger_than_memory_starts() {
    if !as_needed() || !tools() { return; }
    let big = pattern("larger", 300);
    let want = sum(&big);
    let mut extra: Vec<(&str, &Path)> = vec![("/programs/larger", &big)];
    if Path::new("/usr/bin/bash").exists() { extra.push(("/programs/bash", Path::new("/usr/bin/bash"))); }
    let t = hard_times("larger-disk", 256, &[], "busybox md5sum /programs/larger\nbusybox md5sum /programs/larger\n/programs/bash -c 'echo $((6 * 7)) from bash'\n/programs/hello-windows.exe\nbusybox tail -c 8 /programs/larger | busybox md5sum\necho last $?\n", &extra, None);
    let _ = fs::remove_file(&big);
    assert_eq!(t.matches(&want).count(), 2, "{t}");
    has(&t, &["Files are read when they are needed.", "Hello from a Windows program", "last 0\n", "script finished with 0"]);
    if extra.len() > 1 { has(&t, &["42 from bash\n"]); }
}
#[test]
fn memory_comes_back_from_the_disk_cache() {
    if !as_needed() || !tools() { return; }
    let big = pattern("cached", 200);
    let look = "busybox grep MemFree /proc/meminfo\n";
    let fill = "busybox sh -c 'mkdir /tmp/big; cd /tmp/big; i=0; while head -c 4000000 /dev/zero > f$i 2> /dev/null; do i=$((i + 1)); done; echo; echo made $i; cd /; rm -r /tmp/big'\n";
    let t = hard_times("cache", 256, &[], &format!("{fill}{look}busybox md5sum /programs/cached\n{look}{fill}busybox md5sum /programs/cached\n{look}echo end\n"), &[("/programs/cached", &big)], None);
    let want = sum(&big);
    let _ = fs::remove_file(&big);
    assert_eq!(t.matches(&want).count(), 2, "{t}");
    let numbers = |start: &str| -> Vec<i64> { t.lines().filter_map(|l| l.trim().strip_prefix(start)?.split_whitespace().next()?.parse().ok()).collect() };
    let (free, made) = (numbers("MemFree:"), numbers("made "));
    assert!(free.len() == 3 && free.iter().all(|f| (f - free[0]).abs() < 2048), "{free:?} kB free\n{t}");
    // Programs get as much with a full cache as without one.
    assert!(made.len() == 2 && made[0] > 10 && made[1] >= made[0] - 1, "{made:?} files\n{t}");
}
#[test]
fn a_start_up_disk_that_fails_is_explained() {
    if !as_needed() || !tools() { return; }
    let (hello, data, save) = (temp("fails-hello"), pattern("fails-data", 1), temp("fails-save"));
    let program = fs::read(Path::new(axiom_host::SYSTEM).join("programs/hello-linux")).unwrap();
    fs::write(&hello, &program).unwrap();
    axiom_host::new_save(&save, 16 << 20).unwrap();
    // Where its first instruction is in the file.
    let at = |o: usize| u64::from_le_bytes(program[o..o + 8].try_into().unwrap());
    let entry = at(24);
    let first = (0..program[56] as usize).map(|i| 64 + i * 56).find(|&p| program[p] == 1 && (at(p + 16)..at(p + 16) + at(p + 32)).contains(&entry)).map(|p| entry - at(p + 16) + at(p + 8)).unwrap();
    assert!(first >= 65536, "its first instruction is read together with its header");
    let extra: [(&str, &Path); 3] = [("/programs/fails", &hello), ("/programs/data", &data), ("/programs/unread", &data)];
    let t = hard_times("fails", 1024, &[("/programs/fails", first), ("/programs/data", 200_000), ("/programs/unread", 200_000)],
        "/programs/fails\necho program $?\nbusybox cat /programs/data > /dev/null\necho cat $?\nbusybox head -c 65536 /programs/data > /dev/null\necho head $?\nbusybox sh -c 'echo x >> /programs/data'\necho append $?\n\
         echo kept > /home/note\nbusybox chmod 700 /programs/data\nbusybox sync\necho more > /home/second\nbusybox sync\nbusybox sh -c ': > /programs/data'\necho cut $?\n/programs/hello-linux\n\
         busybox grep MemFree /proc/meminfo\nbusybox sh -c 'i=0; while [ $i -lt 1000 ]; do /programs/fails; busybox dd if=/programs/unread bs=1 skip=200000 count=1; i=$((i + 1)); done' > /dev/null 2> /dev/null\nbusybox grep MemFree /proc/meminfo\n", &extra, Some(&save));
    let free: Vec<i64> = t.lines().filter_map(|l| l.strip_prefix("MemFree:")?.split_whitespace().next()?.parse().ok()).collect();
    assert!(free.len() == 2 && free[0] - free[1] < 2048, "{free:?} kB free before and after 1000 failures of each kind");
    has(&t, &["needed a part of its file that couldn't be read from the disk and was closed. AXIOM and your other programs are fine.", "program 135\n", "Input/output error", "cat 1\n", "head 0\n", "append 1\n", "cut 0\n", "Hello from a Linux program!", "script finished with 0"]);
    assert_eq!(t.matches("a file couldn't be saved").count(), 1, "{t}");
    // The file that can't be read must not keep the others from being saved.
    let t = hard_times("fails-after", 1024, &[], "cat /home/note\ncat /home/second\nbusybox wc -c /programs/data\n", &extra, Some(&save));
    has(&t, &["kept\nmore\n0 /programs/data\n"]);
    // Without the list of links there are no commands. AXIOM says so and turns off, because a script was waiting. The firmware reads
    // a little further than the kernel's file, so something has to lie between the two.
    let t = hard_times("fails-whole", 1024, &[("/axiom/links", 0)], "echo not reached\n", &[("/axiom/kernel.pad", &data)], None);
    assert!(t.contains("[axiom] AXIOM could not start: the start-up disk can't be read.") && !t.contains("not reached") && !t.contains("PANIC"), "{t}");
    for f in [hello, data, save] { let _ = fs::remove_file(f); }
}

/// `save` writes a start-up file only when it got another name or mode. It must not take the old name away before it has the contents.
#[test]
fn a_moved_start_up_file_is_never_lost() {
    if !as_needed() || !tools() { return; }
    let (bad, good, game) = (pattern("moved-bad", 1), pattern("moved-good", 2), pattern("moved-game", 60));
    let extra: [(&str, &Path); 5] = [("/programs/bad", &bad), ("/programs/box/bad", &bad), ("/programs/box/good", &good), ("/programs/last", &bad), ("/programs/game", &game)];
    let sums = [&bad, &good, &game].map(|p| sum(p));
    for (name, broken) in [("bad", &[("/programs/bad", 200_000u64), ("/programs/box/bad", 200_000), ("/programs/last", (1 << 20) - 1)][..]), ("full", &[])] {
        let save = temp(&format!("moved-{name}.save"));
        axiom_host::new_save(&save, 256 << 20).unwrap();
        // Without room in memory for the whole file it has to be saved all the same.
        let fill = if broken.is_empty() { "busybox sh -c 'mkdir /tmp/big; cd /tmp/big; i=0; while head -c 4000000 /dev/zero > f$i 2> /dev/null; do i=$((i + 1)); done'\n" } else { "" };
        let t = hard_times(&format!("moved-{name}"), 256, broken, &format!("{fill}echo saved before > /home/last\nbusybox sync\nmv /programs/bad /home/bad\nmv /programs/box /home/box\nmv /programs/last /home/last\nmv /programs/game /home/game\necho note > /home/note\nbusybox sync\nbusybox dd if=/dev/null of=/home/bad conv=notrunc,fsync\necho itself $?\n\
            busybox dd if=/dev/zero of=/home/zero bs=1 count=1 conv=fsync\necho fsync $?\nbusybox sh -c 'i=0; while [ $i -lt 50 ]; do busybox dd if=/dev/zero of=/tmp/zero bs=1 count=1 conv=fsync 2> /dev/null; i=$((i + 1)); done'\n"), &extra, Some(&save));
        has(&t, &[if broken.is_empty() { "itself 0\n" } else { "itself 1\n" }, "fsync 0\n", "script finished with 0"]);
        assert_eq!(t.matches("a file couldn't be saved").count(), broken.len().min(1), "{t}");
        let t = hard_times(&format!("moved-{name}-after"), 1024, &[], "cat /home/note\nbusybox head -c 12 /home/last\necho\nbusybox md5sum /programs/bad /home/bad /programs/box/bad /home/box/bad /programs/box/good /home/box/good /programs/last /home/last /programs/game /home/game 2> /dev/null\n", &extra, Some(&save));
        let _ = fs::remove_file(&save);
        let at = |p: &str| t.lines().find(|l| l.ends_with(&format!("  {p}"))).map(|l| l[..32].to_string());
        let bads = if broken.is_empty() { ["/home/bad", "/home/box/bad", "/home/last"] } else { ["/programs/bad", "/programs/box/bad", "/programs/last"] };
        for p in bads { assert_eq!(at(p).as_ref(), Some(&sums[0]), "{name} {p}\n{t}"); }
        assert_eq!((at("/home/box/good").as_ref(), at("/home/game").as_ref(), at("/programs/game")), (Some(&sums[1]), Some(&sums[2]), None), "{name}\n{t}");
        has(&t, &["note\n"]);
        assert_eq!(t.contains("saved before"), !broken.is_empty(), "{t}");
        // Fifty times nothing to save is nothing to write.
        let saves: u32 = t.split_once(" saves put back").unwrap().0.rsplit(' ').next().unwrap().parse().unwrap();
        assert!(saves < 12, "{saves} saves\n{t}");
    }
    for f in [bad, good, game] { let _ = fs::remove_file(f); }
}
/// A small save disk is written anew when it is full. What only the old copy has must not get lost on the way.
#[test]
fn a_new_copy_of_the_saves_drops_nothing() {
    if !as_needed() || !tools() { return; }
    let (bad, save) = (pattern("anew-bad", 1), save_disk("anew", 4096));
    let extra: [(&str, &Path); 1] = [("/programs/bad", &bad)];
    let script = "echo saved before > /home/last\nbusybox sync\nmv /programs/bad /home/last\nbusybox sync\n\
        busybox sh -c 'i=0; while [ $i -lt 25 ]; do head -c 100000 /dev/zero > /home/often; echo $i >> /home/often; busybox sync; i=$((i + 1)); done'\n";
    let t = hard_times("anew", 256, &[("/programs/bad", 200_000)], script, &extra, Some(&save));
    has(&t, &["a file couldn't be saved", "saving stopped working", "script finished with 0"]);
    let t = hard_times("anew-after", 256, &[], "cat /home/last\nbusybox tail -c 3 /home/often\nbusybox md5sum /programs/bad\n", &extra, Some(&save));
    has(&t, &["saved before\n", &sum(&bad)]);
    // Without a file in the way it is written anew, and goes on.
    let _ = fs::remove_file(&save);
    let save = save_disk("anew", 4096);
    let t = hard_times("anew-good", 256, &[], script, &extra, Some(&save));
    has(&t, &["made compact"]);
    let t = hard_times("anew-good-after", 256, &[], "busybox tail -c 3 /home/often\nbusybox md5sum /home/last\n", &extra, Some(&save));
    has(&t, &["24\n", &sum(&bad)]);
    for f in [bad, save] { let _ = fs::remove_file(f); }
}
/// The loader reads everything itself when the kernel couldn't: from a disk that isn't virtio, from one whose files were moved, and when asked to.
#[test]
fn a_disk_the_kernel_cannot_read_is_read_at_the_start() {
    if !as_needed() { return; }
    let (disk, sc) = (temp("old-way.img"), temp("old-way.sh"));
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&sc, "/programs/hello-linux\n").unwrap();
    // The same disk with another number, which is how a copy of AXIOM's files on another disk looks.
    let moved = temp("old-way-moved.img");
    let mut b = fs::read(&disk).unwrap();
    b[axiom_host::image::START * 512 + 67] ^= 1;
    fs::write(&moved, b).unwrap();
    // One flipped bit in the list.
    let bent = temp("old-way-bent.img");
    let mut b = fs::read(&disk).unwrap();
    let own = b"\x15\x00/programs/hello-linux";
    let at = b.windows(own.len()).position(|w| w == own).unwrap();
    b[at - 16] ^= 1;
    fs::write(&bent, b).unwrap();
    let start = |name: &str, disk: &Path, change: &dyn Fn(String) -> Vec<String>| {
        let out = temp(&format!("old-way-{name}.txt"));
        let made = axiom_host::scripted(disk, &sc, None).unwrap();
        let args: Vec<String> = made.get_args().flat_map(|a| change(a.to_str().unwrap().to_string())).collect();
        let mut c = Command::new(made.get_program()).args(args).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
        let done = ended(&mut c, limit());
        let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
        let _ = fs::remove_file(out);
        assert!(done, "{name}\n{t}");
        has(&t, &["Hello from a Linux program!", "script finished with 0"]);
        t
    };
    let same = |a: String| vec![a];
    let sata = |a: String| if a.starts_with("if=virtio") { vec![a.replace("if=virtio", "if=none,id=d0"), "-device".into(), "ide-hd,drive=d0".into()] } else { vec![a] };
    let old = |a: String| if a.starts_with("if=virtio") { vec![a.replace("if=virtio", "if=none,id=d0"), "-device".into(), "virtio-blk-pci,drive=d0,disable-modern=on".into()] } else { vec![a] };
    let asked = |a: String| if a == "-display" { vec!["-fw_cfg".into(), "name=opt/axiom/readall,string=1".into(), a] } else { vec![a] };
    // A second set of devices that the kernel doesn't look for. Below it, a disk that wants its addresses to go through the computer's translation.
    let far = |a: String| if a.starts_with("if=virtio") { [&a.replace("if=virtio", "if=none,id=d0")[..], "-device", "pxb-pcie,id=far,bus_nr=128,bus=pcie.0", "-device", "pcie-root-port,id=behind,bus=far,chassis=1", "-device", "virtio-blk-pci,drive=d0,bus=behind"].map(String::from).to_vec() } else { vec![a] };
    let guarded = |a: String| if a.starts_with("if=virtio") { vec![a.replace("if=virtio", "if=none,id=d0"), "-device".into(), "virtio-blk-pci,drive=d0,iommu_platform=on,disable-legacy=on".into()] } else { vec![a] };
    let all: [(&str, &Path, &dyn Fn(String) -> Vec<String>); 6] = [("far", &disk, &far), ("sata", &disk, &sata), ("old", &disk, &old), ("asked", &disk, &asked), ("moved", &moved, &same), ("bent", &bent, &same)];
    for (n, d, c) in all { let t = start(n, d, c); has(&t, &["Reading every file now."]); }
    for (n, c) in [("new", &same as &dyn Fn(String) -> Vec<String>), ("guarded", &guarded)] { has(&start(n, &disk, c), &["Files are read when they are needed."]); }
    for f in [disk, sc, moved, bent] { let _ = fs::remove_file(f); }
}

/// Git keeps its history with links, times, locks and swapped names. The same is asked of it here and in AXIOM.
/// What a file is can depend on its length, and on bytes far into it.
#[test]
fn large_and_odd_programs_are_recognised() {
    if !ready() { return; }
    let Ok(mut far) = fs::read("/usr/bin/true") else { return skip("/usr/bin/true is missing") };
    // The name of its loader comes last, 20 MB in.
    let n = (0..far[56] as usize).map(|i| 64 + i * 56).find(|&p| far[p] == 3).expect("true needs no loader here");
    let (from, len) = (u64::from_le_bytes(far[n + 8..n + 16].try_into().unwrap()) as usize, far[n + 32] as usize);
    let name = far[from..from + len].to_vec();
    far.resize(20 << 20, 0);
    far[n + 8..n + 16].copy_from_slice(&(20u64 << 20).to_le_bytes());
    far.extend(name);
    let cut = far[..far.len() - 1 - len].to_vec();
    let mut arm = vec![0u8; 80_000];
    arm[..2].copy_from_slice(b"MZ");
    arm[0x3C..0x40].copy_from_slice(&70_000u32.to_le_bytes());
    arm[70_000..70_006].copy_from_slice(b"PE\0\0\x64\xAA");
    let zip = |at: usize| { let mut b = vec![b'x'; 1_200_000]; b[..4].copy_from_slice(b"PK\x03\x04"); b[at..at + 19].copy_from_slice(b"AndroidManifest.xml"); b };
    let com = |len: usize| { let mut b = vec![0u8; len]; b[..5].copy_from_slice(&[0xB8, 7, 0x4C, 0xCD, 0x21]); b };
    let all = [("far", far), ("cut", cut), ("arm.exe", arm), ("app.zip", zip(900_000)), ("last.zip", zip((1 << 20) - 19)), ("late.zip", zip((1 << 20) - 18)), ("full.com", com(0xFE00)), ("over.com", com(0xFE01))].map(|(n, b)| { let f = temp(n); fs::write(&f, b).unwrap(); (format!("/programs/{n}"), f) });
    let script: String = all.iter().map(|(at, _)| format!("{at}\necho {at} gave $?\n")).collect();
    let t = inside("odd", &script, &all.iter().map(|(at, f)| (&at[..], f.as_path())).collect::<Vec<_>>());
    for (_, f) in &all { let _ = fs::remove_file(f); }
    let said = |n: &str| t.split(&format!("/programs/{n} gave ")).next().unwrap().rsplit(" gave ").next().unwrap().to_string();
    has(&t, &["/programs/far gave 0\n", "/programs/cut gave 126\n", "/programs/arm.exe gave 126\n", "/programs/full.com gave 7\n", "/programs/over.com gave 126\n"]);
    for (n, what) in [("cut", "The file is incomplete or damaged."), ("arm.exe", "It was made for ARM computers."), ("app.zip", "Android apps are planned"), ("last.zip", "Android apps are planned"), ("late.zip", "This is a bundle of files"), ("over.com", "This file isn't a program.")] { assert!(said(n).contains(what), "{n}: {t}"); }
}
#[test]
fn git_keeps_a_history() {
    if !ready() { return; }
    let git = Path::new("/usr/bin/git");
    if !git.exists() { return skip("There's no git on this computer"); }
    let script = |git: &str, home: &str| format!("mkdir {home}\ncd {home}\nexport HOME={home}\nexport GIT_CONFIG_NOSYSTEM=1\nexport GIT_PAGER=cat\nexport GIT_CONFIG_COUNT=1\nexport GIT_CONFIG_KEY_0=color.ui\nexport GIT_CONFIG_VALUE_0=never\nexport GIT_AUTHOR_NAME=A\nexport GIT_AUTHOR_EMAIL=a@example.com\nexport GIT_COMMITTER_NAME=A\nexport GIT_COMMITTER_EMAIL=a@example.com
{git} init -q -b main r\ncd r\necho one > a\n{git} add a\n{git} commit -q -m first\necho commit gave $?\necho two > a\necho new > b\n{git} status --short\n{git} add a b\n{git} commit -q -m second\necho commit gave $?
{git} log --format=%s\n{git} checkout -q HEAD~1\necho checkout gave $?\ncat a\n{git} status --short\n{git} gc -q\necho gc gave $?\n{git} fsck --no-progress\necho fsck gave $?\n{git} log --format=%s main\necho the end\n");
    let home = temp("git");
    let here = Command::new("sh").arg("-c").arg(script("git", &home.display().to_string())).output().unwrap();
    let _ = fs::remove_dir_all(&home);
    let here = String::from_utf8(here.stdout).unwrap();
    assert!(here.contains("fsck gave 0\nsecond\nfirst\nthe end"), "{here}");
    has(&inside("git", &script("/programs/git", "/home/g"), &[("/programs/git", git)]), &[&here]);
}

/// Not a test of its own: the next test runs this inside AXIOM. It has a start of its own because the kernel's small pieces of memory
/// never become whole pages again, so nothing that needs much memory can come after it.
#[test]
#[ignore = "runs inside AXIOM, started by listings_come_out_short_without_memory"]
fn many_listings() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n $(, $a as u64)*) } } }
    // Listings kept open until the kernel has no room for more. Bytes that are no text take four times their size there.
    // The last of the memory goes in small steps, each followed by a large listing, so that one of them comes out short.
    for (dir, n) in [("/tmp/large", 20_000), ("/tmp/small", 1600)] {
        fs::create_dir(dir).unwrap();
        std::env::set_current_dir(dir).unwrap();
        for i in 0..n { let mut b = vec![0xFF; 250]; b.extend(format!("{i:05}").bytes()); fs::write(<std::ffi::OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(&b), "").unwrap(); }
    }
    let mut b = vec![0u8; 65536];
    let mut list = |dir: &std::ffi::CStr| { let d = call!(2, dir.as_ptr(), 0o200000, 0); (d, call!(217, d, b.as_mut_ptr(), 65536) > 0) };
    let free = || fs::read_to_string("/proc/meminfo").unwrap().split_whitespace().nth(4).unwrap().parse::<u64>().unwrap() >> 10;
    while free() > 120 { assert!(list(c"/tmp/large").1); }
    let mut refused = 0;
    while list(c"/tmp/small").1 { let (d, all) = list(c"/tmp/large"); refused += !all as u32; call!(3, d); }
    assert!(refused > 5, "{refused}");
    for d in 3..1024 { call!(3, d); }
    std::env::set_current_dir("/").unwrap();
    for dir in ["/tmp/large", "/tmp/small"] { fs::remove_dir_all(dir).unwrap(); }
    println!("listed until the memory was full");
}
#[test]
fn listings_come_out_short_without_memory() {
    if !ready() { return; }
    let me = std::env::current_exe().unwrap();
    let t = inside("listings", "/programs/tests many_listings --exact --ignored --nocapture\necho the shell goes on\n", &[("/programs/tests", &me)]);
    has(&t, &["listed until the memory was full", "test result: ok", "the shell goes on"]);
}

/// Whether the processor can keep from programs where the system's tables are, and how a child ends that asks: for each of the four
/// instructions, the signal, or 0.
fn where_tables_are() -> (bool, [i32; 4]) {
    use std::arch::{asm, x86_64::{__cpuid, __cpuid_count}};
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    let ends = [0, 1, 2, 3].map(|which| unsafe {
        let p = syscall(57);
        if p == 0 {
            let mut to = [0u64; 2];
            match which {
                0 => asm!("sgdt [{}]", in(reg) &mut to), 1 => asm!("sidt [{}]", in(reg) &mut to),
                2 => asm!("sldt {:x}", out(reg) to[0]), _ => asm!("str {:x}", out(reg) to[0]),
            }
            std::hint::black_box(to);
            syscall(231, 0u64);
        }
        let mut status = -1i32;
        syscall(61, p, &raw mut status, 0u64, 0u64);
        status & 127
    });
    (__cpuid(0).eax >= 7 && __cpuid_count(7, 0).ecx & 4 != 0, ends)
}
#[test]
#[ignore = "runs inside AXIOM, started by any_processor_will_do"]
fn tables() { if Path::new("/axiom/winrun").exists() { println!("tables: {:?}", where_tables_are()); } }

/// Not a test of its own: the next test runs this inside AXIOM. Every step hands AXIOM an address
/// or a size that reaches into, or wraps around to, the kernel's half of memory, or a file number
/// too large to be one.
#[test]
#[ignore = "runs inside AXIOM, started by a_hostile_program_cannot_reach_the_kernel"]
#[allow(unused_unsafe)] // one call inside another
fn attack() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n $(, $a as u64)*) } } }
    const KERNEL: u64 = 0xFFFF_FFFF_8000_0000;
    const NOWHERE: u64 = 1 << 60; // not an address at all; the processor itself objects
    // All of this program into memory now. Some steps below leave none, and a page of its own code that isn't there yet would
    // end it without a word. Which page that is moves with every change to the program.
    for line in fs::read_to_string("/proc/self/maps").unwrap().lines() {
        let (range, rest) = line.split_once(' ').unwrap();
        let (from, to) = range.split_once('-').unwrap();
        let [from, to] = [from, to].map(|a| u64::from_str_radix(a, 16).unwrap());
        if rest.starts_with('r') && !line.ends_with("[stack]") { for at in (from..to).step_by(4096) { unsafe { std::ptr::read_volatile(at as *const u8) }; } }
    }
    // Sound: numbers for the blocks that make no sense, places that aren't the program's, more bytes than there are, and memory that goes while it waits.
    let dsp = call!(2, c"/dev/dsp".as_ptr(), 1);
    assert!(dsp >= 0);
    let mut n = [0u32; 4];
    for shape in [0u32, 1, u32::MAX, 0x7FFF_FFFF, 0xFFFF_0010, 0x0001_0000, 0x7FFF_0000, 0x8000_0010] {
        n[0] = shape;
        assert_eq!(call!(16, dsp, 0xC004500Au64, n.as_mut_ptr()), 0);
        for r in [0x8010500Cu64, 0x800C5012, 0xC0045004] { assert_eq!(call!(16, dsp, r, n.as_mut_ptr()), 0); }
        assert_eq!(call!(1, dsp, attack as *const () as usize & !4095, 4096), 4096);
    }
    for at in [KERNEL, NOWHERE, (1 << 47) - 8] { for r in [0xC004500Au64, 0x8010500C, 0x800C5012, 0x40045010] { assert_eq!(call!(16, dsp, r, at), -1); } assert_eq!(call!(1, dsp, at, 1u64 << 40), -1); }
    let gone = call!(9, 0, 4 << 20, 3, 0x22, -1i64, 0);
    std::thread::scope(|s| { s.spawn(|| { std::thread::sleep(Duration::from_millis(100)); assert_eq!(call!(11, gone, 4 << 20), 0); }); call!(1, dsp, gone, 4 << 20); });
    assert_eq!(call!(3, dsp), 0);
    // New processes that want their number written all over the kernel's own instructions.
    for at in (KERNEL..KERNEL + (1 << 20)).step_by(128) {
        let mut pid: i64 = 56;
        unsafe { std::arch::asm!("syscall", "test eax, eax", "jnz 2f", "mov eax, 60", "xor edi, edi", "syscall", "2:",
            inout("rax") pid, inout("rdi") 0x0100_4111u64 => _, in("rsi") 0u64, in("rdx") 0u64, in("r10") at, in("r8") 0u64, out("rcx") _, out("r11") _) };
        assert!(pid > 0);
        call!(61, pid, 0, 0, 0);
    }
    // A new process whose own data would be nowhere.
    let p = call!(56, 0x80011, 0, 0, 0, NOWHERE);
    if p == 0 { call!(60, 0); }
    assert!(p < 0);
    // Where the kernel's own tables are is nobody's business.
    let (hidden, ends) = where_tables_are();
    assert!(!hidden || ends == [11; 4], "{ends:?}");
    // A process that wants its signals delivered nowhere, and sends itself one.
    let p = call!(57);
    if p == 0 {
        let action = [NOWHERE, 0x0400_0000, 0, 0];
        call!(13, 10, action.as_ptr(), 0, 8);
        let me = call!(39);
        call!(62, me, 10);
        call!(60, 0);
    }
    let mut status = 0i32;
    call!(61, p, &raw mut status, 0, 0);
    assert_eq!(status & 127, 11);
    // The computer's own doors, among them the line on which AXIOM says what is on the screen. On Linux there is a way to ask for them.
    assert!(call!(172, 3) < 0 && call!(173, 0x2F8, 8, 1) < 0);
    for (door, out) in [(0x2F8u16, true), (0x2F8, false), (0x64, true)] {
        let p = call!(57);
        if p == 0 {
            let mut b = b's';
            unsafe { if out { std::arch::asm!("out dx, al", in("dx") door, in("al") b) } else { std::arch::asm!("in al, dx", in("dx") door, inout("al") b) } }
            call!(231, b);
        }
        call!(61, p, &raw mut status, 0, 0);
        assert_eq!(status & 127, 11, "door {door:#x}");
    }
    // Places for what is known about a child. The child is used up all the same.
    let errno = || -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64);
    let gone = || { let p = call!(57); if p == 0 { call!(231, 3); } p };
    for at in [KERNEL, NOWHERE, u64::MAX - 8] {
        for told in [0, 4] {
            let p = gone();
            let r = if told == 0 { call!(247, 1, p, at, 4, 0) } else { call!(247, 1, p, 0, 4, at) };
            assert_eq!((r, errno()), (-1, -14));
            assert_eq!((call!(61, p, 0, 0, 0), errno()), (-1, -10));
        }
        let p = gone();
        assert_eq!((call!(61, p, 0, 0, at), errno()), (-1, -14));
        assert!(call!(98, 0, at) < 0 && call!(98, -1i64, at) < 0 && call!(100, at) < 0);
    }
    assert_eq!((call!(247, 0, 0, 0, 0, 0), errno()), (-1, -22));
    // A stopped program ends when it is told to, also through its thread.
    for n in [62, 200] {
        let p = call!(57);
        if p == 0 { let me = call!(39); call!(62, me, 19); call!(231, 0); }
        assert_eq!((call!(61, p, &raw mut status, 2, 0), status), (p, 0x137F));
        assert_eq!((call!(n, p, 9), call!(61, p, &raw mut status, 0, 0), status), (0, p, 9));
    }
    // Eight programs that stop each other, themselves and their group and let it all go on, as fast as they can, in the middle of calls that wait.
    let storm: Vec<i64> = (0..8u64).map(|i| {
        let p = call!(57);
        if p == 0 {
            let (me, mut x) = (call!(39), i * 7919 + 1);
            loop {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let (sig, short) = ([18, 19, 18, 20, 18, 21][(x >> 40) as usize % 6], [0u64, 50_000]);
                match x >> 60 { 0 => call!(62, 0, 18), 1..=9 => call!(62, me + (x >> 50) as i64 % 8 - i as i64, sig), 10 => call!(35, short.as_ptr(), 0), 11 => call!(7, 0, 0, 1), 12 => call!(24), _ => call!(200, me, sig) };
            }
        }
        p
    }).collect();
    for _ in 0..500 { for p in &storm { call!(62, *p, 18); } call!(35, [0u64, 1_000_000].as_ptr(), 0); while call!(61, -1i64, 0, 11, 0) > 0 {} }
    for p in storm { call!(62, p, 9); assert_eq!((call!(61, p, &raw mut status, 0, 0), status), (p, 9)); }
    // Sessions and terminals: a file that is no terminal, one's own while there already is one, and groups that can't be.
    let terminal = || call!(2, c"/dev/tty".as_ptr(), 2);
    let own = terminal();
    assert!(own >= 0 && call!(16, own, 0x540E, 0) < 0 && call!(16, 1000, 0x540E, 0) < 0);
    let p = call!(57);
    if p == 0 {
        let pipe = { let mut p = [0i32; 2]; call!(293, p.as_mut_ptr(), 0); p[0] };
        let mut wrong = call!(112) != call!(39) || terminal() >= 0 || call!(16, pipe, 0x540E, 0) >= 0 || call!(16, KERNEL, 0x540E, 0) >= 0 || terminal() >= 0;
        // The one it still has open belongs to the session that it left. One that is nobody's it can take, and open by name.
        wrong |= call!(16, own, 0x540E, 0) >= 0 || call!(16, own, 0x540E, 1) >= 0 || terminal() >= 0;
        let (m, zero) = (call!(2, c"/dev/ptmx".as_ptr(), 0o402), 0u32);
        wrong |= call!(16, m, 0x40045431, &raw const zero) != 0;
        let s = call!(16, m, 0x5441, 0o402);
        wrong |= terminal() >= 0 || call!(16, s, 0x540E, 0) != 0 || terminal() < 0 || call!(16, s, 0x540E, 0) != 0;
        call!(231, wrong);
    }
    call!(61, p, &raw mut status, 0, 0);
    assert_eq!(status, 0);
    // Nobody is moved into a group of another session, and only one's own children are moved at all.
    let p = call!(57);
    if p == 0 { call!(112); loop { call!(34); } }
    call!(35, [0u64, 20_000_000].as_ptr(), 0);
    let failed = |r: i64| if r < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { r };
    assert_eq!([failed(call!(109, p, 0)), failed(call!(109, 0, p)), failed(call!(109, 1, 0)), failed(call!(109, 0, -1i64)), failed(call!(109, 0, i32::MAX))], [-1, -1, -3, -22, -1]);
    call!(62, p, 9);
    call!(61, p, 0, 0, 0);
    // Four groups at one terminal that read, print, change it, put themselves in front, stop each other and swap groups, while their leader
    // types Control+Z and lets them go on. Then the terminal goes away in the middle of it.
    let p = call!(57);
    if p == 0 {
        call!(112);
        let (m, zero) = (call!(2, c"/dev/ptmx".as_ptr(), 0o4002), 0u32);
        call!(16, m, 0x40045431, &raw const zero);
        let s = call!(16, m, 0x5441, 2);
        let mut modes = [0u32; 15];
        call!(16, s, 0x5401, modes.as_mut_ptr());
        // Printing from behind stops too.
        modes[3] |= 0x100;
        call!(16, s, 0x5402, modes.as_ptr());
        // The leader itself may change who is in front from behind.
        call!(13, 22, [1u64, 0, 0, 0].as_ptr(), 0, 8);
        let kids: Vec<i64> = (0..8u64).map(|i| {
            let k = call!(57);
            if k == 0 {
                call!(13, 22, [0u64; 4].as_ptr(), 0, 8);
                let (me, mut x, mut b) = (call!(39), i * 104_729 + 1, [0u8; 64]);
                call!(109, 0, 0);
                call!(3, m);
                loop {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let near = me - i as i64 + (x >> 50) as i64 % 8;
                    match (x >> 40) % 9 { 0 | 1 => call!(0, s, b.as_mut_ptr(), 64), 2 => call!(1, s, c"some\n".as_ptr(), 5), 3 => call!(16, s, 0x5402, modes.as_ptr()), 4 => call!(16, s, 0x5410, &raw const near as *const i32), 5 => call!(109, 0, near), 6 => call!(62, near, 18), 7 => call!(20, s, [[b.as_ptr() as u64, 9]; 3].as_ptr(), 3), _ => call!(24) };
                }
            }
            k
        }).collect();
        // It outlives its terminal, to end the others.
        call!(13, 1, [1u64, 0, 0, 0].as_ptr(), 0, 8);
        for n in 0..400 {
            let k = kids[n % 8] as i32;
            call!(16, s, 0x5410, &raw const k);
            call!(1, m, c"typed\n\x1amore\n".as_ptr(), 12);
            call!(0, m, [0u8; 4096].as_mut_ptr(), 4096);
            for k in &kids { call!(62, *k, 18); }
            call!(35, [0u64, 1_000_000].as_ptr(), 0);
            while call!(61, -1i64, 0, 11, 0) > 0 {}
        }
        call!(3, m);
        call!(35, [0u64, 20_000_000].as_ptr(), 0);
        for k in &kids { call!(62, *k, 9); }
        while call!(61, -1i64, 0, 0, 0) > 0 {}
        call!(231, 0);
    }
    call!(61, p, &raw mut status, 0, 0);
    assert_eq!(status, 0);
    // One program as the terminal of another. Addresses that lead nowhere, at both ends.
    let pair = || {
        let (m, mut n, zero) = (call!(2, c"/dev/ptmx".as_ptr(), 0o402), 0u32, 0u32);
        assert_eq!((call!(16, m, 0x80045430u32, &raw mut n), failed(call!(16, m, 0x5441, 0o402)), call!(16, m, 0x40045431, &raw const zero)), (0, -5, 0));
        let s = call!(16, m, 0x5441, 0o402);
        assert!(m > 0 && s > 0);
        (m, s, n)
    };
    // Letter by letter and without an echo.
    let plain = |s: i64| { let mut m = [0u32; 15]; assert_eq!(call!(16, s, 0x5401, m.as_mut_ptr()), 0); m[3] &= !10; assert_eq!(call!(16, s, 0x5402, m.as_ptr()), 0); };
    let later = |fd: i64, on: bool| assert_eq!(call!(72, fd, 4, if on { 0o4002 } else { 2 }), 0);
    let mut much = vec![b'x'; 20 << 20];
    let (m, s, n) = pair();
    call!(1, m, c"some\n".as_ptr(), 5);
    for at in [KERNEL, NOWHERE, 8] {
        for req in [0x80045430u32, 0x40045431, 0x541B, 0x5401, 0x5402, 0x5404, 0x5413, 0x5414, 0x540F] { assert_eq!(failed(call!(16, m, req, at)), -14, "{req:#x} {at:#x}"); }
        for req in [0x541B, 0x5401, 0x5402, 0x5404, 0x5413, 0x5414] { assert_eq!(failed(call!(16, s, req, at)), -14, "{req:#x} {at:#x}"); }
        for fd in [m, s] { assert_eq!((failed(call!(0, fd, at, 100)), failed(call!(1, fd, at, 100))), (-14, -14), "{at:#x}"); }
    }
    let null = call!(2, c"/dev/null".as_ptr(), 2);
    for req in [0x5414u32, 0x5413, 0x5441, 0x80045430, 0x40045431, 0x540E, 0x5422] { assert_eq!(failed(call!(16, null, req, [0u16; 4].as_mut_ptr())), -25, "{req:#x}"); }
    call!(3, null);
    // More than there is room for, in every way: printed, typed in one line, in many, and letter by letter, each with the echo of it.
    let free = || fs::read_to_string("/proc/meminfo").unwrap().lines().find(|l| l.starts_with("MemFree")).unwrap().split_whitespace().nth(1).unwrap().parse::<i64>().unwrap();
    let before = free();
    (later(m, true), later(s, true));
    assert!((1000..70_000).contains(&call!(1, s, much.as_ptr(), much.len())));
    assert_eq!(call!(1, m, much.as_ptr(), much.len()), much.len() as i64);
    much.iter_mut().step_by(50).for_each(|b| *b = b'\n');
    assert!((1000..80_000).contains(&call!(1, m, much.as_ptr(), much.len())));
    plain(s);
    assert!(call!(1, m, much.as_ptr(), much.len()) < 80_000);
    for _ in 0..1000 { call!(1, m, c"\x03\x03\x03".as_ptr(), 3); }
    assert!(before - free() < 2000, "{before} {}", free());
    assert_eq!((call!(3, m), call!(3, s)), (0, 0));
    // Memory that goes while either end waits for room in the other's, or for something to read.
    for typed in [false, true] {
        let ((m, s, _), at) = (pair(), call!(9, 0, 400_000, 3, 0x22, -1i64, 0));
        plain(s);
        let (to, from) = if typed { (m, s) } else { (s, m) };
        let writes = std::thread::spawn(move || call!(1, to, at, 400_000));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(call!(11, at, 400_000), 0);
        later(from, true);
        let mut b = [0u8; 4096];
        while !writes.is_finished() { if call!(0, from, b.as_mut_ptr(), 4096) < 0 { std::thread::sleep(Duration::from_millis(1)); } }
        assert!((1000..400_000).contains(&writes.join().unwrap()));
        while call!(0, from, b.as_mut_ptr(), 4096) > 0 {}
        later(from, false);
        let at = call!(9, 0, 4096, 3, 0x22, -1i64, 0);
        let reads = std::thread::spawn(move || call!(0, from, at, 4096));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((call!(11, at, 4096), call!(1, to, c"x".as_ptr(), 1), reads.join().unwrap()), (0, 1, -1));
        assert_eq!((call!(3, m), call!(3, s)), (0, 0));
    }
    // Names there are the kernel's own.
    let (m, s, n2) = pair();
    let name = format!("/dev/pts/{n2}\0");
    let name = name.as_ptr();
    let made = [call!(87, name), call!(82, name, c"/tmp/pts".as_ptr()), call!(86, name, c"/tmp/pts".as_ptr()), call!(82, c"/tmp/attack-made".as_ptr(), name), call!(83, c"/dev/pts/77".as_ptr(), 0o777), call!(88, name, c"/dev/pts/77".as_ptr()),
        call!(133, c"/dev/pts/77".as_ptr(), 0o010666, 0), call!(2, c"/dev/pts/77".as_ptr(), 0o102, 0o666), call!(84, c"/dev/pts".as_ptr()), call!(82, c"/dev/pts".as_ptr(), c"/tmp/pts".as_ptr()), call!(316, -100i64, c"/dev/pts".as_ptr(), -100i64, c"/tmp".as_ptr(), 2)];
    assert_eq!((n2, made, fs::read_dir("/dev/pts").unwrap().count()), (n, [-1; 11], 1));
    // The number isn't given to anybody else while something is left of it, and the name is gone all the same.
    assert_eq!((call!(3, m), fs::read_dir("/dev/pts").unwrap().count()), (0, 0));
    let (m, s2, n3) = pair();
    assert!(n3 != n2);
    for fd in [m, s, s2] { assert_eq!(call!(3, fd), 0); }
    // A program that has ended and that nobody has asked about yet holds no number either.
    let (m, s, n4) = pair();
    let p = call!(57);
    if p == 0 { call!(112); let r = call!(16, s, 0x540E, 0); call!(60, r); }
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!((call!(3, m), call!(3, s)), (0, 0));
    let (m, s, n5) = pair();
    assert_eq!((n4, call!(3, m), call!(3, s)), (n5, 0, 0));
    let mut status = 0i32;
    assert_eq!((call!(61, p, &raw mut status, 0, 0), status), (p, 0));
    // As many as there may be, and all of them again. The last copy of some lies in a socket that nobody reads.
    for round in 0..3 {
        let mut all = vec![];
        loop { let m = failed(call!(2, c"/dev/ptmx".as_ptr(), 0o402)); if m < 0 { assert_eq!(m, -28); break; } all.push(m); }
        assert_eq!((all.len(), fs::read_dir("/dev/pts").unwrap().count()), (256, 256), "{round}");
        for m in all {
            if m % 4 == 0 {
                let (mut two, byte) = ([0i32; 2], [c"x".as_ptr() as u64, 1]);
                assert_eq!(call!(53, 1, 1, 0, two.as_mut_ptr()), 0);
                let rights = [20u64, 1 | 1 << 32, m as u64];
                assert_eq!(call!(46, two[0], [0u64, 0, byte.as_ptr() as u64, 1, rights.as_ptr() as u64, 24, 0].as_ptr(), 0), 1);
                assert_eq!((call!(3, m), call!(3, two[0]), call!(3, two[1])), (0, 0, 0));
            } else { assert_eq!(call!(3, m), 0); }
        }
        assert_eq!(fs::read_dir("/dev/pts").unwrap().count(), 0, "{round}");
    }
    // All the memory a program can get.
    let everything = || {
        let mut taken = vec![];
        for size in [64 << 20, 1 << 20, 4096i64] { loop {
            let at = call!(9, 0, size, 3, 0x22, -1i64, 0);
            if at < 0 { break; }
            // Reading into it brings the memory in, or says that there is none. Writing to it would end this program.
            let zero = call!(2, c"/dev/zero".as_ptr(), 0);
            let got = call!(0, zero, at, size);
            call!(3, zero);
            if got != size { call!(11, at, size); break; }
            taken.push((at, size));
        } }
        taken
    };
    // All of them full while no program can get any memory: the kernel may not ask for more then.
    let mut all = vec![];
    for _ in 0..200 { let (m, s, _) = pair(); plain(s); (later(m, true), later(s, true)); all.push((m, s)); }
    let taken = everything();
    // Nor for a new one: it is refused before the kernel asks for its room.
    let mut late = vec![];
    let refused = loop { let m = failed(call!(2, c"/dev/ptmx".as_ptr(), 2 | 0o4400)); if m < 0 || late.len() > 56 { break m; } late.push(m); };
    for (m, s) in &all { for fd in [*m, *s] { while call!(1, fd, much.as_ptr(), 65536) > 0 {} } }
    for m in &late { while call!(1, *m, much.as_ptr(), 65536) > 0 {} }
    for m in late { assert_eq!(call!(3, m), 0); }
    for (at, size) in taken { call!(11, at, size); }
    assert_eq!(refused, -12, "a terminal without memory for it");
    let (m, s, _) = pair();
    assert_eq!((call!(3, m), call!(3, s)), (0, 0));
    for (m, s) in all { assert_eq!((call!(3, m), call!(3, s)), (0, 0)); }
    // Pipes the same way: as many as one program can have, filled when there is nothing left. They stay small then, and lose nothing.
    let pipe = || { let mut p = [0i32; 2]; let r = failed(call!(293, p.as_mut_ptr(), 0o4000)); if r < 0 { Err(r) } else { Ok((p[0] as i64, p[1] as i64)) } };
    let can = |fd: i64| { let mut p = [fd as u64 & 0xffff_ffff | 4 << 32]; call!(7, p.as_mut_ptr(), 1, 0); p[0] >> 48 & 4 != 0 };
    let mut all = vec![];
    while let Ok(p) = pipe() { all.push(p); }
    assert!(all.len() > 450, "{} pipes", all.len());
    for fd in [all[0].0, all[0].1] { call!(3, fd); }
    all.remove(0);
    let taken = everything();
    let refused = pipe();
    let held: Vec<i64> = all.iter().map(|(_, w)| { let mut n = 0; loop { let k = call!(1, *w, much.as_ptr(), 65536); if k <= 0 { break n; } n += k; } }).collect();
    let full = all.iter().all(|(_, w)| !can(*w));
    // One of them carries more than it holds: what comes out is what went in, and it says when it can be written to.
    let (r, w) = all[0];
    let mut out = vec![0u8; 65536];
    while call!(0, r, out.as_mut_ptr(), 65536) > 0 {}
    let (mut put, mut got, mut same) = (0usize, 0usize, true);
    while got < 300_000 {
        let bytes: [u8; 3000] = std::array::from_fn(|i| ((put + i) % 251) as u8);
        let (free, n) = (can(w), call!(1, w, bytes.as_ptr(), 3000));
        same &= n == 3000 || !free || n < 0 && got < put;
        if n > 0 { put += n as usize; continue; }
        let n = call!(0, r, out.as_mut_ptr(), 65536);
        same &= n > 0 && (0..n as usize).all(|i| out[i] == ((got + i) % 251) as u8) && can(w);
        if n <= 0 { break; }
        got += n as usize;
    }
    for (at, size) in taken { call!(11, at, size); }
    assert_eq!((refused, full, same, put >= got && got >= 300_000), (Err(-12), true, true, true), "a pipe without memory, {put} in, {got} out");
    assert!(held.iter().all(|n| (4096..=65536).contains(n)), "{held:?}");
    // With memory again they hold as much as ever.
    while call!(0, r, out.as_mut_ptr(), 65536) > 0 {}
    let mut n = 0;
    loop { let k = call!(1, w, much.as_ptr(), 65536); if k <= 0 { break; } n += k; }
    assert_eq!(n, 65536);
    for (r, w) in all { assert_eq!((call!(3, r), call!(3, w)), (0, 0)); }
    drop(much);
    for g in [i32::MIN, i32::MIN + 1, -i32::MAX, -0x4000_0000] { for sig in [0, 9] { assert_eq!(call!(62, g, sig), -1); } }
    // Memory that grows by a size that wraps around, and a heap that ends inside the kernel.
    let page = || call!(9, 0, 8192, 3, 0x22, -1i64, 0);
    let m = page();
    assert!(call!(25, m, 4096, KERNEL, 1) < 0 && call!(25, m, KERNEL, 4096, 1) < 0);
    assert!((call!(12, KERNEL) as u64) < KERNEL);
    // Random numbers for the kernel's memory, for none, over the end of what there is, and of sizes that wrap around.
    let (m, from) = (page(), call!(2, c"/dev/urandom".as_ptr(), 0));
    assert_eq!(call!(11, m + 4096, 4096), 0);
    for (at, len) in [(KERNEL as i64, 32), (NOWHERE as i64, 32), (m + 4090, 32), (m, -1i64), (m, i64::MAX), (-16, 32), (0, 1)] {
        for flags in [0, 1, 4] { assert_eq!(call!(318, at, len, flags), -1, "{at:#x} {len:#x}"); }
        assert_eq!(call!(0, from, at, len), -1, "{at:#x} {len:#x}");
    }
    for flags in [6u64, 8, 0xFFFF_FFFF] { assert_eq!(call!(318, m, 32, flags), -1); }
    // A file written at a position that wraps around.
    let f = fs::File::create("/tmp/attack").unwrap();
    assert!(call!(18, std::os::fd::AsRawFd::as_raw_fd(&f), c"12345678".as_ptr(), 8, -1i64) < 0);
    // Files from the start-up disk: a place that wraps around, one past the end, and what lies behind the end in the last page.
    let links = fs::File::open("/axiom/links").unwrap();
    let (n, len, mut b) = (std::os::fd::AsRawFd::as_raw_fd(&links), links.metadata().unwrap().len(), [1u8; 64]);
    for at in [-1i64, i64::MAX, 1 << 62, len as i64, (1 << 52) - 1] { assert!(call!(17, n, b.as_mut_ptr(), 64, at) <= 0 && b == [1; 64]); }
    assert_eq!(call!(17, n, b.as_mut_ptr(), 64, len - 3), 3);
    assert!(len % 4096 != 0 && call!(17, n, KERNEL, 64, 0) < 0);
    for how in [1, 2] {
        let m = call!(9, 0, len + 65536, 1, how, n, 0) as *const u8;
        assert!(m as i64 > 0);
        for i in len..len.next_multiple_of(4096) { assert_eq!(unsafe { m.add(i as usize).read_volatile() }, 0); }
        call!(11, m, len + 65536);
    }
    // A file number with bits above the 32 that count. It means the same file as without them.
    let fd = std::os::fd::AsRawFd::as_raw_fd(&f) as u64;
    let far = fd | 1u64 << 32;
    for on in [0i64, 1] { assert_eq!(call!(72, far, 2, on), 0); assert_eq!((call!(72, fd, 1), call!(72, far, 1)), (on, on)); }
    assert!(call!(72, 1u64 << 32 | 1000, 1) < 0); // not open
    // Swapping names: strange flags, what isn't there, and the files that show programs, which are made anew all the time.
    fs::write("/tmp/s1", "1").unwrap();
    for flags in [3, 4, 5, 8, u32::MAX] { assert_eq!(call!(316, -100i64, c"/tmp/s1".as_ptr(), -100i64, c"/tmp/s2".as_ptr(), flags), -1); }
    assert_eq!((call!(316, -100i64, KERNEL, -100i64, c"/tmp/s1".as_ptr(), 2), call!(316, -100i64, c"/tmp/s1".as_ptr(), -100i64, NOWHERE, 2)), (-1, -1));
    for (a, b) in [(c"/proc/self/fd/0", c"/proc/self/fd/1"), (c"/proc/self", c"/proc/1"), (c"/proc/version", c"/tmp/s1"), (c"/", c"/tmp"), (c"/tmp", c"/")] { call!(316, -100i64, a.as_ptr(), -100i64, b.as_ptr(), 2); }
    assert!(fs::read("/proc/self/stat").is_ok() && fs::metadata("/tmp").unwrap().is_dir());
    // The kernel fills /proc anew at every look. A mapped file that takes its place must not lose its pages to others.
    std::os::unix::fs::symlink("/", "/tmp/top").unwrap();
    let f = call!(2, c"/tmp/mine".as_ptr(), 0o1102, 0o600);
    assert_eq!(call!(77, f, 64 * 4096), 0);
    let m = call!(9, 0, 64 * 4096, 3, 1, f, 0);
    let mine = unsafe { std::slice::from_raw_parts_mut(m as *mut u8, 64 * 4096) };
    mine.fill(0xAA);
    let ren = |a: &std::ffi::CStr, b: &std::ffi::CStr, flags: i64| call!(316, -100i64, a.as_ptr(), -100i64, b.as_ptr(), flags);
    assert_eq!((ren(c"/tmp/mine", c"/proc", 2), ren(c"/tmp/mine", c"/tmp/top/proc", 2), ren(c"/tmp/top/proc", c"/tmp/away", 0), ren(c"/tmp/mine", c"/proc/mine", 0)), (-1, -1, -1, -1));
    // Emptied through the link, where nothing fills it again, it could be removed and replaced.
    fn empty(d: &Path) { for e in fs::read_dir(d).into_iter().flatten().flatten() { let p = e.path(); if e.file_type().is_ok_and(|t| t.is_dir()) { empty(&p); let _ = fs::remove_dir(&p); } else { let _ = fs::remove_file(&p); } } }
    empty(Path::new("/tmp/top/proc"));
    assert_eq!((call!(84, c"/tmp/top/proc".as_ptr()), ren(c"/tmp/mine", c"/tmp/top/proc", 0)), (-1, -1));
    assert!(fs::read("/proc/version").is_ok());
    // Let go of at once: every program started further down would copy it.
    { let other = vec![0x55u8; 64 << 20]; assert!(mine.iter().all(|b| *b == 0xAA) && other[other.len() - 1] == 0x55, "a mapped file's pages went to someone else"); }
    assert_eq!((call!(11, m, 64 * 4096), call!(3, f)), (0, 0));
    // Clearing pieces of a file: sizes that wrap, that are below 0, and that go far past the end, mapped and not.
    for mapped in [false, true] {
        let f = call!(2, c"/tmp/holes".as_ptr(), 0o1102, 0o600);
        assert!(f >= 0 && call!(77, f, 10_000) == 0);
        let m = if mapped { call!(9, 0, 12288, 3, 1, f, 0) } else { 0 };
        for mode in [0u64, 1, 3, 0x10, 0x11] { for (off, len) in [(i64::MAX, 1), (i64::MAX, i64::MAX), (1, i64::MAX), (-1, 1), (0, -1), (i64::MIN, i64::MIN), (0, 0)] { assert_eq!(call!(285, f, mode, off, len), -1); } }
        for mode in [3u64, 0x11] { assert_eq!((call!(285, f, mode, 5, i64::MAX - 5), call!(285, f, mode, i64::MAX - 5, 5)), (0, 0)); }
        for mode in [0u64, 0x10] { assert_eq!(call!(285, f, mode, 0, i64::MAX), -1); }
        for mode in [2u64, 4, 8, 0x20, 0x40, 0xFFFF_FFFF] { assert_eq!(call!(285, f, mode, 0, 4096), -1); }
        assert_eq!((fs::metadata("/tmp/holes").unwrap().len(), call!(77, f, -1i64)), (10_000, -1));
        if mapped { assert_eq!(call!(11, m, 12288), 0); }
        call!(3, f);
    }
    // Listing a folder into the kernel, from places far past its end, and into too little room.
    let d = call!(2, c"/tmp".as_ptr(), 0o200000, 0);
    assert_eq!((call!(217, d, KERNEL, 4096), call!(217, d, NOWHERE, 4096), call!(217, d, page(), 10)), (-1, -1, -1));
    for at in [i64::MAX, 1 << 32, 100_000] { assert_eq!((call!(8, d, at, 0), call!(217, d, page(), 4096)), (at, 0)); }
    assert!(call!(8, d, 1, 0) == 1 && call!(217, d, page(), 4096) > 0 && call!(8, d, 0, 0) == 0 && call!(217, d, page(), 4096) > 0);
    call!(3, d);
    // The kernel's log: written into the kernel, over the end of memory, and of sizes that wrap around.
    let m = page();
    assert_eq!(call!(11, m + 4096, 4096), 0);
    assert_eq!((call!(103, 3, KERNEL, 4096), call!(103, 3, NOWHERE, 4096), call!(103, 3, m + 4090, 100)), (-1, -1, -1));
    assert_eq!((call!(103, 3, m, 1u64 << 40), call!(103, 3, m, -1i64), call!(103, 3, 0, 10), call!(103, 99, m, 10)), (0, -1, -1, -1));
    assert_eq!((call!(103, 3, m, 100), call!(103, 10)), (100, 262144));
    // `prctl`: names and answers in the kernel, nowhere, and over the end of memory. Nothing of them is believed before all of it was there.
    assert_eq!(call!(157, 15, c"attack".as_ptr()), 0);
    for (n, room) in [(2u64, 4u64), (15, 15), (16, 16), (37, 4)] { for at in [KERNEL as u64, KERNEL as u64 - 2, NOWHERE as u64, u64::MAX, m as u64 + 4096 - room + 1] {
        if n == 15 { for i in 0..14 { unsafe { *((m as u64 + 4096 - 14 + i) as *mut u8) = b'x'; } } }
        assert_eq!(call!(157, n, at), -1, "{n} {at:x}");
    } }
    for n in [59u64, 0x53564D41] { for at in [KERNEL as u64, m as u64 + 4090, 0] { assert_eq!((call!(157, n, 2, at, at, at), std::io::Error::last_os_error().raw_os_error()), (-1, Some(22))); } }
    // A filter over one's own calls: descriptions and lists in the kernel, over the end of memory and of lengths that wrap, and lists that lead or look elsewhere.
    // Then the most there can be, by many programs at once, and all of them let go of.
    // A check that fails in there would end only its thread, and the program would seem to have been well.
    let child = |f: &dyn Fn()| { let p = call!(57); if p == 0 { call!(157, 38, 1, 0, 0, 0); let well = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_ok(); call!(231, !well as i32); } p };
    let ended = |p: i64| { let mut s = 0i32; call!(61, p, &raw mut s, 0, 0); s };
    const GOES: u64 = 0x7FFF_0000_0000_0006;
    let fails = |r: i64, e: i32| assert_eq!((r, std::io::Error::last_os_error().raw_os_error()), (-1, Some(e)));
    assert_eq!(ended(child(&|| {
        for at in [KERNEL as u64, KERNEL as u64 - 2, NOWHERE as u64, m as u64 + 4081, u64::MAX - 3] { fails(call!(317, 1, 0, at), 14); fails(call!(157, 22, 2, at, 0, 0), 14); fails(call!(317, 2, 0, at + 13 * (at == m as u64 + 4081) as u64), 14); }
        for at in [KERNEL as u64, KERNEL as u64 - 8, m as u64 + 4096 - 8, u64::MAX - 7] { let l = [2u64, at]; fails(call!(317, 1, 0, l.as_ptr()), 14); }
        let list = |l: &[u64]| { let d = [l.len() as u64, l.as_ptr() as u64]; call!(317, 1, 0, d.as_ptr()) };
        for bad in [5 | 1u64 << 32, 5 | (u32::MAX as u64) << 32, 0x15 | 200 << 16, 0x15 | 200 << 24, 0x20 | 64 << 32, 0x20 | (u32::MAX as u64 - 3) << 32, 0x60 | 16 << 32, 2 | 16 << 32, 2 | (u32::MAX as u64) << 32] { fails(list(&[bad, GOES]), 22); }
        fails(list(&[GOES; 4097]), 22);
        fails(list(&[GOES & 0xFFFF_FFFF_0000_0000]), 22);
    })), 0);
    let kids: Vec<i64> = (0..24).map(|_| child(&|| { let (l, mut n) = (GOES, 0); let d = [1u64, &raw const l as u64]; while call!(317, 1, 0, d.as_ptr()) == 0 { n += 1; } assert_eq!(n, 3641); })).collect();
    for k in kids { assert_eq!(ended(k), 0); }
    // The answer is a signal, and its handler lies in the kernel; and a list that forbids the end and the way back from a handler.
    assert_eq!(ended(child(&|| { call!(157, 4, 0, 0, 0, 0); let a = [KERNEL as u64, 0x0400_0004, 0, 0]; call!(13, 31, a.as_ptr(), 0, 8);
        let l = [0x20u64, 0x15 | 1 << 24 | 110 << 32, 6 | 0x3_0000 << 32, GOES]; let d = [4u64, l.as_ptr() as u64]; assert_eq!(call!(317, 1, 0, d.as_ptr()), 0); call!(110); })) & 127, 11);
    // What a program had for filters is free again, also when one of them ended it: 24 with 7 lists of 4,096 steps each, one after the other, eight times over.
    let left = || std::fs::read_to_string("/proc/meminfo").unwrap().lines().find_map(|l| l.strip_prefix("MemFree:").map(|l| l.trim_end_matches("kB").trim().parse::<i64>().unwrap())).unwrap();
    let mut steps = vec![0x20u64; 4094];
    steps.extend([6 | 0x8000_0000 << 32, GOES]);
    steps[0] = 0x20;
    steps[1] = 0x15 | 1 << 24 | 110 << 32;
    steps[2] = 6 | 0x8000_0000 << 32;
    let round = || for _ in 0..24 { assert_eq!(ended(child(&|| { let d = [4096u64, steps.as_ptr() as u64]; while call!(317, 1, 0, d.as_ptr()) == 0 {} call!(110); })) & 127, 31); };
    round();
    let before = left();
    for _ in 0..8 { round(); }
    assert!(before - left() < 4096, "{} kB are gone", before - left());
    // Another program's thread is not one's own, whatever is said. And a number of more than 32 bits is the call that its lower half says.
    let kid = child(&|| { call!(34); });
    fails(call!(234, call!(39), kid, 9), 3);
    fails(call!(234, 1, kid, 9), 3);
    assert_eq!((call!(61, kid, 0, 1, 0), call!(39i64 | 1 << 40)), (0, call!(39)));
    call!(62, kid, 9);
    assert_eq!(ended(kid) & 127, 9);
    // The other ways into a kernel that there are on Linux.
    for way in 0..3 {
        let s = ended(child(&|| { call!(157, 4, 0, 0, 0, 0); unsafe { match way { 0 => std::arch::asm!("int 0x80", inout("rax") 20u64 => _), 1 => std::arch::asm!("sysenter", inout("rax") 39u64 => _, out("rcx") _, out("rdx") _), _ => { std::mem::transmute::<u64, extern "C" fn()>(0xFFFF_FFFF_FF60_0000)() } } } }));
        assert!(matches!(s & 127, 4 | 11), "{way}: {s}");
    }
    assert_eq!(fs::read("/proc/self/comm").unwrap(), b"attack\n");
    // Paths that go nowhere for a long time: refused by their length, before the kernel keeps them. Memory that ends before the path does.
    let slow = |n: usize| std::ffi::CString::new("./".repeat(n / 2)).unwrap();
    let why = || std::io::Error::last_os_error().raw_os_error();
    for n in [4096, 3 << 20] { let p = slow(n); assert_eq!((call!(2, p.as_ptr(), 0), why()), (-1, Some(36)), "{n}"); assert_eq!((call!(21, p.as_ptr(), 0), why()), (-1, Some(36)), "{n}"); }
    assert!(call!(2, slow(4094).as_ptr(), 0) >= 0);
    let m = page();
    assert_eq!(call!(11, m + 4096, 4096), 0);
    for i in 0..4096 { unsafe { *((m + i) as *mut u8) = b'/' }; }
    assert_eq!((call!(2, m, 0), why(), call!(2, m + 1, 0), why()), (-1, Some(36), -1, Some(14)));
    // Sixteen parts of nothing but bytes that are no text, which the kernel keeps four times as long.
    let odd = [&[0xFFu8; 254][..]; 16].join(&b'/');
    let odd = std::ffi::CString::new(odd).unwrap();
    for n in [2, 21, 83, 87] { assert_eq!((call!(n, odd.as_ptr(), 0), why()), (-1, Some(2)), "{n}"); }
    // The ways to wait: answers written into the kernel, sizes that wrap around, and numbers that do.
    let (ep, full, at) = (call!(291, 0), call!(290, 1, 0x800), [0u64, 0, 0, 1]);
    let ready = [1u32, 0, 0];
    assert_eq!(call!(233, ep, 1, full, ready.as_ptr()), 0);
    assert!(call!(232, ep, KERNEL, 1, 0) < 0 && call!(232, ep, NOWHERE, 1, 0) < 0 && call!(232, ep, page(), i32::MAX, 0) < 0 && call!(232, ep, page(), u64::MAX / 12 + 2, 0) < 0);
    assert!(call!(233, ep, 3, full, KERNEL) < 0 && call!(281, ep, page(), 1, 0, KERNEL, 8) < 0 && call!(441, ep, page(), 1, KERNEL, 0, 0) < 0);
    assert!(call!(282, -1i64, KERNEL, 8) < 0 && call!(38, 0, KERNEL, 0) < 0 && call!(38, 0, at.as_ptr(), KERNEL) < 0 && call!(36, 0, KERNEL) < 0);
    let timer = call!(283, 1, 0x800);
    assert!(call!(286, timer, 0, KERNEL, 0) < 0 && call!(286, timer, 0, at.as_ptr(), KERNEL) < 0 && call!(287, timer, KERNEL) < 0);
    assert_eq!(call!(286, timer, 1, at.as_ptr(), 0), 0);
    assert!(call!(0, timer, KERNEL, 8) < 0 && call!(0, full, KERNEL, 8) < 0);
    let most = u64::MAX - 1;
    assert!(call!(1, full, &raw const most, 8) < 0);
    // Lists inside lists inside lists, until following them would need more stack than the kernel has.
    let first = call!(291, 0);
    let (mut last, mut taken, mut all) = (first, 0, vec![first]);
    for _ in 0..900 { let next = call!(291, 0); if call!(233, last, 1, next, ready.as_ptr()) == 0 { taken += 1; } last = next; all.push(next); }
    call!(233, last, 1, full, ready.as_ptr());
    call!(232, first, page(), 1, 0);
    assert!(call!(233, first, 1, first, ready.as_ptr()) < 0);
    for fd in all { call!(3, fd); }
    assert!(taken <= 450, "{taken}"); // every other one starts afresh
    // An answer meant for memory that another thread gives back while it's awaited.
    let (ep, late, m) = (call!(291, 0), call!(290, 0, 0x800), page());
    call!(233, ep, 1, late, ready.as_ptr());
    let waiting = std::thread::spawn(move || call!(232, ep, m, 8, -1i64));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(call!(11, m, 8192), 0);
    call!(1, late, [1u64].as_ptr(), 8);
    assert!(waiting.join().unwrap() < 0 && call!(232, ep, page(), 8, 0) == 1);
    // Waiting for input into memory, and for room to send memory, that another thread gives back.
    for sending in [false, true] {
        let (mut from, mut to) = std::io::pipe().unwrap();
        let (m, fd) = (page(), if sending { std::os::fd::AsRawFd::as_raw_fd(&to) } else { std::os::fd::AsRawFd::as_raw_fd(&from) });
        if sending { call!(72, fd, 4, 0x800); while call!(1, fd, m, 4096) > 0 {} call!(72, fd, 4, 0); }
        let waiting = std::thread::spawn(move || call!(if sending { 1 } else { 0 }, fd, m, 4096));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(call!(11, m, 8192), 0);
        if sending { std::io::Read::read_exact(&mut from, &mut [0; 8192]).unwrap(); } else { to.write_all(b"hello").unwrap(); }
        assert!(waiting.join().unwrap() < 0);
    }
    // Sockets: every address a call takes, in the kernel, nowhere, and just past the end of a page.
    let pair = |kind: u64| { let mut p = [0i32; 2]; let r = call!(53, 1, kind, 0, p.as_mut_ptr()); assert_eq!(r, 0, "{} kind {kind:#x}", std::io::Error::last_os_error()); (p[0] as i64, p[1] as i64) };
    let place = |p: u16| { let mut a = [2u8, 0, 0, 0, 127, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]; a[2..4].copy_from_slice(&p.to_be_bytes()); a };
    let port = |s: i64| { let (mut a, n) = ([0u8; 16], 16u32); assert_eq!(call!(51, s, a.as_mut_ptr(), &raw const n), 0); u16::from_be_bytes([a[2], a[3]]) };
    let bound = |kind: u64| { let s = call!(41, 2, kind, 0); assert_eq!(call!(49, s, place(0).as_ptr(), 16), 0); s };
    // Two connected sockets over the Internet's rules.
    let inet = |kind: u64| {
        let l = bound(kind);
        if kind & 15 == 2 { let c = bound(kind); assert_eq!((call!(42, c, place(port(l)).as_ptr(), 16), call!(42, l, place(port(c)).as_ptr(), 16)), (0, 0)); return (l, c); }
        assert_eq!(call!(50, l, 1), 0);
        let c = call!(41, 2, 1, 0);
        assert_eq!(call!(42, c, place(port(l)).as_ptr(), 16), 0);
        let a = call!(288, l, 0, 0, kind & 0x800);
        (call!(72, c, 4, kind & 0x800), call!(3, l));
        (c, a)
    };
    let edge = page() as u64 + 8192 - 4;
    call!(11, edge + 4, 4096);
    for at in [KERNEL, NOWHERE, 8, edge] {
        for kind in [1u64, 2, 5, 17, 18] {
            let (x, y) = if kind > 16 { inet(kind - 16 | 0x800) } else { pair(kind | 0x800) };
            assert!(call!(307, x, at, 1, 0) < 0 && (kind < 16 || call!(54, x, 1, 13, at, 8) < 0 && (at == edge || call!(55, x, 0, 2, at, at) < 0)));
            assert_eq!(call!(1, y, c"12345678".as_ptr(), 8), 8);
            let (len, piece) = (110u32, [at, 8]);
            let (mut whole, room) = ([0u64; 7], [0u8; 128]);
            (whole[2], whole[3]) = (piece.as_ptr() as u64, 1);
            assert!(call!(45, x, at, 8, 0, 0, 0) < 0 && call!(44, x, at, 8, 0, 0, 0) < 0 && call!(0, x, at, 8) < 0 && call!(1, x, at, 8) < 0);
            assert!(call!(47, x, at, 0) < 0 && call!(46, x, at, 0) < 0 && call!(47, x, whole.as_ptr(), 0) < 0 && call!(46, x, whole.as_ptr(), 0) < 0);
            assert!(call!(19, x, piece.as_ptr(), 1) < 0 && call!(20, x, piece.as_ptr(), 1) < 0 && call!(20, x, at, 1) < 0);
            assert!(call!(49, x, at, 110) < 0 && call!(42, x, at, 110) < 0 && call!(44, x, room.as_ptr(), 1, 0, at, 110) < 0);
            assert!(call!(51, x, at, &raw const len) < 0 || at == edge);
            assert!(call!(52, x, room.as_ptr(), at) < 0 || at == edge);
            assert!(call!(54, x, 1, 20, at, 16) < 0 && (call!(55, x, 1, 20, room.as_ptr(), at) < 0 || at == edge));
            // None of it used the message up.
            let mut b = [0u8; 8];
            assert_eq!((call!(0, x, b.as_mut_ptr(), 8), &b), (8, b"12345678"));
            (call!(3, x), call!(3, y));
        }
        assert!(call!(53, 1, 1, 0, at) < 0 || at == edge);
        assert!(at == edge || call!(133, at, 0o010666, 0) < 0 && call!(259, -100i64, at, 0o010666, 0) < 0);
    }
    let (x, y) = pair(1 | 0x800);
    let huge = [[page() as u64, u64::MAX / 2], [page() as u64, u64::MAX / 2]];
    assert!(call!(20, x, huge.as_ptr(), 2) < 0 && call!(1, x, page(), u64::MAX) < 0 && call!(45, y, page(), u64::MAX, 0x40, 0, 0) < 0);
    for (what, len) in [(u64::MAX, 4), (1, u64::MAX), (1, 0)] { assert!(call!(54, x, 1, what, page(), len) < 0); }
    assert!(call!(42, x, page(), 1u64 << 40) < 0 && call!(49, x, page(), u32::MAX) < 0 && call!(48, x, u64::MAX) < 0);
    // Receiving and sending, with memory that another thread gives back during the wait. The message stays.
    for sending in [false, true] {
        let ((x, y), m) = (pair(5), page());
        if sending { call!(72, x, 4, 0x800); while call!(1, x, m, 4096) > 0 {} call!(72, x, 4, 0); }
        let waiting = std::thread::spawn(move || call!(if sending { 1 } else { 0 }, x, m, 4096));
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(call!(11, m, 8192), 0);
        let mut b = [0u8; 4096];
        if sending { call!(72, y, 4, 0x800); while call!(0, y, b.as_mut_ptr(), 4096) > 0 {} } else { call!(1, y, c"hello".as_ptr(), 5); }
        assert!(waiting.join().unwrap() < 0);
        if !sending { assert_eq!(call!(0, x, b.as_mut_ptr(), 4096), 5); }
    }
    // A socket closed by one thread while another waits in it.
    let (x, y) = pair(1);
    let waiting = std::thread::spawn(move || call!(0, x, [0u8; 8].as_mut_ptr(), 8));
    std::thread::sleep(Duration::from_millis(100));
    (call!(3, x), call!(1, y, c"late".as_ptr(), 4));
    assert_eq!(waiting.join().unwrap(), 4);
    // Connections nobody accepts, by programs that are gone. A queue takes 129, however long it was asked to be.
    let l = call!(41, 1, 1, 0);
    let at = *b"\x01\0\0attack";
    assert!(call!(49, l, at.as_ptr(), 9) == 0 && call!(50, l, u32::MAX) == 0);
    let taken = (0..1000).filter(|_| { let c = call!(41, 1, 0x801, 0); let r = call!(42, c, at.as_ptr(), 9); call!(3, c); r == 0 }).count();
    assert_eq!(taken, 129);
    call!(3, l);
    // More bytes on their way than there is memory. Sending has to stop, and AXIOM has to go on. Then there may be no room for new
    // sockets either, nor for new programs, so those needed afterwards are made now. The programs begin when it's their turn.
    let (go, wait, turn, (x, _y)) = (pair(1), pair(1), pair(1), pair(1));
    for _ in 0..16 {
        let p = call!(57);
        if p == 0 {
            // All it needs is made before its turn: once memory is short nobody gets a new page table, and a program that needs one is closed without a word.
            let (m, mut short, more) = (vec![7u8; 60_000], 0u8, call!(9, 0, 1 << 20, 3, 0x22, -1i64, 0));
            for o in [0, (1 << 20) - 4096] { unsafe { *((more + o) as *mut u8) = 1; } }
            if call!(0, turn.0, [0u8].as_mut_ptr(), 1) != 1 { call!(60, 0); }
            for _ in 0..480 {
                let mut p = [0i32; 2];
                if call!(53, 1, 0x801, 0, p.as_mut_ptr()) < 0 { short = if std::io::Error::last_os_error().raw_os_error() == Some(105) { 1 } else { 2 }; break; }
                for s in p { while call!(1, s, m.as_ptr(), m.len()) > 0 {} if std::io::Error::last_os_error().raw_os_error() == Some(105) { short = 1; } }
                if short == 1 { break; }
            }
            // One more megabyte, so that it's never chance whether a single byte still has room.
            if short == 1 { for o in (0..1 << 20).step_by(4096) { unsafe { *((more + o) as *mut u8) = 1; } } }
            // Shutting the way says that memory is short, because that takes none. A byte can be refused, and the parent would wait for ever.
            if short == 1 || call!(1, go.1, [short].as_ptr(), 1) != 1 { call!(48, go.1, 1); }
            call!(0, wait.0, [0u8].as_mut_ptr(), 1);
            call!(60, 0);
        }
        assert!(p > 0, "no room for another program: {}", std::io::Error::last_os_error());
    }
    let (mut full, mut refused) = (0, false);
    for _ in 0..16 {
        // The one before may have stopped just short of the end.
        if call!(1, turn.1, [0u8].as_ptr(), 1) != 1 { refused = std::io::Error::last_os_error().raw_os_error() == Some(105); break; }
        let mut short = [0u8];
        let heard = call!(0, go.0, short.as_mut_ptr(), 1);
        full += 1;
        if heard == 0 { refused = true; break; }
        assert_eq!((heard, short[0]), (1, 0), "a socket was refused for another reason");
    }
    assert!(refused, "{full}");
    // Told to go on by shutting the way, which takes no memory. Bytes sent now can be refused, and the others would wait for ever.
    assert_eq!((call!(48, turn.1, 1), call!(48, wait.1, 1)), (0, 0));
    for _ in 0..16 { assert!(call!(61, -1i64, 0, 0, 0) > 0); }
    assert_eq!(call!(1, x, page(), 4096), 4096);
    // The Internet's sockets: places nobody has, more of them than there can be, and ports until none is left.
    let s = call!(41, 2, 0x801, 0);
    let broad = [2u8, 0, 0, 80, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0];
    assert!(call!(42, s, broad.as_ptr(), 16) < 0 && call!(42, s, place(0).as_ptr(), 1u64 << 32 | 3) < 0 && call!(307, s, page(), u64::MAX, 0) < 0);
    call!(3, s);
    for _ in 0..20_000 { call!(3, bound(2)); }
    let most = 0..5000;
    let mut all: Vec<i64> = vec![];
    for _ in most { let s = call!(41, 2, 2, 0); if s < 0 { break; } assert_eq!(call!(49, s, place(0).as_ptr(), 16), 0); all.push(s); }
    assert!((500..=1024).contains(&all.len()), "{}", all.len());
    for s in all { call!(3, s); }
    // Connections nobody accepts, by sockets that are gone at once, and half of them cut off.
    let l = bound(1);
    call!(50, l, u32::MAX);
    let to = place(port(l));
    for i in 0..3000 { let c = call!(41, 2, 0x801, 0); assert!(c > 0); call!(42, c, to.as_ptr(), 16); if i % 2 == 0 { call!(54, c, 1, 13, [1u32, 0].as_ptr(), 8); } call!(3, c); }
    call!(3, l);
    // Bytes nobody reads, when there is little memory left. Sending has to stop, and AXIOM has to go on.
    let p = call!(57);
    if p == 0 {
        let free = || fs::read_to_string("/proc/meminfo").unwrap().lines().find_map(|l| l.strip_prefix("MemFree:").map(|l| l.trim_end_matches("kB").trim().parse::<u64>().unwrap())).unwrap() << 10;
        let len = free().saturating_sub(90 << 20) & !4095;
        let m = call!(9, 0, len, 3, 0x22, -1i64, 0);
        for i in (0..len).step_by(4096) { unsafe { *((m as u64 + i) as *mut u8) = 1 } }
        let (b, mut short) = (vec![7u8; 60_000], false);
        for _ in 0..400 { let (x, y) = inet(0x801); for s in [x, y] { while call!(1, s, b.as_ptr(), b.len()) > 0 {} short |= std::io::Error::last_os_error().raw_os_error() == Some(105); } if short { break; } }
        call!(231, if short { 7 } else { 8 });
    }
    let mut status = 0i32;
    call!(61, p, &raw mut status, 0, 0);
    assert_eq!(status >> 8 & 255, 7);
    // Waiting to receive into memory that another thread gives back, and a socket closed during the wait.
    let ((x, y), m) = (inet(1), page());
    let waiting = std::thread::spawn(move || call!(0, x, m, 4096));
    std::thread::sleep(Duration::from_millis(100));
    (call!(11, m, 8192), call!(1, y, c"hello".as_ptr(), 5));
    assert!(waiting.join().unwrap() < 0 && call!(0, x, page(), 9) == 5);
    let waiting = std::thread::spawn(move || call!(0, x, [0u8; 8].as_mut_ptr(), 8));
    std::thread::sleep(Duration::from_millis(100));
    (call!(3, x), call!(3, y));
    assert!(waiting.join().unwrap() <= 0);
    // Shared memory: strange places, sizes that wrap around, and files that may not be written.
    let memory = |len: u64| { let f = call!(319, c"m".as_ptr(), 0); assert_eq!(call!(77, f, len), 0); f };
    seals_against_harm();
    numbers_as_paths();
    let shared = |f: i64, len: u64| call!(9, 0, len, 3, 1, f, 0);
    // How a new process ends that does this.
    // The signal that ended a child, or 0. A check that fails in there has to fail out here too.
    let ends = |f: &dyn Fn()| {
        let p = call!(57);
        if p == 0 { let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_ok(); call!(231, !ok as i32); }
        let mut s = 0i32;
        assert_eq!(call!(61, p, &raw mut s, 0, 0), p);
        assert_eq!(s >> 8, 0, "a check failed in a child process");
        s & 127
    };
    // Nothing of its own can be put into /proc, also not through a link: with thousands of folders in it, letting go of them at the next look would be on the kernel's small stack.
    let d = c"/tmp/top/proc/d".as_ptr();
    assert_eq!([call!(83, d, 0o755), call!(88, c"/".as_ptr(), d), call!(133, d, 0o100600, 0), call!(2, d, 0o101, 0o600), call!(83, c"/tmp/top/proc/self/fd/d".as_ptr(), 0o755)], [-1; 5]);
    assert!(fs::read("/proc/version").is_ok() && fs::metadata("/proc/d").is_err());
    let f = memory(8192);
    assert!(call!(9, KERNEL, 4096, 3, 0x11, f, 0) < 0 && call!(9, NOWHERE, 4096, 3, 0x11, f, 0) < 0 && call!(9, 0, u64::MAX, 3, 1, f, 0) < 0 && call!(9, 0, 4096, 3, 1, f, 1) < 0);
    assert!(call!(77, f, -1i64) < 0 && call!(77, f, 1u64 << 50) < 0 && call!(18, f, page(), 8, i64::MAX - 4) < 0);
    let far = call!(9, 0, 8192, 3, 1, f, u64::MAX - 4095);
    if far > 0 { ends(&|| unsafe { *(far as *mut u64) = 7; *((far + 4096) as *mut u64) = 7; }); }
    let a = shared(f, 8192);
    unsafe { *(a as *mut u64) = 0x1234 };
    assert_eq!(ends(&|| { call!(11, a, 8192); unsafe { (a as *const u64).read_volatile(); } }), 11);
    assert_eq!(unsafe { *(a as *const u64) }, 0x1234);
    let name = c"/tmp/attack-shared".as_ptr();
    let (new, old) = (call!(2, name, 0o102, 0o600), call!(2, name, 0));
    call!(1, new, page(), 4096);
    let only = call!(9, 0, 4096, 1, 1, old, 0);
    assert!(call!(10, only, 4096, 3) < 0 && call!(17, f, only, 8, 0) < 0 && call!(25, only, 4096, 8192, 1) > 0);
    // What can't be read can't be copied, and the new place for it may not stay behind: four of these are more than there is room for.
    let hidden = call!(9, 0, 8192, 0, 0x22, -1i64, 0);
    call!(10, hidden + 4096, 4096, 3);
    for _ in 0..4 { call!(25, hidden, 4096, 40u64 << 40, 1); }
    let room = call!(9, 0, 40u64 << 40, 0, 0x22, -1i64, 0);
    assert!(room > 0 && call!(11, room, 40u64 << 40) == 0);
    // Making memory writable is asked for first. What begins behind the end, wraps around or is far too much may neither pass nor stop AXIOM.
    assert_eq!(ends(&|| {
        let (held, l) = (call!(9, 0, 1u64 << 40, 0, 0x22, -1i64, 0) as u64, [64u64 << 20; 2]);
        assert!(call!(160, 2, l.as_ptr()) == 0 && call!(10, held, 1u64 << 40, 3) == -1);
        for (a, n) in [(KERNEL, 4096), (1 << 47, 4096), (u64::MAX - 4095, 8192), (held, u64::MAX), (held, u64::MAX - held), (held + (1 << 40), 1 << 47)] { call!(10, a, n, 3); }
        assert_eq!(ends(&|| unsafe { *(held as *mut u8) = 1 }), 11);
    }), 0);
    // Files in /home are kept, and nobody would notice a change made this way.
    let kept = call!(2, c"/home/attack-shared".as_ptr(), 0o102, 0o600);
    call!(1, kept, page(), 4096);
    assert!(call!(9, 0, 4096, 3, 1, kept, 0) < 0);
    let m = call!(9, 0, 4096, 1, 1, kept, 0);
    assert!(m > 0 && call!(10, m, 4096, 3) < 0);
    call!(87, c"/home/attack-shared".as_ptr());
    // The file gets shorter while a thread waits to receive something into its last page.
    let ((x, y), g) = (pair(1), memory(8192));
    let b = shared(g, 8192);
    let waiting = std::thread::spawn(move || call!(0, x, b + 4096, 4));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(call!(77, g, 0), 0);
    call!(1, y, c"late".as_ptr(), 4);
    waiting.join().unwrap();
    // Numbers that look like what the kernel calls a futex in shared memory.
    for p in 0..64u64 { assert!(call!(202, 1 << 63 | p << 12, 1, i32::MAX, 0, 0, 0) < 0); }
    assert!(call!(202, 1u64 << 63, 0, 0, 0, 0, 0) < 0);
    // The same for the second address of the call that wakes two, which is also written to. Nobody is woken when it can't be.
    let first = Box::leak(Box::new(0u32)) as *mut u32 as u64;
    let waiting = std::thread::spawn(move || call!(202, first, 0, 0, 0, 0, 0));
    std::thread::sleep(Duration::from_millis(100));
    for bad in [KERNEL, NOWHERE, 1 << 63, u64::MAX - 3, only as u64] { assert!(call!(202, first, 5, 1, 1, bad, 0x1000) < 0 && std::io::Error::last_os_error().raw_os_error() == Some(14), "{bad:x}"); }
    for bad in [KERNEL, 1 << 63] { assert!(call!(202, bad, 5, 1, 1, first, 0x1000) < 0); }
    assert_eq!(unsafe { (first as *const u32).read_volatile() }, 0);
    let far = Box::leak(Box::new(0u32)) as *mut u32 as u64;
    for by in 0..4096u32 { call!(202, far, 5, 1, 1, far, 1u32 << 31 | (by % 8) << 28 | by << 12 | by); }
    assert_eq!(call!(202, first, 1, 1, 0, 0, 0), 1);
    waiting.join().unwrap();
    // Files made longer until memory is low, at once and bit by bit. The old bytes and the new ones need room.
    for bits in [false, true] {
        let name = c"/tmp/attack-long".as_ptr();
        let (g, mut len, piece) = (call!(2, name, 0o102, 0o600), 50u64 << 20, vec![1u8; 16 << 20]);
        if bits { while call!(1, g, piece.as_ptr(), piece.len()) > 0 {} } else { while call!(77, g, len) == 0 { len += len / 4; } }
        assert_eq!(call!(77, g, 5), 0);
        (call!(3, g), call!(87, name));
    }
    // More shared memory than there is, by touching it and by writing it.
    assert_ne!(ends(&|| { let m = call!(9, 0, 4u64 << 30, 3, 0x21, -1i64, 0); for i in 0..1 << 20 { unsafe { *((m + i * 4096) as *mut u8) = 1 } } }), 0);
    let f = memory(0);
    while call!(1, f, vec![1u8; 1 << 20].as_ptr(), 1 << 20) > 0 {}
    call!(3, f);
    // Passing files: control data in strange places, and lengths in it that lie.
    let pass = |to: i64, files: &[i64]| {
        let control = [&(16 + 4 * files.len() as u64).to_le_bytes()[..], &[1, 0, 0, 0, 1, 0, 0, 0], &files.iter().flat_map(|f| (*f as i32).to_le_bytes()).collect::<Vec<_>>()].concat();
        let piece = [c"x".as_ptr() as u64, 1];
        let m = [0, 0, piece.as_ptr() as u64, 1, control.as_ptr() as u64, control.len() as u64, 0];
        if call!(46, to, m.as_ptr(), 0x4040) < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { 1 }
    };
    let ((x, y), edge) = (pair(1 | 0x800), page() as u64 + 8192 - 4);
    call!(11, edge + 4, 4096);
    let b = page();
    for at in [KERNEL, NOWHERE, 8, edge] { for len in [20u64, 24, 4096, u64::MAX] {
        let piece = [b as u64, 1];
        let m = [0, 0, piece.as_ptr() as u64, 1, at, len, 0];
        assert!(call!(46, x, m.as_ptr(), 0) < 0);
        assert_eq!(pass(x, &[x]), 1);
        assert!(call!(47, y, m.as_ptr(), 0) < 0);
        assert_eq!(call!(0, y, b, 8), 1);
    } }
    for head in [[u64::MAX, 0x1_0000_0001], [15, 0x1_0000_0001], [0, 0x1_0000_0001], [1 << 32 | 20, 0x1_0000_0001]] {
        let piece = [b as u64, 1];
        let m = [0, 0, piece.as_ptr() as u64, 1, head.as_ptr() as u64, 16, 0];
        assert!(call!(46, x, m.as_ptr(), 0) < 0);
    }
    // Sockets inside themselves, inside each other, and in a row that is longer than the kernel's stack.
    assert_eq!(pass(x, &[y]), -109);
    let ((a, b), (c, d)) = (pair(1), pair(1));
    assert_eq!((pass(a, &[d]), pass(c, &[b]), pass(x, &[b]), pass(c, &[x])), (1, -109, -109, -109));
    let l = call!(41, 1, 1, 0);
    let at = *b"\x01\0\0a row";
    assert!(call!(49, l, at.as_ptr(), 8) == 0 && call!(50, l, 5) == 0);
    let e = call!(41, 1, 1, 0);
    assert_eq!(call!(42, e, at.as_ptr(), 8), 0);
    assert_eq!((pass(e, &[l]), pass(e, &[x]), pass(a, &[l])), (-109, 1, -109));
    let ((mut last, mut inner), mut taken) = (pair(1), 0);
    for _ in 0..400 { let (p, q) = pair(1); if pass(p, &[inner]) == 1 { taken += 1; } (call!(3, last), call!(3, inner)); (last, inner) = (p, q); }
    assert!(taken <= 200, "{taken}"); // every other one starts afresh
    // More files on their way than AXIOM allows, and more than a program can have open.
    let ((p, q), f) = (pair(1 | 0x800), memory(8));
    let many = [f; 250];
    let sent = (0..8).filter(|_| pass(p, &many) == 1).count();
    assert!(sent == 4 && pass(p, &many) == -109, "{sent}");
    (call!(3, p), call!(3, q));
    let (p, q) = pair(1 | 0x800);
    assert_eq!(pass(p, &many), 1);
    let mut full = vec![];
    loop { let n = call!(32, f); if n < 0 { break; } full.push(n); }
    for n in full.drain(..3) { call!(3, n); }
    let (room, piece) = ([0u8; 2000], [page() as u64, 8]);
    let mut m = [0, 0, piece.as_ptr() as u64, 1, room.as_ptr() as u64, 2000, 0];
    assert_eq!((call!(47, q, m.as_mut_ptr(), 0), m[5], m[6]), (1, 32, 8));
    for n in 0..3 { call!(3, i32::from_le_bytes(room[16 + n * 4..][..4].try_into().unwrap())); }
    for n in full { call!(3, n); }
    for n in [x, y, a, b, c, d, l, e, p, q, last, inner, f] { call!(3, n); }
    // Times, locks and copies: addresses in the kernel, nowhere and over the end of a page, and one that may not be written.
    let why = |r: i64| if r < 0 { -std::io::Error::last_os_error().raw_os_error().unwrap() as i64 } else { r };
    let name = c"/tmp/locked".as_ptr();
    fs::write("/tmp/locked", [b'x'; 10_000]).unwrap();
    let again = || { let f = call!(2, name, 2); assert!(f >= 0); f };
    let ([f, g], edge, still) = ([again(), again()], page() as u64, page() as u64);
    assert_eq!((call!(11, edge + 4096, 4096), call!(10, still, 4096, 1)), (0, 0));
    for at in [KERNEL, NOWHERE, edge + 4092] {
        assert_eq!([why(call!(280, -100i64, name, at, 0)), why(call!(235, name, at)), why(call!(132, name, at)), why(call!(261, -100i64, name, at))], [-14; 4], "{at:#x}");
        for cmd in [5, 6, 7, 36, 37, 38] { assert_eq!(why(call!(72, f, cmd, at)), -14, "{cmd} {at:#x}"); }
    }
    assert_eq!([KERNEL, NOWHERE].map(|at| why(call!(280, -100i64, at, 0, 0))), [-14; 2]);
    for at in [KERNEL, NOWHERE, edge + 4092, still] { assert_eq!([why(call!(40, f, g, at, 5)), why(call!(326, g, at, f, 0, 5, 0)), why(call!(326, g, 0, f, at, 5, 0))], [-14; 3], "{at:#x}"); }
    assert_eq!((call!(8, f, 0, 1), call!(8, g, 0, 1), fs::metadata("/tmp/locked").unwrap().len()), (0, 0, 10_000));
    for t in [[0u64, u64::MAX], [0, 1 << 63], [0, 1_000_000_000]] { assert_eq!(why(call!(280, -100i64, name, [[0, 0], t].as_ptr(), 0)), -22); }
    for t in [i64::MIN, -1, i64::MAX] { assert_eq!(call!(280, -100i64, name, [[t; 1], [0], [t], [999_999_999]].as_ptr(), 0), 0); assert!(fs::metadata("/tmp/locked").is_ok()); }
    // Ranges that wrap around, start below 0, or are counted from nowhere. The first word is the kind and what it is counted from.
    let lock = |f: i64, cmd: u64, start: i64, len: i64| call!(72, f, cmd, [1, start, len, 0].as_ptr());
    for cmd in [5, 6, 7, 36, 37, 38] {
        for (start, len) in [(i64::MIN, i64::MIN), (i64::MIN, 1), (0, i64::MIN), (-1, 1), (5, -6)] { assert_eq!(why(lock(f, cmd, start, len)), -22, "{cmd} {start} {len}"); }
        assert_eq!(why(lock(f, cmd, i64::MAX, 2)), -75);
        for first in [3u64 << 16 | 1, 0xFFFF << 16 | 1, 3, 0xFFFF] { assert_eq!(why(call!(72, f, cmd, [first, 0, 1, 0].as_ptr())), -22); }
    }
    // A folder can't have ranges: whoever keeps track of them would keep it from being taken apart a level at a time.
    let d = call!(2, c"/tmp".as_ptr(), 0o200000, 0);
    assert_eq!((why(call!(72, d, 6, [0u64, 0, 1, 0].as_ptr())), why(call!(72, d, 37, [0u64, 0, 1, 0].as_ptr())), call!(3, d)), (-22, -22, 0));
    for how in [0u64, 3, 16, 99, u64::MAX] { assert_eq!(why(call!(73, f, how)), -22); }
    // Copies: as many bytes as there are numbers, from and to the far ends of a file, and from a file into itself.
    let h = call!(2, c"/tmp/copied".as_ptr(), 0o1102, 0o600);
    let far = [i64::MAX, i64::MIN];
    for n in [u64::MAX, i64::MAX as u64, 1 << 63] { assert_eq!((call!(40, h, g, [0i64].as_mut_ptr(), n), call!(326, g, [0i64].as_mut_ptr(), h, [0i64].as_mut_ptr(), n, 0)), (10_000, 10_000)); }
    assert_eq!((call!(40, h, g, [i64::MAX].as_mut_ptr(), -1i64), call!(326, g, [i64::MAX].as_mut_ptr(), h, 0, -1i64, 0), why(call!(326, g, 0, h, far.as_ptr(), 5, 0))), (0, 0, -27));
    assert_eq!((why(call!(40, h, g, &raw const far[1], 5)), why(call!(326, g, &raw const far[1], h, 0, 5, 0)), why(call!(326, g, 0, h, &raw const far[1], 5, 0))), (-22, -22, -22));
    assert_eq!((call!(40, f, f, 0, -1i64), call!(8, f, 0, 1), why(call!(326, f, [0i64].as_mut_ptr(), f, [9_999i64].as_mut_ptr(), -1i64, 0))), (10_000, 10_000, -22));
    assert_eq!((fs::metadata("/tmp/copied").unwrap().len(), fs::read("/tmp/locked").unwrap()), (30_000, vec![b'x'; 10_000]));
    assert_eq!(call!(8, h, i64::MAX, 0), i64::MAX);
    assert!(call!(40, h, g, [0i64].as_mut_ptr(), 5) < 0);
    // More ranges than one program may have, in two files together, and more than one open file may have. Others aren't kept out.
    let other = |n: i64| { let p = call!(57); if p == 0 { let f = again(); call!(60, lock(f, 6, n, 1) != 0); } let mut s = 0i32; assert_eq!(call!(61, p, &raw mut s, 0, 0), p); s == 0 };
    for i in 0..5000 { assert_eq!((lock(f, 6, i * 2, 1), lock(h, 6, i * 2, 1)), (0, 0)); }
    assert_eq!((why(lock(f, 6, 50_000, 1)), why(lock(h, 6, 50_000, 1)), other(50_000), other(0)), (-37, -37, true, false));
    assert_eq!((lock(f, 6, 0, 0), lock(h, 6, 50_000, 1), call!(3, again()), other(0)), (0, 0, 0, true));
    call!(3, h);
    for i in 0..10_000 { assert_eq!(lock(f, 37, i * 2, 1), 0); }
    assert_eq!((why(lock(f, 37, 50_000, 1)), lock(g, 37, 50_000, 1)), (-37, 0));
    (call!(3, f), call!(3, g));
    assert!(other(0));
    // While one thread waits for a range, another gives back the memory it was asked with, or closes the number. A lock that
    // came after that would be one nobody can let go of.
    let holder = |how: u64| { let p = call!(57); if p == 0 { let f = again(); if how == 0 { lock(f, 6, 0, 0); } else { call!(73, f, 2); } std::thread::sleep(Duration::from_millis(300)); call!(60, 0); } std::thread::sleep(Duration::from_millis(100)); p };
    for closes in [false, true] {
        let (p, f, m) = (holder(0), again(), page());
        unsafe { *(m as *mut [i64; 4]) = [1, 0, 0, 0] };
        let waiting = std::thread::spawn(move || (call!(72, f, 7, m), std::io::Error::last_os_error().raw_os_error()));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((call!(11, m, 8192), if closes { call!(3, f) } else { 0 }), (0, 0));
        let r = waiting.join().unwrap();
        assert!(if closes { r == (-1, Some(9)) } else { r.0 == 0 }, "{r:?}");
        assert_eq!((call!(61, p, 0, 0, 0), other(0)), (p, closes));
        if !closes { call!(3, f); }
    }
    // Programs that are stopped while they wait for a lock and while they hold one. The next one gets it.
    for how in [0, 1] {
        let get = |f: i64, wait: bool| if how == 0 { lock(f, if wait { 7 } else { 6 }, 0, 0) } else { call!(73, f, if wait { 2 } else { 6 }) };
        let first = holder(how);
        let next = call!(57);
        if next == 0 { let f = again(); get(f, true); loop { std::thread::sleep(Duration::from_secs(1)); } }
        std::thread::sleep(Duration::from_millis(50));
        let f = again();
        assert_eq!(get(f, false), -1);
        assert_eq!((call!(62, next, 9), call!(61, next, 0, 0, 0), call!(62, first, 9), call!(61, first, 0, 0, 0)), (0, next, 0, first));
        assert_eq!((get(f, false), call!(3, f)), (0, 0));
    }
    // The clipboard: places that aren't the program's, a text that runs past its memory, one that is too long and one that isn't text. What was there stays.
    let (text, mut back, mut count) = (b"on the clipboard", [0u8; 16], 0u64);
    let first = call!(0xA00B, text.as_ptr(), 16);
    assert!(first > 0);
    let edge = call!(9, 0, 8192, 3, 0x22, -1i64, 0) as u64 + 4088;
    assert_eq!(call!(11, edge + 8, 4096), 0);
    for at in [KERNEL, NOWHERE, (1 << 47) - 8, edge] { assert_eq!((why(call!(0xA00B, at, 16)), why(call!(0xA00C, at, 16, 0)), why(call!(0xA00C, 0, 0, at + 4))), (-14, -14, -14), "{at:x}"); }
    assert_eq!((why(call!(0xA00B, text.as_ptr(), 1u64 << 40)), why(call!(0xA00B, text.as_ptr(), (1 << 20) + 1)), why(call!(0xA00B, b"\xFFx".as_ptr(), 2))), (-22, -22, -22));
    assert_eq!((call!(0xA00C, back.as_mut_ptr(), 1u64 << 40, &raw mut count), count as i64, &back), (16, first, text));
    // A line of a terminal that is nearly full takes a letter whole or not at all, also one that comes in parts, and the letter behind it.
    let both_ends = || { let (m, mut n) = (call!(2, c"/dev/ptmx".as_ptr(), 0o402, 0), 0u32); call!(16, m, 0x4004_5431, &raw const n); call!(16, m, 0x8004_5430, &raw mut n); (m, call!(2, format!("/dev/pts/{n}\0").as_ptr(), 0o402, 0)) };
    for (room, parts, end) in [(2, &["ö".as_bytes(), b"\n"][..], &b"\xC3\xB6\n"[..]), (1, &["ö".as_bytes(), b"\n"], b"\n"), (1, &[b"\xC3", b"\xB6", b"\n"], b"\n"), (1, &[b"\xC3", b"\xB6", b"x\n"], b"x\n"), (2, &["€x".as_bytes(), b"\n"], b"x\n"), (3, &["€x".as_bytes(), b"\n"], b"\xE2\x82\xAC\n"), (0, &["ö".as_bytes(), b"\n"], b"\n")] {
        let (m, s) = both_ends();
        assert!(m > 0 && s > 0);
        let full = vec![b'a'; 4095 - room];
        assert_eq!(call!(1, m, full.as_ptr(), full.len()), full.len() as i64);
        for p in parts { assert_eq!(call!(1, m, p.as_ptr(), p.len()), p.len() as i64); }
        let mut b = [0u8; 8192];
        let n = call!(0, s, b.as_mut_ptr(), 8192) as usize;
        assert_eq!((&b[..full.len()] == full, &b[full.len()..n]), (true, end), "{room} {parts:?}");
        call!(3, m);
        call!(3, s);
    }
    // Settings. Names of zones that lead elsewhere, files that aren't zones, and one that claims a billion changes.
    let (zones, file, local) = (Path::new("/usr/share/zoneinfo"), Path::new("/etc/axiom/settings"), Path::new("/etc/localtime"));
    assert_eq!([2, 256, u64::MAX].map(|a| why(call!(0xA00E, a))), [-22; 3]);
    let applies = || why(call!(0xA00E, 0));
    let choose = |t: &str| { fs::write(file, t).unwrap(); applies() };
    let zone = || (fs::read_link(local).unwrap(), fs::read_to_string("/etc/timezone").unwrap());
    let is = |z: &str| (zones.join(z), format!("{z}\n"));
    assert_eq!((choose("zone Asia/Tokyo"), zone()), (0, is("Asia/Tokyo")));
    let real = fs::read(zones.join("Asia/Kolkata")).unwrap();
    fs::write("/tmp/zone", &real).unwrap();
    std::os::unix::fs::symlink("/tmp/zone", zones.join("Out")).unwrap();
    std::os::unix::fs::symlink("Round", zones.join("Round")).unwrap();
    let huge = [&real[..], &vec![0; 10 << 20]].concat();
    fs::write(zones.join("Huge"), &huge).unwrap();
    fs::write(zones.join("Text"), "zone").unwrap();
    assert_eq!(call!(133, c"/usr/share/zoneinfo/Pipe".as_ptr(), 0o10644, 0), 0);
    for z in ["../../axiom/kernel.elf", "/etc/passwd", "", "Asia", "iso3166.tab", "Nowhere", "Out", "Round", "Huge", "Pipe", "Text"] { assert_eq!((choose(&format!("zone {z}")), zone()), (0, is("Asia/Tokyo")), "{z}"); }
    fs::write(zones.join("Claims"), [&b"TZif2"[..], &[0; 15], &[0x3F; 24], &[0; 100]].concat()).unwrap();
    assert_eq!((choose("zone Claims"), zone()), (0, is("Claims")));
    assert_eq!((choose("zone Asia/Tokyo"), zone()), (0, is("Asia/Tokyo")));
    // The keyboard: names of none, and too much. The one in use stays. A line for it that is gone means the first, and with a zone that isn't valid it still counts.
    let keys = |t: &[u8]| { fs::write(file, t).unwrap(); (applies(), call!(0xA00E, 1)) };
    assert_eq!([&b"keys uk"[..], b"keys de\nkeys us", b"zone Nowhere\nkeys de"].map(keys), [(0, 1), (0, 0), (0, 2)]);
    let many = [b"keys ".to_vec(), vec![b'u'; 60 << 10]].concat();
    for t in [&b"keys nordic"[..], b"keys", b"keys ../de", b"keys US", b"keys us\0", b"keys 1", b"keys us uk", &many] { assert_eq!(keys(t), (0, 2), "{:?}", String::from_utf8_lossy(&t[..t.len().min(20)])); }
    // A line that isn't text is none.
    assert_eq!([&b"keys \xFF\xFE"[..], b"keys de"].map(keys), [(0, 0), (0, 2)]);
    assert_eq!((keys(b"zone Asia/Tokyo"), zone()), ((0, 0), is("Asia/Tokyo")));
    // The settings file is too large, a pipe, a folder, and a link to itself.
    assert_eq!((choose(&format!("zone Asia/Kolkata\n{}", " ".repeat(10 << 20))), zone()), (0, is("Asia/Tokyo")));
    fs::remove_file(file).unwrap();
    assert_eq!((call!(133, c"/etc/axiom/settings".as_ptr(), 0o10644, 0), applies(), zone()), (0, 0, is("Asia/Tokyo")));
    fs::remove_file(file).unwrap();
    fs::create_dir(file).unwrap();
    assert_eq!((applies(), zone()), (0, is("Asia/Tokyo")));
    fs::remove_dir(file).unwrap();
    std::os::unix::fs::symlink("settings", file).unwrap();
    assert_eq!((applies(), zone()), (0, is("Asia/Tokyo")));
    fs::remove_file(file).unwrap();
    // The link: a folder with a file in it and a pipe aren't replaced, an ordinary file is. Without a choice a large one isn't used.
    fs::remove_file(local).unwrap();
    fs::create_dir(local).unwrap();
    fs::write(local.join("mine"), "mine").unwrap();
    assert_eq!((choose("zone Asia/Kolkata"), fs::read_to_string(local.join("mine")).unwrap()), (0, "mine".into()));
    fs::remove_dir_all(local).unwrap();
    assert_eq!((call!(133, c"/etc/localtime".as_ptr(), 0o10644, 0), applies(), fs::read_link(local).is_err()), (0, 0, true));
    fs::remove_file(local).unwrap();
    fs::remove_file(file).unwrap();
    // Whatever stands there, the kernel's clock goes by what programs find. A link may lead there by another one, or to a file of somebody's own.
    assert_eq!((call!(9, 0x7FFE_0000u64, 4096, 3, 0x32, -1i64, 0), call!(0xA00A)), (0x7FFE_0000, 0));
    let ahead = || { let a = applies(); std::thread::sleep(Duration::from_millis(30)); (a, unsafe { (0x7FFE_0020 as *const i64).read_volatile() } / -10_000_000) };
    let other = Path::new("/etc/other");
    let link = |to: &str| { let _ = fs::remove_file(local); std::os::unix::fs::symlink(to, local).unwrap(); };
    std::os::unix::fs::symlink(zones.join("Asia/Tokyo"), other).unwrap();
    for settings in ["", "zone Nowhere/Here"] {
        fs::write(file, settings).unwrap();
        link("/usr/share/zoneinfo/Asia/Tokyo");
        assert_eq!(ahead(), (0, 32400));
        link("/tmp/zone");
        assert_eq!(ahead(), (0, 19800), "a file of somebody's own");
        link("/etc/other");
        assert_eq!(ahead(), (0, 32400), "a link to a link");
        for nowhere in ["/tmp/nowhere", "/etc/localtime", "/etc/passwd", "/tmp"] { link("/usr/share/zoneinfo/Asia/Tokyo"); assert_eq!(ahead().1, 32400); link(nowhere); assert_eq!(ahead(), (0, 0), "{nowhere}"); }
        link("/usr/share/zoneinfo/Asia/Tokyo");
        assert_eq!(ahead().1, 32400);
        fs::remove_file(local).unwrap();
        assert_eq!(ahead(), (0, 0), "nothing there");
        fs::write(local, &real).unwrap();
        assert_eq!(ahead(), (0, 19800), "the file itself");
        fs::remove_file(local).unwrap();
    }
    fs::remove_file(other).unwrap();
    // A mistake is told once, however often somebody asks.
    fs::create_dir(local).unwrap();
    assert_eq!(choose("zone Asia/Kolkata"), 0);
    for _ in 0..200 { assert_eq!(applies(), 0); }
    fs::remove_dir(local).unwrap();
    fs::remove_file(file).unwrap();
    fs::write(local, &huge).unwrap();
    assert_eq!((applies(), fs::metadata(local).unwrap().len()), (0, huge.len() as u64));
    assert_eq!((choose("zone Asia/Kolkata"), zone()), (0, is("Asia/Kolkata")));
    for f in ["Out", "Round", "Huge", "Pipe", "Claims", "Text"] { fs::remove_file(zones.join(f)).unwrap(); }
    // A box for a file: every address in turn is the kernel's or nobody's, and all others are good. With good ones there is nobody here to ask.
    let mut answer = vec![0u8; 4096];
    let ask = [c"title".as_ptr() as u64, c"/home".as_ptr() as u64, c"name".as_ptr() as u64, c"txt".as_ptr() as u64, 1, 0];
    for at in [KERNEL, NOWHERE, (1 << 47) - 8] {
        for i in 0..4 { let mut bad = ask; bad[i] = at; assert_eq!(why(call!(0xA00D, 1, bad.as_ptr(), answer.as_mut_ptr(), 4096)), -14, "{i} {at:x}"); }
        assert_eq!((why(call!(0xA00D, 1, at, answer.as_mut_ptr(), 4096)), why(call!(0xA00D, 1, ask.as_ptr(), at, 4096))), (-14, -14), "{at:x}");
    }
    let mut odd = ask;
    odd[4] = 2;
    assert_eq!((why(call!(0xA00D, 1, ask.as_ptr(), answer.as_mut_ptr(), 4095)), why(call!(0xA00D, 2, ask.as_ptr(), answer.as_mut_ptr(), 4096)), why(call!(0xA00D, 0, odd.as_ptr(), answer.as_mut_ptr(), 4096)), why(call!(0xA00D, 1, ask.as_ptr(), answer.as_mut_ptr(), 4096))), (-34, -22, -22, -6));
    // What tells about window events takes nothing and gives nothing. Windows as large as they may be, until there is no memory
    // for another, and one that wants to grow by then.
    let f = call!(0xA00F);
    for at in [KERNEL, NOWHERE] { assert!(matches!(why(call!(0, f, at, 8)), -14 | -22)); }
    assert_eq!(call!(3, f), 0);
    let small = call!(0xA000, c"small".as_ptr(), 10, 10, 0, 0, 0);
    // Whose window it is, says only who made it, and only a program that is there can have it. Somebody who may not is told that first.
    let me = call!(39);
    assert_eq!((call!(0xA029, small, me), call!(0xA029, small, call!(110)), call!(0xA029, small, me)), (0, 0, 0));
    for n in [0, -1, -me, i32::MIN as i64, i32::MAX as i64] { assert_eq!((why(call!(0xA029, small, n)), why(call!(0xA029, small + 1000, n))), (-3, -9), "{n}"); }
    for w in [0, -1, i64::MIN, i64::MAX] { assert_eq!((why(call!(0xA029, w, me)), why(call!(0xA02A, w))), (-9, -9), "{w}"); }
    // To the front as often as it likes: it is moved once for each key or click.
    for _ in 0..1000 { assert_eq!(call!(0xA02A, small), 0); }
    assert_eq!(why(call!(0xA02A, small + 1000)), -9);
    // How large the screen is, and how large a window can be on it. Nothing else can be asked there.
    assert_eq!((call!(0xA008, 0), call!(0xA008, 1)), (1280 << 32 | 800, 1280 << 32 | 712));
    for n in [2, 1 << 32, -1, i64::MIN, i64::MAX] { assert_eq!(why(call!(0xA008, n)), -22, "{n}"); }
    let mut s = 0i32;
    let other = call!(57);
    if other == 0 { call!(231, !(why(call!(0xA029, small, call!(39))) == -9 && why(call!(0xA029, small, me)) == -9 && why(call!(0xA02A, small)) == -9) as i32); }
    // It has ended, and nobody has asked how yet. Its window is nobody's then.
    let mut about = [0u8; 128];
    assert_eq!(call!(247, 1, other, about.as_mut_ptr(), 4 | 0x100_0000, 0), 0);
    assert_eq!((why(call!(0xA029, small, other)), call!(61, other, &raw mut s, 0, 0), s, why(call!(0xA029, small, other))), (-3, other, 0, -3));
    // A message is read before anything is said about it, and has an end.
    let long = [vec![b'm'; 2 << 20], vec![0]].concat();
    for at in [KERNEL, NOWHERE] { assert_eq!((why(call!(0xA007, at, c"m".as_ptr())), why(call!(0xA007, c"m".as_ptr(), at))), (-14, -14)); }
    assert_eq!((why(call!(0xA007, long.as_ptr(), c"m".as_ptr())), why(call!(0xA007, c"m".as_ptr(), long.as_ptr())), why(call!(0xA007, c"m".as_ptr(), c"m".as_ptr()))), (-7, -7, -6));
    let mut large = vec![];
    let refused = loop { let w = call!(0xA000, c"large".as_ptr(), 4096, 4096, 0, 0, 0); if w < 0 { break why(w); } large.push(w); };
    assert_eq!((refused, why(call!(0xA009, small, 4096, 4096))), (-12, -12));
    for w in large { call!(0xA003, w); }
    assert_eq!((call!(0xA009, small, 4096, 4096), call!(0xA003, small)), (0, 0));
    // Everything a program had comes back when it is gone, however it was shared.
    let free = || { let t = fs::read_to_string("/proc/meminfo").unwrap(); t.lines().find_map(|l| l.strip_prefix("MemFree:")).unwrap().trim_end_matches("kB").trim().parse::<i64>().unwrap() };
    // Nearly all memory in use: programs may go down to 16 MB. Nothing can be copied then, but what is there can still be taken away. It may be a password.
    let much = vec![b'x'; 1 << 20];
    let taken = (free() - (20 << 10)) as u64 * 1024;
    let at = call!(9, 0, taken, 3, 0x22, -1i64, 0) as u64;
    for i in 0..taken / 4096 { unsafe { ((at + i * 4096) as *mut u8).write_volatile(1); } }
    assert_eq!((why(call!(0xA00B, much.as_ptr(), much.len())), call!(0xA00C, 0, 0, 0)), (-12, 16), "{} kB free", free());
    assert!(call!(0xA00B, 0, 0) > 0, "{} kB free", free());
    assert_eq!((call!(0xA00C, 0, 0, 0), call!(11, at, taken)), (0, 0));
    let round = || for _ in 0..4 { ends(&|| {
        for i in 0..150u64 {
            let f = memory(4 * 4096);
            let a = shared(f, 4 * 4096);
            for p in 0..4 { unsafe { *((a + p * 4096) as *mut u64) = i } }
            let d = call!(2, c"/programs".as_ptr(), 0o200000, 0);
            assert!(call!(217, d, a, 4096) > 0 && call!(3, d) == 0);
            (call!(10, a, 4096, 0), call!(28, a + 4096, 4096, 4), call!(11, a + 8192, 4096));
            let (x, y) = pair(1);
            call!(1, x, a + 12288, 4096);
            call!(1, y, a + 12288, 4096);
            // Locks of every kind, on a file that has a name and on one that is gone with the program.
            for f in [f, again()] { assert_eq!((call!(73, f, 1), call!(72, f, 6, [0, i, 1, 0].as_ptr()), call!(72, f, 37, [0, i, 1, 0].as_ptr())), (0, 0, 0)); }
            if i % 4 != 0 { continue; }
            // Files that are lost with the message they are in. Here the last trace of a socket is in the queue of
            // the one it is connected to, once when the program ends and once before.
            let (p, q) = pair(1);
            assert_eq!(pass(x, &[f, p, x]), 1);
            let (v, w) = pair(1);
            assert_eq!((pass(v, &[v, f, q]), call!(3, v), call!(3, w)), (1, 0, 0));
            // Internet sockets with bytes that nobody reads, one inside a message, and a connection nobody accepts.
            let ((v, w), (d, e), l) = (inet(0x801), inet(0x802), bound(1));
            (call!(1, v, a + 12288, 4096), call!(1, w, a + 12288, 4096), call!(1, d, a + 12288, 1000));
            let c = call!(41, 2, 0x801, 0);
            assert_eq!((pass(x, &[w, e]), call!(50, l, 1), call!(42, c, place(port(l)).as_ptr(), 16)), (1, 0, -1));
            for s in [v, w, d, e] { call!(3, s); }
            // The same in a connection that nobody accepts.
            let (l, c, at) = (call!(41, 1, 1, 0), call!(41, 1, 1, 0), *b"\x01\0\0nobody");
            assert_eq!((call!(49, l, at.as_ptr(), 9), call!(50, l, 1), call!(42, c, at.as_ptr(), 9)), (0, 0, 0));
            assert_eq!((pass(c, &[f, c, q]), call!(3, c), call!(3, l)), (1, 0, 0));
        }
        ends(&|| {});
    }); };
    round();
    (round(), free(), round()); // reading how much is free makes the files in /proc, and they stay
    // The kernel keeps the pages its small objects once needed, so a rare new peak costs one for good. A leak costs some every time.
    let mut lost = vec![];
    while lost.last() != Some(&0) {
        assert!(lost.len() < 5, "memory is lost every time, in kB: {lost:?}");
        let before = free();
        (round(), round());
        lost.push(before - free());
    }
    // Limits, and what a program makes until it has all of something.
    for at in [KERNEL, NOWHERE, u64::MAX - 8] { assert_eq!([why(call!(97, 7, at)), why(call!(160, 7, at)), why(call!(302, 0, 7, at, 0)), why(call!(302, 0, 7, 0, at))], [-14; 4]); }
    let programs = || fs::read_dir("/proc").unwrap().flatten().filter(|e| e.file_name().to_string_lossy().parse::<i32>().is_ok()).count();
    let before = programs();
    // A new program whose number can't be written anywhere is there all the same, and none stays that nobody can end.
    for at in [KERNEL, NOWHERE, 8] { let p = call!(56, 0x10_0000 | 17, 0, at, 0, 0); if p == 0 { call!(231, 0); } assert!(p < 0 || call!(61, p, 0, 0, 0) == p); }
    assert_eq!(programs(), before);
    extern "C" fn sleeps() -> ! { loop { unsafe { std::arch::asm!("syscall", inlateout("rax") 34i64 => _, out("rcx") _, out("r11") _) } } }
    // All memory that files may have.
    let fill = || { let (f, b) = (memory(0), vec![1u8; 1 << 20]); for n in [1 << 20, 4096] { while call!(1, f, b.as_ptr(), n) > 0 {} } f };
    // Threads until there are no more. Their stack in the kernel is the kernel's own memory, and with little of that left the count alone would come too late.
    for full in [false, true] { ends(&|| {
        let top = page() + 4096;
        unsafe { *(top as *mut usize) = sleeps as *const () as usize };
        if full { fill(); }
        let mut n = 0;
        let no = loop { let r = call!(56, 0x10F00, top, 0, 0, 0); if r < 0 { break why(r); } n += 1; assert!(n < 5000); };
        println!("threads until {no}: {n}");
        assert_eq!((no, why(call!(57))), if full { (-12, -12) } else { (-11, -11) });
    }); }
    // A limit below what is in use. A terminal that has no number may not stay either.
    ends(&|| {
        let terminals = || fs::read_dir("/dev/pts").unwrap().count();
        call!(436, 3, u32::MAX, 0);
        let before = terminals();
        for _ in 0..8 { call!(32, 0); }
        assert_eq!(call!(160, 7, [3u64, 20].as_ptr()), 0);
        for _ in 0..300 { assert_eq!(why(call!(2, c"/dev/ptmx".as_ptr(), 2)), -24); }
        assert_eq!(call!(160, 7, [20u64, 20].as_ptr()), 0);
        assert_eq!(terminals(), before);
    });
    // One long text, five thousand times.
    let long = std::ffi::CString::new(vec![b'x'; 1 << 19]).unwrap();
    let list: Vec<*const i8> = std::iter::repeat_n(long.as_ptr(), 5000).chain([std::ptr::null()]).collect();
    for (args, vars) in [(list.as_ptr(), std::ptr::null()), (std::ptr::null(), list.as_ptr())] { assert_eq!(why(call!(59, c"/bin/hello-linux".as_ptr(), args, vars)), -7); }
    // What an epoll watches is the kernel's memory too.
    ends(&|| {
        assert_eq!(call!(160, 7, [4096u64, 4096].as_ptr()), 0);
        let (lists, files): (Vec<i64>, Vec<i64>) = ((0..1000).map(|_| call!(291, 0)).collect(), (0..2000).map(|_| call!(290, 0, 0)).collect());
        fill();
        let no = lists.iter().flat_map(|l| files.iter().map(move |f| call!(233, *l, 1, *f, [1u32, 0, 0].as_ptr()))).find(|r| *r < 0);
        assert_eq!(no.map(why), Some(-12));
    });
    // Programs can take all but 16 MB. Everybody can still open files then. The rest goes when files with long paths are kept open, each path here has 75,000
    // letters, and whoever is told no has lost nothing by it.
    ends(&|| {
        let (kept, new) = (c"/tmp/attack-kept", c"/tmp/attack-new");
        fs::write("/tmp/attack-kept", "contents").unwrap();
        let at = *b"\x01\0\0attack-room";
        let (l, c) = (call!(41, 1, 1, 0), call!(41, 1, 1, 0));
        assert!(call!(49, l, at.as_ptr(), at.len()) == 0 && call!(50, l, 1) == 0 && call!(42, c, at.as_ptr(), at.len()) == 0);
        let name = std::ffi::CString::new("deep".repeat(63)).unwrap();
        call!(80, c"/tmp".as_ptr());
        for _ in 0..300 { assert!(call!(83, name.as_ptr(), 0o700) == 0 && call!(80, name.as_ptr()) == 0); }
        let f = fill();
        for _ in 0..100 { let folder = call!(2, c"/tmp".as_ptr(), 0); assert!(folder > 0 && call!(3, folder) == 0, "{}", why(folder)); }
        let first = call!(2, c".".as_ptr(), 0);
        let no = (0..1000).map(|_| call!(2, c".".as_ptr(), 0)).find(|r| *r < 0);
        assert_eq!(no.map(why), Some(-12));
        assert_eq!([why(call!(2, kept.as_ptr(), 0o1001, 0)), why(call!(2, new.as_ptr(), 0o101, 0o600)), why(call!(43, l, 0, 0))], [-12; 3]);
        assert!(first > f && call!(436, first, u32::MAX, 0) == 0 && call!(3, f) == 0);
        assert_eq!((fs::read("/tmp/attack-kept").unwrap(), call!(21, new.as_ptr(), 0) < 0, call!(43, l, 0, 0) > 0), (b"contents".to_vec(), true, true));
    });
    // Timers, and who sent a signal: where to read and where to write are the program's. What couldn't be told its number isn't left over.
    ends(&|| {
        let (event, off) = (|sig: u64, kind: u64, to: u64| [7u64, sig | kind << 32, to, 0, 0, 0, 0, 0], [0u64; 4]);
        let (mut id, all) = (-1i32, u64::MAX);
        for at in [KERNEL, NOWHERE, u64::MAX - 8] {
            assert_eq!([why(call!(222, 1, at, &raw mut id)), why(call!(222, 1, event(10, 0, 0).as_ptr(), at)), why(call!(222, 1, 0, at))], [-14; 3]);
            assert_eq!([why(call!(127, at, 8)), why(call!(128, at, 0, 0, 8)), why(call!(128, &raw const all, 0, at, 8)), why(call!(129, call!(39), 10, at)), why(call!(297, call!(39), call!(186), 10, at))], [-14; 5]);
        }
        assert_eq!((call!(222, 1, event(10, 0, 0).as_ptr(), &raw mut id), id), (0, 0));
        for at in [KERNEL, NOWHERE, u64::MAX - 8] { assert_eq!([why(call!(223, 0, 0, at, 0)), why(call!(223, 0, 0, off.as_ptr(), at)), why(call!(224, 0, at))], [-14; 3]); }
        for n in [1, 32, 1 << 31, u32::MAX as u64, u64::MAX] { assert_eq!([why(call!(223, n, 0, off.as_ptr(), 0)), why(call!(224, n, KERNEL)), why(call!(225, n)), why(call!(226, n))], [-22; 4]); }
        for sig in [65, u64::MAX, 1 << 31, 0] { assert_eq!(why(call!(222, 1, event(sig & u32::MAX as u64, 0, 0).as_ptr(), &raw mut id)), -22); }
        // A record that waits while it is taken away, by somebody whose place for it is nowhere.
        call!(14, 0, &raw const all, 0, 8);
        for at in [KERNEL, NOWHERE] { call!(62, call!(39), 10); assert_eq!((why(call!(128, &raw const all, at, off.as_ptr(), 8)), why(call!(128, &raw const all, 0, off.as_ptr(), 8))), (-14, -11)); }
        // As many as there may be. All ring all the time, and nobody listens; or for ever later.
        for n in 1..32 { assert_eq!((call!(222, [1, 2][n % 2], event(10 + n as u64 % 2 * 2, 0, 0).as_ptr(), &raw mut id), id), (0, n as i32)); }
        assert_eq!(why(call!(222, 1, event(10, 0, 0).as_ptr(), &raw mut id)), -11);
        for sig in [10, 12] { call!(13, sig, [1u64, 0, 0, 0].as_ptr(), 0, 8); }
        for kept in [all, 0] {
            call!(14, 2, &raw const kept, 0, 8);
            for n in 0..32 { assert_eq!(call!(223, n, 0, [0u64, 1, 0, 1].as_ptr(), 0), 0); }
            let end = std::time::Instant::now() + std::time::Duration::from_millis(100);
            while std::time::Instant::now() < end { for n in 0..32 { assert!(call!(224, n, [0u64; 4].as_mut_ptr()) == 0 && call!(225, n) >= 0); } }
        }
        for n in 0..32 { assert!(call!(223, n, n & 1, [i64::MAX as u64, 999_999_999, i64::MAX as u64, 999_999_999].as_ptr(), 0) == 0 && call!(224, n, [0u64; 4].as_mut_ptr()) == 0 && call!(226, n) == 0); }
        // Threads that end while a timer rings for them, and timers that go first.
        let kept = 1u64 << 9;
        call!(14, 0, &raw const kept, 0, 8);
        for n in 0..100 {
            let id = std::thread::spawn(move || {
                let mut id = -1i32;
                assert_eq!(call!(222, 1, event(10, 4, call!(186) as u64).as_ptr(), &raw mut id), 0);
                assert_eq!(call!(223, id, 0, [0u64, 1, 0, 1].as_ptr(), 0), 0);
                if n % 3 == 0 { call!(24); }
                if n % 3 == 1 { assert_eq!(call!(226, id), 0); }
                id
            }).join().unwrap();
            if n % 3 != 1 { assert!(call!(224, id, [0u64; 4].as_mut_ptr()) == 0 && call!(223, id, 0, [0u64, 1, 0, 1].as_ptr(), 0) == 0 && call!(226, id) == 0); }
        }
        // It ends with all of them ringing.
        for n in 0..32 { assert!(call!(222, n % 2, event(10, 0, 0).as_ptr(), &raw mut id) == 0 && call!(223, n, 0, [0u64, 1, 0, 1].as_ptr(), 0) == 0); }
    });
    // How much is free: where to look and where to write it are both the program's.
    let mut free = [0u64; 32];
    for at in [KERNEL, NOWHERE, u64::MAX - 8, 0] {
        assert!(call!(137, at, free.as_mut_ptr()) < 0);
        assert!(call!(137, c"/home".as_ptr(), at) < 0 && call!(138, 0, at) < 0);
    }
    assert!(call!(138, u64::MAX, free.as_mut_ptr()) < 0 && free == [0; 32]);
    // The kernel writes the time into one page. A file that may only be read takes that page's place.
    let (clock, before) = (0x7FFE_0000u64, vec![7u8; 4096]);
    fs::write("/tmp/clock", &before).unwrap();
    assert_eq!((call!(9, clock, 4096, 3, 0x32, -1i64, 0), call!(0xA00A)), (clock as i64, 0));
    let f = call!(2, c"/tmp/clock".as_ptr(), 0);
    assert_eq!(call!(9, clock, 4096, 1, 0x11, f, 0), clock as i64);
    unsafe { std::ptr::read_volatile(clock as *const u8) };
    // Written only while the program is at work, so sleeping would show nothing.
    let from = Instant::now();
    while from.elapsed() < Duration::from_millis(50) {}
    assert!(fs::read("/tmp/clock").unwrap() == before, "the time was written into a file that may only be read");
    println!("every attack was refused");
}

/// Takes memory until there is none.
#[test]
#[ignore = "runs inside AXIOM"]
fn eats() {
    if !Path::new("/axiom/winrun").exists() { return; }
    loop { let v = vec![1u8; 1 << 20]; std::hint::black_box(&v); std::mem::forget(v); }
}

/// A number's name goes to every call that takes a path. Following it looks at the program's table of files, so none of them may hold that then.
fn numbers_as_paths() {
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! ask { ($($a:expr),*) => {{ let r = unsafe { syscall($($a as i64),*) }; if r < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { r } }} }
    let home = std::env::current_dir().unwrap();
    let mut p = [0i32; 2];
    assert_eq!(ask!(22, p.as_mut_ptr()), 0);
    fs::write("/tmp/numbered", "text").unwrap();
    let all = [("file", ask!(2, c"/tmp/numbered".as_ptr(), 2)), ("folder", ask!(2, c"/tmp".as_ptr(), 0)), ("pipe", p[0] as i64), ("memory", ask!(319, c"m".as_ptr(), 0)), ("socket", ask!(41, 1, 1, 0)), ("closed", 900)];
    let times = [[1i64, 0]; 2];
    for (kind, n) in all { for dir in ["/proc/self/fd", "/dev/fd"] {
        let path = std::ffi::CString::new(format!("{dir}/{n}")).unwrap();
        let at = path.as_ptr();
        let mut place = [0u8; 4096];
        let name = |s: &[u8]| { let mut a = [0u8; 110]; a[0] = 1; a[2..2 + s.len()].copy_from_slice(s); a };
        let address = name(path.as_bytes());
        let s = ask!(41, 1, 1, 0);
        let mut said = vec![
            ask!(59, at, 0, 0), ask!(322, -100, at, 0, 0, 0), ask!(80, at), ask!(76, at, 4), ask!(90, at, 0o755), ask!(280, -100, at, times.as_ptr(), 0), ask!(137, at, place.as_mut_ptr()),
            ask!(4, at, place.as_mut_ptr()), ask!(6, at, place.as_mut_ptr()), ask!(21, at, 4), ask!(89, at, place.as_mut_ptr(), 4096), ask!(94, at, 0, 0), ask!(133, at, 0o010666, 0),
            ask!(49, s, address.as_ptr(), 110), ask!(42, s, address.as_ptr(), 110), ask!(83, at, 0o755), ask!(88, c"/tmp/numbered".as_ptr(), at), ask!(86, at, c"/tmp/linked".as_ptr()),
            ask!(82, at, c"/tmp/moved".as_ptr()), ask!(82, c"/tmp/numbered".as_ptr(), at), ask!(316, -100, at, -100, at, 2), ask!(84, at), ask!(87, at),
        ];
        // As what starts a script, also itself.
        for by in [path.to_str().unwrap(), "/tmp/script"] { fs::write("/tmp/script", format!("#!{by}\n")).unwrap(); ask!(90, c"/tmp/script".as_ptr(), 0o755); said.push(ask!(59, c"/tmp/script".as_ptr(), 0, 0)); }
        ask!(3, s);
        assert!(kind != "closed" || said.iter().enumerate().all(|(i, r)| *r < 0 || [12, 13, 15, 16].contains(&i)), "{kind} {dir} {said:?}");
        std::env::set_current_dir(&home).unwrap();
        for gone in ["/tmp/linked", "/tmp/moved"] { let _ = fs::remove_file(gone); }
        fs::write("/tmp/numbered", "text").unwrap();
        // Four of them make something, and `/proc` says yes to that. It is gone at the next look, so the number still leads nowhere.
        if kind == "closed" { assert_eq!(ask!(21, at, 0), -2, "{said:?}"); }
        // The number itself is as it was.
        if kind != "closed" { assert_eq!(ask!(5, n, place.as_mut_ptr()), 0, "{kind} {said:?}"); }
    } }
    // One that closes by itself when a program starts is still what is started.
    let f = ask!(2, c"/programs/hello-linux".as_ptr(), 0o2000000);
    assert!(f > 0, "{f}");
    let c = Command::new(format!("/proc/self/fd/{f}")).output().unwrap();
    assert!(c.status.success() && !c.stdout.is_empty(), "{c:?}");
    ask!(3, f);
    for (_, n) in all { ask!(3, n); }
    ask!(3, p[1]);
}
/// Memory that is short, too much of it, or shared with others. The rest of `attack`, by itself because it fills all memory more than once.
/// What a seal forbids happens in no other way either, also not by the kernel's hand, and numbers and threads are only a program's own.
fn seals_against_harm() {
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! ask { ($($a:expr),*) => {{ let r = unsafe { syscall($($a as i64),*) }; if r < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { r } }} }
    const KERNEL: u64 = 0xFFFF_FFFF_8000_0000;
    for at in [KERNEL, 1u64 << 60, (1 << 47) - 8, 8] { assert_eq!(ask!(319, at, 2), -14); }
    for bad in [4, 20, 24, 32, 1 << 31] { assert_eq!(ask!(319, c"m".as_ptr(), bad), -22); }
    // An ordinary file has none, also while it is shared.
    let f = ask!(2, c"/tmp/ordinary".as_ptr(), 0o102, 0o600);
    assert_eq!((ask!(77, f, 4096), ask!(9, 0, 4096, 3, 1, f, 0) > 0, ask!(72, f, 1034, 0), ask!(72, f, 1033, 2)), (0, true, -22, -22));
    let sealable = || { let f = ask!(319, c"m".as_ptr(), 2); assert_eq!((ask!(77, f, 8192), ask!(18, f, b"one".as_ptr(), 3, 0)), (0, 3)); f };
    let has = |f: i64| { let mut b = [0u8; 3]; assert_eq!(ask!(17, f, b.as_mut_ptr(), 3, 0), 3); b };
    let mut p = [0i32; 2];
    assert_eq!(ask!(22, p.as_mut_ptr()), 0);
    let zero = ask!(2, c"/dev/zero".as_ptr(), 0);
    // The kernel writes where a program may, and nowhere else: into a place that is only read, before and after it was in memory.
    let f = sealable();
    assert_eq!(ask!(72, f, 1033, 8), 0);
    for touched in [false, true] {
        let at = ask!(9, 0, 8192, 1, 1, f, 0);
        if touched { assert_eq!(unsafe { (at as *const u8).read_volatile() }, b'o'); }
        assert_eq!((ask!(0, zero, at, 100), ask!(22, at), ask!(4, c"/".as_ptr(), at), ask!(318, at, 16, 0)), (-14, -14, -14, -14));
        assert_eq!((ask!(10, at, 8192, 3), ask!(10, at, 8192, 7)), (-13, -13));
    }
    assert_eq!(&has(f), b"one");
    // Clearing behind the end makes a file longer first, and then it would be too late. Linux doesn't offer that for such memory.
    for mode in [0x10, 0x11, 3] { assert_eq!((ask!(285, f, mode, 4096, 12288), ask!(8, f, 0, 2)), (-1, 8192)); }
    // A read that waits, for a place that goes and is sealed meanwhile.
    let f = sealable();
    let (at, end) = (ask!(9, 0, 8192, 3, 1, f, 0), p[0]);
    let waits = std::thread::spawn(move || ask!(0, end, at, 3));
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!(ask!(72, f, 1033, 8), -16);
    assert_eq!((ask!(11, at, 8192), ask!(72, f, 1033, 8), ask!(9, at, 8192, 1, 0x11, f, 0)), (0, 0, at));
    assert_eq!(ask!(1, p[1], b"two".as_ptr(), 3), 3);
    assert_eq!((waits.join().unwrap(), &has(f)), (-14, b"one"));
    // Many places of one memory, and asking again and again.
    let f = sealable();
    let places: Vec<i64> = (0..20_000).map(|_| ask!(9, 0, 4096, 3, 1, f, 0)).take_while(|a| *a > 0).collect();
    for _ in 0..200 { assert_eq!(ask!(72, f, 1033, 8), -16); }
    for a in places { ask!(11, a, 4096); }
    assert_eq!(ask!(72, f, 1033, 8), 0);
    // Numbers that would be another one if they were cut down, or are written in another way. And another program's.
    for n in [format!("{}", (1u64 << 32) + f as u64), format!("0{f}"), format!("+{f}"), "-1".into(), "9".repeat(30), format!("{f}x")] {
        for dir in ["/proc/self/fd", "/dev/fd"] { let at = std::ffi::CString::new(format!("{dir}/{n}")).unwrap(); assert_eq!(ask!(2, at.as_ptr(), 0), -2, "{at:?}"); }
    }
    let at = std::ffi::CString::new(format!("/proc/1/fd/{f}")).unwrap();
    assert!(ask!(2, at.as_ptr(), 0) < 0);
    // One that has ended isn't in the list, also not in the round in which it ended.
    use std::os::unix::fs::MetadataExt;
    let links = || fs::metadata("/proc/self/task").unwrap().nlink();
    let few = links();
    // Threads have their turns in the order in which they were made, so the later one looks right after the end of the other.
    for _ in 0..50 { let first = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(2))); assert_eq!(std::thread::spawn(move || { first.join().unwrap(); links() }).join().unwrap(), few + 1); }
    // Threads: nothing can be written there, and thousands of looks while many come and go.
    let at = std::ffi::CString::new(format!("/proc/self/task/{}/comm", ask!(186))).unwrap();
    for how in [1, 2, 0o1001, 0o101] { assert_eq!(ask!(2, at.as_ptr(), how), -13); }
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let looks: Vec<_> = (0..4).map(|_| { let stop = stop.clone(); std::thread::spawn(move || { let mut n = 0u32; while !stop.load(std::sync::atomic::Ordering::SeqCst) {
        // A thread that ends meanwhile is an error for whoever looks, and nothing else.
        for e in fs::read_dir("/proc/self/task").unwrap().flatten() { for what in ["status", "stat"] { let _ = fs::read(e.path().join(what)); } n += 1; }
    } n }) }).collect();
    for _ in 0..20 { let all: Vec<_> = (0..100).map(|_| std::thread::Builder::new().stack_size(64 << 10).spawn(std::thread::yield_now).unwrap()).collect(); for t in all { t.join().unwrap(); } }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(looks.into_iter().map(|t| t.join().unwrap()).sum::<u32>() > 100);
    for f in [zero as i32, p[0], p[1]] { ask!(3, f); }
}
#[test]
#[ignore = "runs inside AXIOM"]
#[allow(unused_unsafe)]
fn attack_memory() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n $(, $a as u64)*) } } }
    // The answer, or the error below 0.
    macro_rules! ask { ($($a:expr),*) => {{ let r = call!($($a),*); if r < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { r } }} }
    const PAGE: u64 = 4096;
    let read = |at: u64| unsafe { (at as *const u8).read_volatile() };
    let memory = |what: &str| -> u64 { fs::read_to_string("/proc/meminfo").unwrap().lines().find_map(|l| l.strip_prefix(what)?.trim_end_matches("kB").trim().parse().ok()).unwrap() };
    for line in fs::read_to_string("/proc/self/maps").unwrap().lines() {
        let (range, rest) = line.split_once(' ').unwrap();
        let [from, to] = [0, 1].map(|n| u64::from_str_radix(range.split('-').nth(n).unwrap(), 16).unwrap());
        if rest.starts_with('r') && !line.ends_with("[stack]") { for at in (from..to).step_by(4096) { read(at); } }
    }
    let new = |len: u64| { let at = ask!(9, 0, len, 3, 0x22, -1i64, 0); assert!(at > 0, "{at}"); at as u64 };
    let (total, zero) = (memory("MemTotal:") << 10, call!(2, c"/dev/zero".as_ptr(), 0));
    // All the memory a program can get. Reading into it brings it in, or says that there is none. Writing to it would end this program.
    // Page tables stop at 24 MB and pages at 16, so what lies between goes to places that have their tables already.
    let fill = || {
        let (at, near) = (ask!(9, 0, total, 3, 0x4022, -1i64, 0) as u64, new(16 << 20));
        for a in (near..near + (16 << 20)).step_by(2 << 20) { assert_eq!(ask!(0, zero, a, 1), 1); }
        for (at, len) in [(at, total), (near, 16 << 20)] {
            let mut done = 0;
            for size in [1 << 20, PAGE] { while done + size <= len && ask!(0, zero, at + done, size) == size as i64 { done += size; } }
        }
        (at, near)
    };
    let empty = |(at, near): (u64, u64)| assert_eq!((ask!(11, at, total), ask!(11, near, 16 << 20)), (0, 0));

    // No memory to list a program's threads.
    // A list for a filter stays in the kernel's memory.
    let (goes, no) = (0x7FFF_0000_0000_0006u64, 22);
    let list = [1u64, &raw const goes as u64];
    assert_eq!(ask!(157, 38, 1, 0, 0, 0), 0);
    let full = fill();
    assert_eq!((ask!(317, 1, 0, list.as_ptr()), ask!(272, 0x400), ask!(436, 900, 901, 2), ask!(317, 1, 2, list.as_ptr())), (-12, -12, -12, -no));
    empty(full);
    assert_eq!((ask!(317, 1, 0, list.as_ptr()), ask!(272, 0x400), ask!(436, 900, 901, 2)), (0, 0, 0));
    let full = fill();
    let mut m = [0u8; 144];
    assert_eq!((ask!(4, c"/proc/self/task".as_ptr(), m.as_mut_ptr()), ask!(2, c"/proc/self/task".as_ptr(), 0)), (-12, -12));
    empty(full);
    assert_eq!(ask!(4, c"/proc/self/task".as_ptr(), m.as_mut_ptr()), 0);

    // Nor to list what it has open, when that is much: each number has a text as long as the file's whole path. Looking at anything else there costs none of it.
    let child = ask!(57);
    if child == 0 {
        for _ in 0..15 { let n = std::ffi::CString::new("d".repeat(250)).unwrap(); assert_eq!((ask!(83, n.as_ptr(), 0o755), ask!(80, n.as_ptr())), (0, 0)); }
        assert_eq!(ask!(160, 7, [4096u64, 4096].as_ptr()), 0);
        let f = ask!(2, c"file".as_ptr(), 0o102, 0o600);
        while ask!(32, f) < 4000 {}
        // Its pages are its maker's until it writes to them, and there will be none for that.
        for line in fs::read_to_string("/proc/self/maps").unwrap().lines().filter(|l| l.contains(" rw") && !l.ends_with("[stack]")) {
            let [from, to] = [0, 1].map(|n| u64::from_str_radix(line.split(' ').next().unwrap().split('-').nth(n).unwrap(), 16).unwrap());
            for at in (from..to).step_by(4096) { unsafe { (at as *mut u8).write_volatile(read(at)) }; }
        }
        let look = |p: &std::ffi::CStr| ask!(4, p.as_ptr(), [0u8; 144].as_mut_ptr());
        let full = fill();
        assert_eq!([c"/proc/self/fd", c"/proc/self/fd", c"/proc/self/fdinfo", c"/proc/self/status"].map(look), [-12, -12, -12, 0]);
        empty(full);
        assert_eq!([c"/proc/self/fd", c"/proc/self/fdinfo", c"/proc/self/fd/9"].map(look), [0; 3]);
        // Rooms take nothing of what there is not, and part nothing by halves.
        const ROOMS: i64 = 0x7000_0000;
        let full = fill();
        assert_eq!([ask!(272, 0x200), ask!(272, 0x1000_0000), ask!(272, 0x5000_0000), ask!(56, ROOMS | 17, 0, 0, 0, 0), ask!(56, 0x1000_0000 | 17, 0, 0, 0, 0)], [-12; 5]);
        assert!(fs::read_to_string("/proc/self/uid_map").unwrap().ends_with("4294967295\n"));
        empty(full);
        assert_eq!([ask!(272, 0x5000_0000), ask!(161, c"/proc/self/fdinfo".as_ptr())], [0, 0]);
        ask!(231, 0);
    }
    let mut s = 0i32;
    assert_eq!((ask!(61, child, &raw mut s, 0, 0), s), (child, 0));

    // Settings that there is no memory to read: nothing changes, and afterwards they are read.
    fs::write("/etc/axiom/settings", format!("zone Asia/Tokyo\n#{}", "x".repeat(60 << 10))).unwrap();
    let led = || fs::read_link("/etc/localtime").unwrap();
    let was = led();
    let full = fill();
    assert_eq!((ask!(0xA00E, 0), led()), (-12, was));
    empty(full);
    assert_eq!((ask!(0xA00E, 0), led()), (0, "/usr/share/zoneinfo/Asia/Tokyo".into()));
    fs::remove_file("/etc/axiom/settings").unwrap();

    // More than there is, in one piece, through every call that gives memory.
    let big = total + (1 << 30);
    let small = new(PAGE);
    let kept = ask!(9, 0, big, 0, 0x22, -1i64, 0);
    let end = call!(12, 0);
    assert_eq!([ask!(9, 0, big, 3, 0x22, -1i64, 0), ask!(9, 0, big, 3, 0x21, -1i64, 0), ask!(10, kept, big, 3), ask!(25, small, PAGE, big, 1, 0), call!(12, end as u64 + big) - end], [-12, -12, -12, -12, 0]);
    // Unless it was said once that not all of it will be used, or it could be written before: nothing new is asked for then.
    let said = ask!(9, 0, big, 0, 0x4022, -1i64, 0);
    let open = ask!(9, 0, big, 3, 0x4022, -1i64, 0);
    assert_eq!([ask!(10, said, big, 3), ask!(10, open, big, 1), ask!(10, open, big, 3), ask!(10, open + 4096, big - 8192, 0), ask!(10, open, big, 3)], [0; 5]);
    // What lies beside it keeps its own answer.
    assert_eq!((ask!(11, open, big), ask!(9, open, big, 0, 0x32, -1i64, 0), ask!(10, open, big, 3), ask!(11, open, big), ask!(11, said, big)), (0, open, -12, 0, 0));
    // Asked for in two pieces that fit, closed, and opened as one.
    let mid = total / 4 * 3 & !(PAGE - 1);
    let two = ask!(9, 0, 2 * mid, 0, 0x22, -1i64, 0);
    assert_eq!([ask!(9, two, mid, 3, 0x32, -1i64, 0) - two, ask!(9, two as u64 + mid, mid, 3, 0x32, -1i64, 0) - two - mid as i64, ask!(10, two, 2 * mid, 1), ask!(10, two, 2 * mid, 3), ask!(11, two, 2 * mid)], [0; 5]);
    // One page set aside says nothing about what is put after it.
    let two = ask!(9, 0, big + PAGE, 0, 0x4022, -1i64, 0);
    assert_eq!([ask!(9, two as u64 + PAGE, big, 0, 0x32, -1i64, 0) - two - PAGE as i64, ask!(10, two as u64 + PAGE, big, 3), ask!(11, two, big + PAGE)], [0, -12, 0]);
    // Only set aside, or in pieces that fit, it is allowed.
    let aside = ask!(9, 0, big, 3, 0x4022, -1i64, 0);
    let half = [0; 3].map(|_| ask!(9, 0, total / 2, 3, 0x22, -1i64, 0));
    assert!(kept > 0 && aside > 0 && half.iter().all(|h| *h > 0) && ask!(10, kept, PAGE, 3) == 0, "{kept} {aside} {half:?}");
    for (at, len) in [(kept, big), (aside, big), (half[0], total / 2), (half[1], total / 2), (half[2], total / 2)] { assert_eq!(ask!(11, at, len), 0); }

    // No room for an answer: said before anything is lost by it. 17 is the child's end, 12 a signal nobody takes.
    let gone = || { let p = call!(57); if p == 0 { call!(231, 3); } std::thread::sleep(Duration::from_millis(100)); p };
    let (child, room, which) = (gone(), new(PAGE), 1u64 << 11);
    assert_eq!((call!(14, 0, &raw const which, 0, 8), call!(234, call!(39), call!(186), 12)), (0, 0));
    let all = fill();
    let said = [ask!(61, child, room, 0, 0), ask!(61, child, 0, 0, room), ask!(247, 1, child, room, 4, 0), ask!(247, 1, child, 0, 4, room), ask!(128, &raw const which, room, 0, 8), ask!(318, room, 8, 0)];
    empty(all);
    assert_eq!(said, [-12; 6]);
    assert_eq!((ask!(61, child, room, 0, 0), unsafe { *(room as *const i32) }, ask!(128, &raw const which, room, 0, 8), unsafe { *(room as *const i32) }), (child, 3 << 8, 12, 12));
    // The same where there was room until this program started another: such a page has to be copied before it can be written.
    let (q, mut hold, mut id, stop) = (new(8 * PAGE), [0i32; 4], 0i32, [0u64; 4]);
    for n in 0..8 { call!(0, zero, q + n * PAGE, PAGE); }
    assert_eq!((call!(293, hold.as_mut_ptr(), 0o4000), call!(22, &raw mut hold[2]), call!(1, hold[1], c"abcdefgh".as_ptr(), 8), call!(222, 1, [0u64, 1 << 32, 0, 0, 0, 0, 0, 0].as_ptr(), &raw mut id)), (0, 0, 8, 0));
    let p = call!(57);
    if p == 0 { call!(3, hold[3]); let mut b = 0u8; call!(0, hold[2], &raw mut b, 1); call!(231, 0); }
    unsafe { ((q + 100) as *mut u8).write_volatile(1) };
    let (parts, later, limit, bit) = ([q, 4, q + PAGE, 4], [0u64, 0, 1000, 0], [77u64, 77], 1u64 << 40);
    let mut was = [[0u64; 4]; 4];
    let all = fill();
    let said = [ask!(19, hold[0], parts.as_ptr(), 2), ask!(223, id, 0, later.as_ptr(), q + 2 * PAGE), ask!(14, 0, &raw const bit, q + 3 * PAGE, 8), ask!(302, 0, 4, limit.as_ptr(), q + 4 * PAGE), ask!(38, 0, later.as_ptr(), q + 5 * PAGE)];
    call!(224, id, was[0].as_mut_ptr()); call!(14, 0, 0, was[1].as_mut_ptr(), 8); call!(302, 0, 4, 0, was[2].as_mut_ptr()); call!(36, 0, was[3].as_mut_ptr());
    empty(all);
    call!(38, 0, stop.as_ptr(), 0);
    assert_eq!((said, was[0], was[1][0] & bit, was[2][0] == 77, was[3]), ([4, -12, -12, -12, -12], [0; 4], 0, false, [0; 4]));
    let mut rest = [0u8; 8];
    assert_eq!((ask!(0, hold[0], rest.as_mut_ptr(), 8), &rest[..4]), (4, &b"efgh"[..]));
    for f in hold { call!(3, f); }
    assert_eq!((ask!(61, p, 0, 0, 0), call!(226, id), call!(14, 1, &raw const which, 0, 8)), (p, 0, 0));
    // At an address that isn't the program's the child is lost, as on Linux.
    let child = gone();
    assert_eq!((ask!(61, child, 8, 0, 0), ask!(61, child, 0, 0, 0)), (-14, -10));

    // No room for what a signal's handler is told. There is no way back, so the program ends, and is told why.
    let p = call!(57);
    if p == 0 {
        let stack = new(8 * PAGE);
        call!(131, [stack, 0, 8 * PAGE].as_ptr(), 0);
        call!(13, 10, [small, 0x0C00_0000, small, 0].as_ptr(), 0, 8);
        fill();
        call!(200, call!(186), 10);
        call!(231, 5);
    }
    let mut status = 0i32;
    assert_eq!((ask!(61, p, &raw mut status, 0, 0), status), (p, 9));

    // Rights hold for a page that was shared: against them nobody writes, whoever had it first.
    let end = |p: i64| { let mut s = 0i32; assert_eq!(ask!(61, p, &raw mut s, 0, 0), p); s };
    let write = |at: u64, v: u8| unsafe { (at as *mut u8).write_volatile(v) };
    write(small, 1);
    let p = call!(57);
    if p == 0 { write(small, 2); call!(10, small, PAGE, 1); write(small, 3); call!(231, 0); }
    assert_eq!((end(p), read(small)), (11, 1));

    // Written the moment there are two: the processor still knows the page as one that can be written.
    for n in 1..200 {
        write(small, n);
        let p = call!(57);
        if p != 0 { write(small, 0); }
        if p == 0 { call!(231, (read(small) != n) as i32); }
        assert_eq!(end(p), 0, "{n}");
    }

    // Pages far apart need a table each. A program that starts another with little memory left gets a no, not the kernel's own memory, and both a
    // no and a yes leave it able to write everywhere.
    const APART: u64 = 2 << 20;
    const MANY: u64 = 9000;
    let far = ask!(9, 0, MANY * APART, 3, 0x4022, -1i64, 0) as u64;
    for i in 0..MANY { write(far + i * APART, i as u8); }
    let mut said = [0; 2];
    // First with a little more left each time, from less than the tables take to more. One that is allowed to take the last page stops the kernel.
    let all = fill();
    for room in (12u64 << 20..28 << 20).step_by(128 << 10) {
        ask!(28, all.0, room, 4);
        let p = ask!(57);
        if p == 0 { call!(231, 0); }
        assert_eq!(p, -12, "{room}");
        let mut done = 0;
        while done < 28 << 20 && ask!(0, zero, all.0 + done, 1 << 17) == 1 << 17 { done += 1 << 17; }
    }
    empty(all);
    for full in [true, false] {
        let all = fill();
        // 16 MB are left for the kernel, and these on top.
        ask!(28, all.0, if full { 12 << 20 } else { 80 << 20 }, 4);
        for _ in 0..3 {
            let p = ask!(57);
            if p == 0 { for i in 0..MANY { if read(far + i * APART) != i as u8 { call!(231, 1); } } call!(231, 0); }
            if p > 0 { assert_eq!(end(p), 0); }
            said[full as usize] = p.min(0);
            for i in 0..MANY { let at = far + i * APART; assert_eq!(read(at), i as u8); write(at, i as u8); }
        }
        empty(all);
    }
    assert_eq!(said, [0, -12]);
    assert_eq!(ask!(11, far, MANY * APART), 0);

    // The clock that the kernel writes into a page goes on for both, and nothing else there passes between them.
    const CLOCK: u64 = 0x7FFE_0000;
    ask!(9, CLOCK, PAGE, 3, 0x32, -1i64, 0);
    assert_eq!(ask!(0xA00A), 0);
    let goes = || {
        let now = || unsafe { ((CLOCK + 8) as *const u32).read_volatile() };
        let (was, start) = (now(), Instant::now());
        while now() == was && start.elapsed() < Duration::from_secs(1) {}
        now() != was
    };
    write(CLOCK + 2000, 1);
    let p = call!(57);
    if p == 0 { let on = goes(); write(CLOCK + 2000, 2); call!(231, on as i32); }
    let on = goes();
    assert_eq!((on, end(p), read(CLOCK + 2000)), (true, 1 << 8, 1));

    // A page of a file that everybody may have, taken more often than can be counted: by programs that start others, and by one alone.
    let own = std::env::current_exe().unwrap();
    let there = fs::read(&own).unwrap();
    let f = ask!(2, std::ffi::CString::new(own.to_str().unwrap()).unwrap().as_ptr(), 0);
    let before = memory("MemFree:");
    let more = |n: u64| -> Vec<u64> { (0..n).map(|_| { let at = ask!(9, 0, PAGE, 1, 2, f, 0) as u64; assert_eq!(read(at), there[0]); at }).collect() };
    let mut all = more(2000);
    let mut hold = [0i32; 2];
    assert_eq!(call!(22, hold.as_mut_ptr()), 0);
    let kids: Vec<i64> = (0..18).map(|_| {
        let p = call!(57);
        if p == 0 { call!(3, hold[1]); let mut b = 0u8; call!(0, hold[0], &raw mut b, 1); call!(231, all.iter().any(|at| read(*at) != there[0]) as i32); }
        p
    }).collect();
    all.extend(more(500));
    call!(3, hold[1]);
    for p in kids { assert_eq!(end(p), 0); }
    for at in all { assert_eq!((read(at), ask!(11, at, PAGE)), (there[0], 0)); }
    call!(3, hold[0]);
    std::thread::sleep(Duration::from_millis(50));
    let lost = before as i64 - memory("MemFree:") as i64;
    assert!(lost < 1024, "{lost} KB lost");

    // What is mapped stays what it is while memory fills up and the kernel lets go of its own copies, and so does the file.
    let len = there.len() as u64;
    let same = |at: u64| there.iter().enumerate().all(|(i, b)| read(at + i as u64) == *b);
    let map = || ask!(9, 0, len, 1, 2, f, 0) as u64;
    let (whole, half) = (map(), map());
    assert!(same(whole));
    for i in (0..len).step_by(8192) { assert_eq!(read(half + i), there[i as usize]); }
    // What a program has of a file is in use, though the kernel has it too. More than the kernel's own part is counted wrongly otherwise. When the
    // loader has read all files, they are no part of free memory.
    const LARGE: u64 = 40 << 20;
    let g = ask!(2, c"/programs/large".as_ptr(), 0);
    let at = ask!(9, 0, LARGE, 1, 2, g, 0) as u64;
    let (sum, before) = (|| (0..LARGE).step_by(4096).map(|i| read(at + i + 1) as u64).sum::<u64>(), memory("MemFree:"));
    let was = sum();
    let taken = before - memory("MemFree:");
    assert!((LARGE >> 10..(LARGE >> 10) + 1024).contains(&taken) || taken < 1024 && fs::metadata("/programs/all-read").is_ok(), "{taken} KB");
    let all = fill();
    assert_eq!(sum(), was);
    assert!(same(whole));
    for i in (0..len).step_by(8192) { assert_eq!(read(half + i), there[i as usize]); }
    empty(all);
    assert!(same(half) && same(map()) && fs::read(&own).unwrap() == there);

    // A page that both had before the file changed stays the same for both.
    let name = "/programs/changes";
    let g = ask!(2, c"/programs/changes".as_ptr(), 0);
    let at = ask!(9, 0, 2 * PAGE, 1, 2, g, 0) as u64;
    let was = read(at);
    let p = call!(57);
    if p == 0 { std::thread::sleep(Duration::from_millis(100)); call!(231, (read(at) != was) as i32); }
    fs::write(name, [was ^ 1; 8192]).unwrap();
    assert_eq!((read(at), end(p), fs::read(name).unwrap()[0]), (was, 0, was ^ 1));
    println!("memory held");
}

/// The part of `attack` about rooms (46), in an AXIOM of its own: it takes long by itself.
#[test]
#[ignore = "runs inside AXIOM, started by a_hostile_program_cannot_leave_its_rooms"]
#[allow(unused_unsafe)]
fn attack_rooms() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n $(, $a as u64)*) } } }
    const KERNEL: u64 = 0xFFFF_FFFF_8000_0000;
    const NOWHERE: u64 = 1 << 60;
    let mut status = 0i32;
    // Rooms (46). What a child tells is the number of the first thing that worked and shouldn't have, or 0.
    let text = |s: &str| std::ffi::CString::new(s).unwrap();
    let mut room = |name: &str, f: &dyn Fn() -> Vec<bool>| {
        println!("trying: {name}");
        let p = call!(57);
        if p == 0 { let n = f().iter().position(|bad| *bad).map_or(0, |n| n as i32 + 1); call!(231, n.min(254)); }
        assert_eq!((call!(61, p, &raw mut status, 0, 0), status >> 8, status & 127), (p, 0, 0), "{name}");
    };
    const NEW: i64 = 0x1000_0000;
    let write = |at: &str, what: &str| { let f = call!(2, text(at).as_ptr(), 1); let r = if f < 0 { f } else { call!(1, f, what.as_ptr(), what.len()) }; call!(3, f); r };
    let map = || { write("/proc/self/setgroups", "deny"); write("/proc/self/uid_map", "0 0 1"); write("/proc/self/gid_map", "0 0 1"); };
    room("rights and maps", &|| {
        let mine = text("/proc/self/uid_map");
        let early = call!(2, mine.as_ptr(), 1);
        let mut bad = vec![call!(161, text("/proc/self/fdinfo").as_ptr()) == 0, call!(272, NEW) != 0];
        // A file opened outside belongs to the room outside, whose map is written.
        bad.extend([call!(1, early, "0 0 1".as_ptr(), 5) > 0, write("/proc/self/uid_map", "0 0 4294967295") > 0, write("/proc/self/uid_map", "0 0 1\n1 1 1") > 0, write(&format!("/proc/{}/uid_map", call!(110)), "0 0 1") > 0]);
        map();
        bad.extend([write("/proc/self/uid_map", "0 0 1") > 0, write("/proc/self/setgroups", "allow") > 0, call!(105, 5) == 0, call!(103, 0, 0, 0) >= 0, call!(0xA006, 0) >= 0, call!(56, NEW | 0x200, 0, 0, 0, 0) >= 0, call!(56, NEW | 0x1_0900, 0, 0, 0, 0) >= 0]);
        // Rights that were given up don't come back, also not in a child.
        let (head, none, all) = ([0x2008_0522u32, 0], [0u32; 6], [u32::MAX; 6]);
        bad.extend([call!(126, head.as_ptr(), none.as_ptr()) != 0, call!(126, head.as_ptr(), all.as_ptr()) == 0, call!(161, text("/proc/self/fdinfo").as_ptr()) == 0]);
        for at in [KERNEL, NOWHERE] { bad.extend([call!(125, at, 0) == 0, call!(126, head.as_ptr(), at) == 0]); }
        bad
    });
    room("rooms without end", &|| { let n = (0..200).take_while(|_| call!(272, NEW) == 0 && { map(); true }).count(); vec![n != 32] });
    // Ends of rooms come in any order, and many at once.
    room("many rooms", &|| { let made = (0..60).filter(|_| { let p = call!(56, NEW | 17, 0, 0, 0, 0); if p == 0 { call!(231, 0); } p > 0 }).count(); let mut n = 0; while call!(61, -1i64, 0, 0, 0) > 0 { n += 1; } vec![made != 60, n != 60] });
    room("an empty root", &|| {
        let (proc, held) = (call!(2, text("/proc").as_ptr(), 0x20_0000), text("etc/hostname"));
        call!(272, NEW); map();
        let mut bad = vec![call!(161, text("/tmp").as_ptr()) == 0, call!(161, text(&format!("/proc/{}/fdinfo", call!(110))).as_ptr()) == 0, call!(161, text("/proc/self/fdinfo").as_ptr()) != 0, call!(80, text("/").as_ptr()) != 0];
        let root = call!(2, text("/").as_ptr(), 0x20_0000);
        let up = text("../../etc/hostname");
        bad.extend([root < 0, call!(2, text("/etc/hostname").as_ptr(), 0) >= 0, call!(2, held.as_ptr(), 0) >= 0, call!(2, up.as_ptr(), 0) >= 0, call!(257, root, held.as_ptr(), 0) >= 0, call!(257, root, up.as_ptr(), 0) >= 0]);
        for p in ["self/cwd/etc/hostname", "self/root/etc/hostname", "self/exe", "self/fd/0/../../etc/hostname"] { bad.push(call!(257, proc, text(p).as_ptr(), 0) >= 0); }
        call!(81, root);
        bad.extend([call!(2, held.as_ptr(), 0) >= 0, call!(2, text("/new").as_ptr(), 0o101, 0o600) >= 0, call!(83, text("new").as_ptr(), 0o755) == 0, call!(88, text("/").as_ptr(), text("new").as_ptr()) == 0, call!(133, text("new").as_ptr(), 0o100600, 0) == 0, call!(91, root, 0o777) == 0]);
        bad.extend([call!(161, text("/").as_ptr()) == 0, call!(272, NEW) == 0, call!(56, NEW | 17, 0, 0, 0, 0) >= 0, call!(59, text("/bin/busybox").as_ptr(), 0, 0) == 0]);
        bad.extend((0xA000..0xA030).filter(|n| *n != 0xA00A).map(|n| call!(n, 0, 0, 0, 0, 0) >= 0));
        bad
    });
    const COUNTS: i64 = 0x2000_0000;
    // Every way to ask whether a program outside is there gets the answer for one that nobody has.
    room("names of programs outside", &|| {
        let out = call!(39);
        let p = call!(56, NEW | COUNTS | 17, 0, 0, 0, 0);
        if p == 0 {
            let why = |r: i64| if r < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { r };
            let ask = |n: i64| { let at = text(&format!("/proc/{n}")); let start = text(&format!("/tmp/attack-start-{n}")); std::fs::write(start.to_str().unwrap(), format!("#!/proc/{n}/cmdline\n")).unwrap(); call!(90, start.as_ptr(), 0o755);
                [why(call!(84, at.as_ptr())), why(call!(87, at.as_ptr())), why(call!(82, at.as_ptr(), text("/tmp/attack-x").as_ptr())), why(call!(83, at.as_ptr(), 0o755)), why(call!(88, text("/").as_ptr(), at.as_ptr())), why(call!(4, at.as_ptr(), KERNEL)), why(call!(59, start.as_ptr(), [0u64].as_ptr(), [0u64].as_ptr())), why(call!(62, n, 0))] };
            call!(231, (ask(out) != ask(99_999)) as i32);
        }
        let mut s = 0i32;
        vec![p <= 0, call!(61, p, &raw mut s, 0, 0) != p, s != 0]
    });
    let pipe = || { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); p };
    room("a room that ends in the middle of everything", &|| {
        let mut bad = Vec::new();
        for round in 0..12 {
            let (p, b) = (pipe(), 0u8);
            let one = call!(56, NEW | COUNTS | 17, 0, 0, 0, 0);
            if one == 0 {
                // Some start programs without end, some are rooms with more in them, some sleep and hear nothing, one has threads.
                for n in 0..24 {
                    if call!(57) != 0 { continue; }
                    if n % 4 == 1 { map(); if call!(56, COUNTS | 17, 0, 0, 0, 0) != 0 { call!(61, -1i64, 0, 0, 0); call!(231, 0); } }
                    if n == 2 { for _ in 0..4 { std::thread::spawn(|| loop { std::thread::yield_now(); }); } }
                    call!(1, p[1], &raw const b, 1);
                    loop { if n % 4 == 0 { if call!(57) == 0 { call!(231, 0); } call!(61, -1i64, 0, 1, 0); } else if n % 4 == 3 { call!(34); } else { call!(24); } }
                }
                let mut b = [0u8; 1];
                for _ in 0..24 - round { call!(0, p[0], b.as_mut_ptr(), 1); }
                // By itself, by a fault, or from outside.
                if round % 3 == 0 { call!(231, 0); }
                if round % 3 == 1 { unsafe { std::ptr::null_mut::<u8>().write_volatile(1); } }
                loop { call!(24); }
            }
            call!(3, p[1]);
            let mut b = [0u8; 64];
            if round % 3 == 2 { for _ in 0..50 { call!(24); } call!(62, one, 9); }
            let mut s = 0i32;
            bad.extend([call!(61, one, &raw mut s, 0, 0) != one, unsafe { std::ptr::read_volatile(&raw const s) } & 0xFF7F != [0, 11, 9][round as usize % 3]]);
            // Nobody has the other end any more, at the moment in which the end is told.
            call!(72, p[0], 4, 0o4000);
            loop { let n = call!(0, p[0], b.as_mut_ptr(), 64); if n <= 0 { bad.push(n != 0); break; } }
            call!(3, p[0]);
        }
        bad
    });
    room("whoever made it ends first", &|| {
        let (p, mut b) = (pipe(), [0u8; 1]);
        let gone = pipe();
        let maker = call!(57);
        if maker == 0 { let one = call!(56, NEW | COUNTS | 17, 0, 0, 0, 0); if one == 0 { call!(3, gone[1]); if call!(57) == 0 { loop { call!(24); } } call!(0, gone[0], [0u8; 1].as_mut_ptr(), 1); call!(231, 0); } call!(231, 0); }
        call!(3, p[1]); call!(3, gone[1]);
        vec![call!(61, maker, 0, 0, 0) != maker, call!(0, p[0], b.as_mut_ptr(), 1) != 0]
    });
    // Whatever number it says, it reaches nobody outside. This program and all others go on.
    room("every number", &|| {
        let one = call!(56, NEW | COUNTS | 17, 0, 0, 0, 0);
        if one == 0 {
            let hit = (2..3000i64).chain([i32::MAX as i64, i32::MIN as i64]).filter(|n| call!(62, *n, 9) == 0 || call!(200, *n, 9) == 0 || call!(62, -*n, 9) == 0 || call!(234, *n, *n, 9) == 0 || call!(302, *n, 7, 0, 0) == 0 || call!(109, *n, 0) == 0).count();
            call!(231, (hit != 0) as i32);
        }
        let mut s = 0i32;
        vec![call!(61, one, &raw mut s, 0, 0) != one, unsafe { std::ptr::read_volatile(&raw const s) } != 0]
    });
    // More than are kept: numbers of those that are gone are forgotten, and those of number 1 and of a group are not.
    room("many one after another", &|| {
        let one = call!(56, NEW | COUNTS | 17, 0, 0, 0, 0);
        if one == 0 {
            let leader = call!(57);
            if leader == 0 { call!(109, 0, 0); if call!(57) == 0 { loop { call!(34); } } call!(231, 0); }
            call!(61, leader, 0, 0, 0);
            let right = (0..3000).all(|n| { let p = call!(57); if p == 0 { call!(231, 0); } p == n + 4 && call!(61, p, 0, 0, 0) == p });
            // The group's leader has gone long ago.
            call!(231, !(right && call!(39) == 1 && call!(62, -leader, 0) == 0) as i32);
        }
        let mut s = 0i32;
        vec![call!(61, one, &raw mut s, 0, 0) != one, unsafe { std::ptr::read_volatile(&raw const s) } != 0]
    });
    room("a network of its own", &|| {
        const WIRES: i64 = 0x4000_0000;
        let far = |a: [u8; 4], port: u16| { let mut b = [0u8; 16]; b[0] = 2; b[2..4].copy_from_slice(&port.to_be_bytes()); b[4..8].copy_from_slice(&a); b };
        let bad_first = call!(272, WIRES) == 0;
        let post = call!(41, 2, 2, 0);
        call!(49, post, far([127, 0, 0, 1], 7100).as_ptr(), 16);
        call!(272, NEW | WIRES); map();
        let mut bad = vec![bad_first, call!(0xA007, 0, 0, 0, 0, 0) >= 0];
        // Everywhere, in every way, also from a port that is open outside.
        for a in [[127, 0, 0, 1], [10, 0, 2, 2], [10, 0, 2, 3], [10, 0, 2, 15], [0; 4], [8, 8, 8, 8]] {
            let s = call!(41, 2, 2, 0);
            bad.extend([call!(49, s, far([0; 4], 7100).as_ptr(), 16) != 0, call!(44, s, a.as_ptr(), 4, 0, far(a, 7100).as_ptr(), 16) >= 0, call!(42, s, far(a, 53).as_ptr(), 16) == 0, call!(1, s, a.as_ptr(), 4) >= 0, call!(42, call!(41, 2, 1, 0), far(a, 80).as_ptr(), 16) == 0]);
            call!(3, s);
        }
        let mut b = [0u8; 8];
        bad.push(call!(45, post, b.as_mut_ptr(), 8, 0x40, 0, 0) >= 0);
        // Rooms, ports and names without end: refused at some time or not, all of it goes with this program.
        for _ in 0..200 { bad.push(call!(272, WIRES) != 0); for k in [1u8, 2] { let s = call!(41, 1, k, 0); bad.push(s >= 0 && call!(49, s, [1u8, 0, 0, k].as_ptr(), 4) != 0); let s = call!(41, 2, k, 0); bad.push(s >= 0 && call!(49, s, far([0; 4], 80).as_ptr(), 16) != 0); } }
        bad
    });
    // Nobody else is in there now.
    assert!(!Path::new("/new").exists() && Path::new("/etc/hostname").exists() && fs::read_to_string("/proc/self/uid_map").unwrap().ends_with("4294967295\n"));
    println!("every room held");
}
#[test]
fn a_hostile_program_cannot_leave_its_rooms() {
    if !ready() { return; }
    let own = std::env::current_exe().unwrap();
    let t = inside("attack-rooms", "/programs/attack --ignored --exact attack_rooms --nocapture\n/programs/hello-linux\n", &[("/programs/attack", &own)]);
    has(&t, &["every room held", "Hello from a Linux program"]);
}

#[test]
fn a_hostile_program_cannot_reach_the_kernel() {
    if !ready() { return; }
    // Two damaged programs: one so large that it would cover the kernel once moved into place,
    // and one whose first instruction is nowhere.
    let program = |kind: u8, entry: u64, parts: &[(u64, u64)]| {
        let mut b = vec![0u8; 4096];
        b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        (b[16], b[18], b[20], b[32], b[52], b[54], b[56]) = (kind, 62, 1, 64, 64, 56, parts.len() as u8);
        b[24..32].copy_from_slice(&entry.to_le_bytes());
        for (i, (at, size)) in parts.iter().enumerate() {
            let p = 64 + i * 56;
            (b[p], b[p + 4]) = (1, 7);
            b[p + 16..p + 24].copy_from_slice(&at.to_le_bytes());
            b[p + 40..p + 48].copy_from_slice(&size.to_le_bytes());
        }
        b
    };
    let (wide, lost, zeros, large) = (temp("wide"), temp("lost"), temp("zeros"), pattern("large", 40));
    // Its first page ends in the middle of the file's. Behind that it has zeros, and it ends with the one it looks at: movzx edi, [0x400800]; exit_group.
    let mut z = program(2, 0x40_0078, &[(0x40_0000, 4096)]);
    z.truncate(0x78);
    z.extend([0x0F, 0xB6, 0x3D, 0x81, 7, 0, 0, 0xB8, 0xE7, 0, 0, 0, 0x0F, 5]);
    (z[68], z[96]) = (5, z.len() as u8);
    z.resize(8192, 0x55);
    fs::write(&zeros, z).unwrap();
    fs::write(&wide, program(3, 0x100, &[(0, 4096), (0x7000_0000_0000, 4096)])).unwrap();
    fs::write(&lost, program(2, 1 << 60, &[(0x40_0000, 4096)])).unwrap();
    // The last one says that the loader reads everything.
    let (own, pages) = (std::env::current_exe().unwrap(), Path::new(axiom_host::PAGES));
    let files: [(&str, &Path); 7] = [("/programs/zeros", &zeros), ("/programs/large", &large), ("/programs/wide", &wide), ("/programs/lost", &lost), ("/programs/changes", pages), ("/programs/attack", &own), ("/programs/all-read", pages)];
    let t = inside("attack", "/programs/zeros\necho zeros gave $?\n/programs/wide\necho wide gave $?\n/programs/lost\necho lost gave $?\n/programs/attack --ignored --exact attack --nocapture\n/programs/attack --ignored --exact attack_memory --nocapture\n/programs/hello-linux\n",
        &files[..files.len() - as_needed() as usize]);
    for f in [wide, lost, zeros, large] { let _ = fs::remove_file(f); }
    has(&t, &["zeros gave 0", "wide gave 126", "lost gave 126", "every attack was refused", "attack needed more memory than this computer has left and was closed. AXIOM and your other programs are fine.", "memory held", "Hello from a Linux program"]);
    assert!((1..5).contains(&t.matches("/etc/localtime is no file").count()), "a program can fill the log\n{t}");
}
/// A program that takes all memory is closed, and told so. It didn't touch what isn't its own.
#[test]
fn a_program_without_end_is_closed_with_the_reason() {
    if !ready() { return; }
    let t = inside("eats", "/programs/eats --ignored --exact eats\necho eats gave $?\n/programs/hello-linux\n", &[("/programs/eats", &std::env::current_exe().unwrap())]);
    has(&t, &["eats needed more memory than this computer has left and was closed. AXIOM and your other programs are fine.", "eats gave 137", "Hello from a Linux program"]);
    assert!(!t.contains("isn't its own"), "{t}");
}

/// The kernel does something wrong on purpose. A panic alone would prove nothing: most of these end in one anyway, later and elsewhere.
#[test]
fn the_kernel_limits_itself() {
    if !ready() { return; }
    const DAMAGED: &str = "the heap's list of free pieces is damaged (size 64)";
    let all = [("code", ""), ("constants", ""), ("calls", ""), ("last", ""), ("twice16", "freed twice (size 16)"), ("twice64", "freed twice (size 64)"), ("twice-large", "freed twice (size 8192)"), ("page-twice", "a page was given back twice"), ("page-shared", "a free page was shared"),
        ("first", DAMAGED), ("first-bit", DAMAGED), ("second", DAMAGED), ("second-bit", DAMAGED), ("copied", DAMAGED), ("forged", DAMAGED)];
    let one = |(how, wanted): (&str, &str)| {
        let (t, _) = changed_run(&format!("hurt-{how}"), "", &[], &[], &["-fw_cfg", &format!("name=opt/axiom/hurt,string={how}")], false, ("turning off: ACPI", 1));
        let right = if wanted.is_empty() {
            // Written there, and refused for that: 0x2 would mean that nothing is there.
            let at = t.split_once("hurt: writes to ").and_then(|(_, r)| r.split_once(", the same byte true, the usual memory and not to run true\n")).map_or("nowhere", |(at, _)| at);
            at.starts_with("0xffff8000") && t.lines().any(|l| l.starts_with("trap 14 err 0x3 at ") && l.contains(&format!(" addr {at} ")))
        } else { t.lines().zip(t.lines().skip(1)).any(|(a, b)| a.starts_with("[axiom] KERNEL PANIC: ") && b == wanted) };
        (!right || t.contains("nothing stopped it")).then(|| format!("{how}: {}", t.lines().skip_while(|l| !l.contains("kernel ready")).skip(1).take(5).collect::<Vec<_>>().join("\n    ")))
    };
    let wrong: Vec<String> = std::thread::scope(|s| {
        let all = [0, 1, 2].map(|n| s.spawn(move || all.iter().skip(n).step_by(3).filter_map(|c| one(*c)).collect::<Vec<_>>()));
        all.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// QEMU's newest processor can keep the kernel's tables to itself, and one with only what AXIOM insists on can't.
#[test]
fn any_processor_will_do() {
    if !ready() { return; }
    for (name, change, on, wanted) in [("newest", [("kvm", "tcg"), ("host", "max")], true, "tables: (true, [11, 11, 11, 11])"),
        ("oldest", [("max", "qemu64,+smep"), ("host", "qemu64,+smep")], false, "tables: (false, [0, 0, 0, 0])")] {
        let (t, _) = changed_run(name, "/programs/facts --ignored --exact tables --nocapture\n", &[("/programs/facts", &std::env::current_exe().unwrap())], &change, &[], false, ("script finished", 1));
        has(&t, &[wanted, "script finished with 0"]);
        let cr4 = t.split_once(" cr4 0x").and_then(|(_, r)| u64::from_str_radix(r.split_whitespace().next()?, 16).ok()).unwrap();
        assert_eq!(cr4 & 1 << 11 != 0, on, "{name}\n{t}");
    }
}

#[test]
fn a_kernel_fault_names_its_function() {
    if !ready() { return; }
    let (disk, on, out) = (temp("crash.img"), temp("crash.on"), temp("crash.txt"));
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&on, "1").unwrap();
    let c = axiom_host::scripted(&disk, &on, None).unwrap().arg("-fw_cfg").arg(format!("name=opt/axiom/crash,file={}", axiom_host::plain(&on))).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "crashing on purpose", limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, on, out] { let _ = fs::remove_file(f); }
    let names = axiom_host::symbol::explain(&t);
    let first = names.lines().next().unwrap_or("");
    assert!(first.contains(" kernel::crash_on_purpose + ") && names.contains(" kernel::arch::trap + ") && names.contains(" kernel::start + "), "{names}\n--- AXIOM printed ---\n{t}");
    // What `cargo run` says when a window's log ends like this.
    let said = axiom_host::symbol::last_words(&t, true).unwrap();
    assert!(said.starts_with("AXIOM stopped because of a fault in its kernel. What it said is in target/axiom-last.log.\nThe kernel stopped at ") && said.ends_with(&names), "{said}");
    assert!(!axiom_host::symbol::last_words(&t, false).unwrap().contains("kernel::"));
    assert_eq!(axiom_host::symbol::last_words("[trace] cat(5) 2(\"/tmp/[axiom] KERNEL PANIC: no\", 0x0, 0x0, 0x0) = -2\n", true), None);
}

/// The disk's file is looked at from here: AXIOM reading back its own writes wouldn't notice a
/// mistake made the same way both times. `blk::self_check` is AXIOM's side of this.
#[test]
fn a_second_disk_keeps_what_is_written() {
    if !ready() { return; }
    const N: u64 = 4099; // sectors: a little over 2 MB, and an odd number
    let words = |from: u64, count: u64, key: u64| (from * 64..(from + count) * 64).flat_map(move |w| (w ^ key).to_le_bytes()).collect::<Vec<u8>>();
    let (theirs, ours) = (0x4158_494F_4D00_0000, 0x5445_5354_0000_0000);
    let (disk, data, on, out) = (temp("disks.img"), temp("second.img"), temp("disks.on"), temp("disks.txt"));
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&on, "1").unwrap();
    let mut want = words(0, N, ours);
    fs::write(&data, &want).unwrap();
    let start = |what: &str| {
        let c = axiom_host::computer_with(&disk, Some(&data)).unwrap().args(["-display", "none", "-monitor", "none", "-no-reboot", "-fw_cfg"]).arg(format!("name=opt/axiom/disktest,file={}", axiom_host::plain(&on)))
            .arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
        finish(c, what, limit(), &out);
        String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "")
    };
    let first = start("writing to a second disk");
    let sum = want[3 * 512..604 * 512].iter().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01B3));
    has(&first, &["disk 0 reads", "disk 1: 2 MB", &format!("disk 1 sum {sum:016x}, error 0"), "disk refusals: start-up 30, past the end 22, wrapped 22, odd length 22, missing 19", "disk 1 written: error 0"]);
    for (from, count) in [(N / 2, 299), (N - 1, 1)] { let at = from as usize * 512; want[at..at + count as usize * 512].copy_from_slice(&words(from, count, theirs)); }
    let got = fs::read(&data).unwrap();
    assert_eq!(got.len(), want.len());
    let wrong: Vec<usize> = (0..N as usize).filter(|s| got[s * 512..][..512] != want[s * 512..][..512]).collect();
    assert!(wrong.is_empty(), "these sectors aren't what they should be: {wrong:?}\n--- AXIOM printed ---\n{first}");
    has(&start("reading the second disk again"), &["disk 1 remembered"]);
    for f in [disk, data, on, out] { let _ = fs::remove_file(f); }
}

/// Not a test of its own: the next test runs this inside AXIOM.
#[test]
#[ignore = "runs inside AXIOM, started by what_a_program_misses_is_written_down"]
fn ask() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    // Watching folders twice, which AXIOM knows and refuses, and a call no system has.
    for n in [253, 253, 9999] { assert!(unsafe { syscall(n, 1u64) } < 0); }
    // Advice about how a file will be read, which AXIOM says yes to and does nothing with.
    for _ in 0..2 { assert_eq!(unsafe { syscall(221, 1u64, 0u64, 0u64, 0u64) }, 0); }
}
#[test]
fn what_a_program_misses_is_written_down() {
    if !ready() { return; }
    let t = inside("ask", "/programs/ask --ignored --exact ask\n", &[("/programs/ask", &std::env::current_exe().unwrap())]);
    has(&t, &["ask asked for unknown system call 9999", "ask was refused system call 253\n", "ask was told yes to system call 221, which does nothing\n", "script finished with 0"]);
    for once in ["was refused system call 253", "told yes to system call 221,"] { assert_eq!(t.matches(once).count(), 1); }
    let all = fs::read_to_string(Path::new(axiom_host::ROOT).join("target/axiom-missing.txt")).unwrap();
    has(&all, &["253 inotify_init", "Linux system calls AXIOM says yes to without doing them", "221 fadvise64", "asked by: ask"]);
}

/// Not a test of its own: the next test runs this inside AXIOM, once traced and once not.
#[test]
#[ignore = "runs inside AXIOM, started by calls_can_be_traced"]
fn traced() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { syscall($n $(, $a as u64)*) } } }
    assert_eq!(call!(2, c"/tmp/not\nthere".as_ptr(), 0, 0, 0), -1);
    assert_eq!(call!(257, -100i64, format!("/{}\0", "long".repeat(50)).as_ptr(), 0, 0), -1);
    let p = call!(57);
    if p == 0 { call!(21, c"/tmp/from-the-child".as_ptr(), 0, 0, 0); call!(60, 5, 0, 0, 0); }
    call!(61, p, 0, 0, 0);
    // A call that its own filter answers is shown too.
    let p = call!(57);
    if p == 0 { let l = [0x20u64, 0x15 | 1 << 24 | 110 << 32, 6 | 0x5_0009 << 32, 6 | 0x7FFF_0000 << 32]; let d = [4u64, l.as_ptr() as u64]; call!(157, 38, 1, 0, 0, 0); call!(317, 1, 0, d.as_ptr()); call!(110, 0, 0, 0, 0);
        // And one after which there is no answer.
        let l = [l[0], l[1], 6 | 0x8000_0000 << 32, l[3]]; let d = [4u64, l.as_ptr() as u64]; call!(317, 1, 0, d.as_ptr()); call!(110, 1, 0, 0, 0); }
    call!(61, p, 0, 0, 0);
    // Paths that aren't there to be read: in the kernel, nowhere, off the end of memory, and longer than any may be.
    let m = call!(9, 0, 8192, 3, 0x22, -1i64, 0);
    assert_eq!(call!(11, m + 4096, 4096), 0);
    unsafe { std::ptr::write_bytes(m as *mut u8, b'x', 4096) };
    let endless = vec![b'x'; 3 << 20];
    for at in [0xFFFF_FFFF_8000_0000, 1 << 60, m as u64, endless.as_ptr() as u64] { assert_eq!(call!(2, at, 77, 0, 0), -1); }
    println!("traced and still here");
}
#[test]
fn calls_can_be_traced() {
    if !ready() { return; }
    let run = "/programs/traced --ignored --exact traced --nocapture\n";
    let t = inside("traced", &format!("{run}echo now traced\nexport AXIOM_TRACE=calls\n{run}/programs/hello-windows.exe\nexport AXIOM_TRACE=no\necho no longer\n/programs/hello-linux\n"), &[("/programs/traced", &std::env::current_exe().unwrap())]);
    let (before, rest) = t.split_once("now traced\n").unwrap();
    let (during, after) = rest.split_once("no longer\n").unwrap();
    has(before, &["traced and still here"]);
    has(during, &["traced and still here", " 110(0x1, 0x0, 0x0, 0x0) = ?\n", ") 2(\"/tmp/not?there\", 0x0, 0x0, 0x0) = -2\n", &format!("(0xffffffffffffff9c, \"/{}\", 0x0, 0x0) = -2\n", &"long".repeat(50)[..79]),
        "\"/tmp/from-the-child\", 0x0, 0x0, 0x0) = -2\n", " 60(0x5, 0x0, 0x0, 0x0) = ?\n", " 110(0x0, 0x0, 0x0, 0x0) = -9\n", " 2(0xffffffff80000000, 0x4d, 0x0, 0x0) = -14\n", " 2(0x1000000000000000, 0x4d, 0x0, 0x0) = -14\n",
        "[trace] hello-windows.exe(", "Hello from a Windows program!"]);
    // The two that can't be told by their address.
    assert_eq!(during.lines().filter(|l| l.contains(", 0x4d, 0x0, 0x0) = -") && !l.contains('"')).count(), 4, "{during}");
    has(after, &["Hello from a Linux program!", "script finished with 0"]);
    assert!(!before.contains("[trace]") && !after.contains("[trace]"), "{t}");
}

/// Uses the desktop with the mouse: opens a Windows program, draws in it, turns AXIOM off.
/// AXIOM's desktop with only the built-in programs, so that everything is where a test expects it.
/// Without a save disk a message about that would cover the windows the tests click.
struct Desk { c: Child, r: Remote, out: PathBuf, files: Vec<PathBuf> }
fn desk(name: &str, data: &Path) -> Desk { desk_with(name, data, &[]) }
fn desk_with(name: &str, data: &Path, extra: &[(&str, &[u8])]) -> Desk { let mut d = desk_starting(name, Some(data), extra, &["-no-reboot"]); d.appears(1); d }
/// The same with other arguments for the virtual computer, and without waiting for the desktop.
fn desk_starting(name: &str, data: Option<&Path>, extra: &[(&str, &[u8])], more: &[&str]) -> Desk { desk_on(axiom_host::Net::Closed, name, data, extra, more) }
/// The same on another network.
fn desk_on(net: axiom_host::Net, name: &str, data: Option<&Path>, extra: &[(&str, &[u8])], more: &[&str]) -> Desk { desk_driven(Some("yes"), net, name, data, extra, more) }
/// The same with another word in the setting that lets AXIOM be asked, or without that setting. `lose 3`: the kernel loses the third press.
fn desk_driven(how: Option<&str>, net: axiom_host::Net, name: &str, data: Option<&Path>, extra: &[(&str, &[u8])], more: &[&str]) -> Desk {
    let disk = temp(&format!("{name}.img"));
    let mut files = axiom_host::image::Files::new();
    axiom_host::image::add_tree(&mut files, Path::new(axiom_host::SYSTEM), "").unwrap();
    for (at, b) in extra { files.insert(at.to_string(), b.to_vec()); }
    axiom_host::image::add_zones(&mut files).unwrap();
    axiom_host::image::add_libraries(&mut files);
    fs::write(&disk, axiom_host::image::build(&files).unwrap()).unwrap();
    let mut d = desk_of(axiom_host::computer_on(net, &disk, data).unwrap(), how, name, more);
    d.files.push(disk);
    d
}
/// The desktop of any computer with AXIOM in it.
fn desk_of(mut c: Command, how: Option<&str>, name: &str, more: &[&str]) -> Desk {
    let (sock, shot, out) = (temp(&format!("{name}.sock")), temp(&format!("{name}.ppm")), temp(&format!("{name}.txt")));
    c.args(["-display", "none", "-monitor", "none"]).args(more).arg("-serial").arg(format!("file:{}", out.display())).arg("-qmp").arg(format!("unix:{},server=on,wait=off", sock.display())).stdin(Stdio::null());
    let line = axiom_host::line::give(&mut c, &temp(&format!("{name}.line")), how).unwrap();
    let c = c.spawn().unwrap();
    let end = Instant::now() + limit();
    let to = loop { if let Ok(s) = UnixStream::connect(&sock) { break s; } assert!(Instant::now() < end); std::thread::sleep(Duration::from_millis(30)); };
    let r = Remote::new(to, shot.clone(), end, Some(line.line(limit()).expect("QEMU doesn't open the second line")));
    Desk { c, r, out: out.clone(), files: vec![sock, shot, out] }
}
impl Desk {
    /// Waits for the desktop of this start, counted from 1.
    fn appears(&mut self, start: usize) {
        self.said("kernel ready", start);
        // The blue menu button in the corner.
        while self.r.colour(14, 776)[2] < 200 { self.r.wait("the desktop"); }
        self.r.begun();
    }
    /// Clicks a line of the menu, counted from the bottom: 0 turns off, 1 restarts, and the others have names.
    fn menu(&mut self, line: u32) {
        self.r.click(58, 776, 1);
        if let Some(w) = self.r.windows() { assert!(w.iter().any(|w| w.starts_with("menu ") || w.starts_with("no: ")), "the menu didn't open\n{}", self.r.state()); }
        if line > 1 { self.r.click(75, 720 - 32 * line, 1); } else { self.r.last_click(75, 720 - 32 * line); }
    }
    /// With the button in the window's title.
    fn put_away(&mut self, title: &str) {
        let n: Vec<u32> = self.r.until_window(title).split(' ').filter_map(|n| n.parse().ok()).collect();
        self.r.click(n[1] + n[3] - 50, n[2] - 17, 1);
        assert!(self.r.until_window(title).contains(" hidden "), "{title} wasn't put away\n{}", self.r.state());
    }
    /// Opens Terminal and types a line in it.
    fn terminal(&mut self, keys: &str) {
        self.menu(TERMINAL);
        self.r.until_waits();
        self.keys(keys);
        self.keys("ret");
    }
    /// Presses keys, which have QEMU's names: `a`, `shift+a`, `ctrl+alt+t`.
    fn keys(&mut self, keys: &str) {
        for k in keys.split(' ') { self.r.stroke(k); }
        self.r.typed(keys);
    }
    fn press(&mut self, k: &str, down: bool) { self.r.key(k, down); }
    /// Holds Shift from the moment the loader asks at the first start. QEMU says only once that a key is down, so earlier is too early, and
    /// pressing it again and again holds up the firmware for many seconds.
    fn hold_shift(&mut self) {
        self.said("Hold Shift", 1);
        self.r.loads();
        self.press("shift", true);
        self.said("[axiom] safe start: no network", 1);
        self.press("shift", false);
    }
    /// Presses Escape until the loader's menu is there. Not before the loader asks: the firmware has a use for that key too.
    fn choices(&mut self, start: usize) {
        self.said("Hold Shift for a safe start, or press Escape for choices.", start);
        self.r.loads();
        while !self.log().rsplit("Hold Shift").next().unwrap().contains("> Start AXIOM") { assert!(Instant::now() < self.r.end, "it doesn't listen to Escape\n{}", self.log()); self.keys("esc"); }
    }
    fn log(&self) -> String { fs::read_to_string(&self.out).unwrap_or_default().replace('\r', "") }
    /// Waits until the kernel has said something this many times. Questions and messages are in its log.
    fn said(&mut self, what: &str, times: usize) {
        while self.log().matches(what).count() < times { assert!(Instant::now() < self.r.end, "never said {times} times: {what}\n{}", self.log()); self.r.wait(what); }
    }
    /// Says what the kernel said until then.
    fn off(mut self, what: &str) -> String {
        let end = Instant::now() + limit();
        while self.c.try_wait().unwrap().is_none() && Instant::now() < end { std::thread::sleep(Duration::from_millis(20)); }
        if self.c.try_wait().unwrap().is_none() {
            // What is on the screen says more than the log.
            self.r.end = Instant::now() + limit();
            self.r.picture();
            ended(&mut self.c, Duration::ZERO);
            let to = temp("stuck.ppm");
            let _ = fs::copy(&self.r.shot, &to);
            panic!("AXIOM didn't finish: {what} (the screen is in {})\n{}", to.display(), self.log());
        }
        let t = fs::read_to_string(&self.out).unwrap_or_default();
        assert!(!t.contains("panic") && !t.contains("crash"), "{t}");
        t
    }
}
/// Lines of the menu. The programs that every disk here has are below them.
const TERMINAL: u32 = 13;
const FILES: u32 = 11;
const NOTES: u32 = 10;
const MONITOR: u32 = 9;
const SETTINGS: u32 = 8;
/// An app under `/apps` as the workshop lays it out, made of a program of ours, so that these tests need nobody else's. Its icon has one colour.
fn stand_in(id: &str, name: &str, more: &str, icon: Option<u32>, program: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut all = vec![(format!("/apps/{id}/App"), format!("name {name}\nversion 1\nstart /apps/{id}/1/it\n{more}").into_bytes()), (format!("/apps/{id}/1/it"), program.to_vec())];
    if let Some(c) = icon { all.push((format!("/apps/{id}/Icon"), c.to_le_bytes().repeat(24 * 24))); }
    all
}
fn lent(all: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> { all.iter().map(|(n, b)| (&n[..], &b[..])).collect() }
impl Desk {
    /// Opens the menu, says how many lines it has, and leaves it open.
    fn lines(&mut self) -> u32 {
        self.r.click(58, 776, 1);
        let all = self.r.windows().expect("AXIOM can't be asked");
        let menu: Vec<u32> = all.iter().find_map(|w| w.strip_prefix("menu ")).unwrap_or_else(|| panic!("the menu didn't open\n{all:?}")).split(' ').map(|n| n.parse().unwrap()).collect();
        (menu[3] - 20) / 32
    }
}
/// What is on the left of a line of the menu, counted as in `Desk::menu`.
const fn beside(line: u32) -> (usize, usize) { (24, 718 - 32 * line as usize) }
/// Apps are above Terminal, in the order of their names, with their icons, and a click opens them without a Terminal.
#[test]
fn apps_are_in_the_menu() {
    if !ready() { return; }
    let data = save_disk("appmenu", 32 << 10);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let all = [stand_in("first", "With an icon", "", Some(0xFFFF_8000), &hello), stand_in("second", "another", "person yes\n", None, &hello), stand_in("third", "Zero", "", Some(0xFFFF_8000), b"#!/axiom/shell\necho It has lost its file.\nexit 3\n")].concat();
    let mut d = desk_with("appmenu", &data, &lent(&all));
    assert_eq!(d.lines(), TERMINAL + 1 + 3);
    let at = |d: &mut Desk, line: u32| { let (x, y) = beside(line); d.r.colour(x, y) };
    let seen = [at(&mut d, TERMINAL + 1), at(&mut d, TERMINAL + 2), at(&mut d, TERMINAL + 3)];
    assert!(seen[0] == [0xFF, 0x80, 0] && seen[1] == [0xFF, 0x80, 0] && seen[2] != [0xFF, 0x80, 0], "{seen:x?}");
    keep_picture(&mut d, "appmenu");
    // A click beside the menu closes it.
    d.r.click(900, 300, 1);
    for line in [TERMINAL + 2, TERMINAL + 3] {
        d.menu(line);
        d.r.until_window("Hello");
        let all = d.r.windows().unwrap();
        assert!(!all.iter().any(|w| w.contains(" term ")), "a Terminal came too: {all:?}");
        d.keys("alt+f4");
        while d.r.windows().unwrap().iter().any(|w| w.contains("\"Hello\"")) { d.r.wait("the window to go"); }
    }
    // One that can't go on says so, as other programs with windows do.
    d.menu(TERMINAL + 1);
    d.r.until_window("Zero stopped");
    d.keys("ret");
    d.menu(TERMINAL);
    d.r.until_waits();
    d.menu(0);
    d.off("its menu turns it off");
    let _ = fs::remove_file(data);
}
/// What a program may write under `/apps` beside the app `first`: no line of it may be believed.
const LIES: &str = r#"
cd /apps
good=$(busybox cat first/App)
lie() { busybox mkdir -p $1/1; echo > $1/1/it; printf "$2" > $1/App; }
lie l1 'name A lie\nversion 1\nstart /axiom/shell\n'
lie l2 'name A lie\nversion 1\nstart /apps/l2/1/../../../axiom/shell\n'
lie l3 "$good\n"
lie l4 'name A \033[31mlie\nversion 1\nstart /apps/l4/1/it\n'
lie l5 ''
busybox mkdir -p l6/App l7 l8 l9 l10 l11
busybox mkfifo l7/App
printf 'name A lie\nversion 1\nstart /apps/l8/1/it\n' > /tmp/real
busybox ln -s /tmp/real l8/App
busybox dd if=/dev/zero of=l9/App bs=1M count=40
busybox ln -s /dev/zero l10/App
busybox ln -s l11/App l11/App
busybox ln -s first l12
busybox mkdir /tmp/l13
printf 'name A lie\nversion 1\nstart /apps/l13/1/it\n' > /tmp/l13/App
busybox ln -s /tmp/l13 l13
echo words > l14
for i in 7 8 9 10 11; do busybox mkdir l$i/1; echo > l$i/1/it; done
busybox mkdir -p /tmp/l13/1 l16; echo > /tmp/l13/1/it
printf 'name A lie\nversion 1\nstart /apps/l16/1/it\n' > l16/App
busybox mkdir -p l17/1/it
printf 'name A lie\nversion 1\nstart /apps/l17/1/it\n' > l17/App
lie l18 'name A lie\nversion 1\nstart /apps/l18/1/it\n'
rm l18/1/it
busybox ln -s ../../l4/1/it l18/1/it
busybox mkdir l19
busybox ln -s ../l4/1 l19/1
printf 'name A lie\nversion 1\nstart /apps/l19/1/it\n' > l19/App
lie L15 'name A lie\nversion 1\nstart /apps/L15/1/it\n'
rm first/Icon
busybox dd if=/dev/zero bs=2305 count=1 | busybox tr '\000' '\377' > first/Icon
"#;
const MANY: &str = "cd /apps\nfor i in $(busybox seq 3000); do busybox mkdir n$i; done\n";
/// The same lies, when a link is opened: each of them says it is for web pages.
#[test]
fn lies_under_apps_open_nothing() {
    if !ready() { return; }
    let data = save_disk("openlies", 256 << 10);
    let lies = LIES.replace("name A lie", "opens https\\nname A lie");
    let all = [stand_in("first", "With an icon", "", None, b"no program"), vec![("/axiom/lies".into(), lies.into_bytes()), ("/axiom/many".into(), MANY.into()),
        // The same words are believed where they are true. Then starting is tried, and there is no program in the file.
        ("/axiom/true".into(), b"busybox mkdir -p /apps/zz/1; echo > /apps/zz/1/it; printf 'opens https\\nname A lie\\nversion 1\\nstart /apps/zz/1/it\\n' > /apps/zz/App\n".to_vec())]].concat();
    let script = "busybox sh /axiom/lies 2> /dev/null\nxdg-open https://a.example 2> /dev/null\necho lies gave $?\nbusybox sh /axiom/true\nxdg-open https://a.example 2> /dev/null\necho truth gave $?\nbusybox sh /axiom/many\nxdg-open https://a.example 2> /dev/null\necho many gave $?\n";
    let files: Vec<_> = all.iter().enumerate().map(|(i, (_, b))| { let at = temp(&format!("openlies-{i}")); fs::write(&at, b).unwrap(); at }).collect();
    let t = inside_with("openlies", script, &all.iter().zip(&files).map(|((n, _), at)| (&n[..], at.as_path())).collect::<Vec<_>>(), Some(&data));
    has(&t, &["lies gave 3\n", "truth gave 4\n", "many gave 3\n"]);
    for f in files.into_iter().chain([data]) { let _ = fs::remove_file(f); }
}
/// Every program can write under `/apps` until 50. Nothing there may cost a person the menu: it has the lines to turn AXIOM off.
#[test]
fn lies_under_apps_do_no_harm() {
    if !ready() { return; }
    let data = save_disk("applies", 256 << 10);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    const MORE: &str = "cd /apps\nfor i in $(busybox seq 30); do busybox mkdir -p m$i/1; echo > m$i/1/it; printf \"name M$i\\nversion 1\\nstart /apps/m$i/1/it\\n\" > m$i/App; done\n";
    let all = [stand_in("first", "With an icon", "", Some(0xFFFF_8000), &hello), [("lies", LIES), ("more", MORE), ("many", MANY)].map(|(n, t)| (format!("/axiom/{n}"), t.as_bytes().to_vec())).to_vec()].concat();
    let mut d = desk_with("applies", &data, &lent(&all));
    let does = |d: &mut Desk, what: &str| { d.keys(&format!("b u s y b o x spc s h spc slash a x i o m slash {what} ret")); d.r.until_waits(); };
    // The one true app is there in the end, without its icon, and none of the lies.
    d.menu(TERMINAL);
    d.r.until_waits();
    does(&mut d, "l i e s");
    let lines = |d: &mut Desk| { let begun = Instant::now(); let n = d.lines(); let (x, y) = beside(TERMINAL + 1); let c = d.r.colour(x, y); d.r.click(1200, 300, 1); assert!(!fast() || begun.elapsed() < Duration::from_secs(5), "the menu took {:?}", begun.elapsed()); (n, c) };
    let (n, c) = lines(&mut d);
    keep_picture(&mut d, "applies");
    assert!(n == TERMINAL + 1 + 1 && c == [0x18, 0x20, 0x3A], "{n} lines, {c:x?}\n{}", d.log());
    // More than there is room for: six at most, and AXIOM's own lines stay.
    d.r.click(600, 400, 1);
    does(&mut d, "m o r e");
    assert_eq!(lines(&mut d).0, 18);
    d.menu(11);
    d.r.until_waits();
    does(&mut d, "m a n y");
    assert_eq!(lines(&mut d).0, TERMINAL + 1);
    d.said("more than 1000 things in /apps", 1);
    d.menu(0);
    d.off("its menu turns it off");
    let _ = fs::remove_file(data);
}
/// `AXIOM_PICTURES=FOLDER` keeps what the screen shows.
fn keep_picture(d: &mut Desk, name: &str) { if let Ok(to) = std::env::var("AXIOM_PICTURES") { d.r.picture(); fs::copy(&d.r.shot, format!("{to}/{name}.ppm")).unwrap(); } }
/// Also after a check has failed. A virtual computer left behind would keep `cargo test` from ending.
impl Drop for Desk { fn drop(&mut self) { if std::thread::panicking() { eprintln!("What AXIOM says itself:\n{}", self.r.state()); let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| keep_picture(self, "failed"))); } let _ = self.c.kill(); let _ = self.c.wait(); for f in &self.files { let _ = fs::remove_file(f); } } }

#[test]
fn the_desktop_can_be_used_with_a_mouse() {
    if !ready() { return; }
    let data = save_disk("desk", 1024);
    let mut d = desk("desk", &data);
    d.r.click(380, 210, 2); // clicker.exe, the first in the list
    while d.r.colour(600, 440) != [255; 3] { d.r.wait("the Windows program's window"); }
    d.r.click(600, 440, 1);
    while d.r.colour(606, 432) == [255; 3] { d.r.wait("a dot where the mouse clicked"); }
    d.terminal("e c h o spc k e p t shift+dot n e w");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off from the menu");
    has(&inside_with("desk2", "cat /home/new\n", &[], Some(&data)), &["\nkept\n"]);
    let _ = fs::remove_file(data);
}

/// A person opens a package like a program: a window appears with what it added and what its program says.
#[test]
fn a_package_opens_with_the_mouse() {
    if !ready() || !tools() { return; }
    let data = save_disk("mouse", 1024);
    let a = deb("a-package", "1.0", &[(b'0', "usr/bin/a-package", 0o755, "", b"#!/bin/sh\necho 'Hello from a package!'\necho yes > /home/ran\nread x\n")]);
    let mut d = desk_with("mouse", &data, &[("/programs/a-package.deb", &a)]);
    d.r.click(380, 210, 2); // the first in the list
    d.r.until_waits();
    if let Ok(to) = std::env::var("AXIOM_PICTURES") { d.r.picture(); fs::copy(&d.r.shot, format!("{to}/package.ppm")).unwrap(); }
    d.keys("ret");
    d.menu(0);
    d.off("turning off after a package");
    has(&inside_with("mouse2", "cat /home/ran\nunpack --installed\n", &[], Some(&data)), &["\nyes\n", "a-package 1.0\n"]);
    let _ = fs::remove_file(data);
}

/// A picture with a colour in each corner. The first row is the lowest.
fn corners(w: usize, h: usize) -> Vec<u8> {
    let row = |left: [u8; 3], right: [u8; 3]| { let mut r: Vec<u8> = (0..w).flat_map(|x| if x < w / 2 { left } else { right }).collect(); r.resize(r.len().next_multiple_of(4), 0); r };
    let dots: Vec<u8> = (0..h).flat_map(|y| if y < h / 2 { row([255, 0, 0], [0, 255, 255]) } else { row([0, 0, 255], [0, 255, 0]) }).collect();
    [&b"BM"[..], &[0; 8], &[54, 0, 0, 0, 40, 0, 0, 0], &(w as u32).to_le_bytes(), &(h as u32).to_le_bytes(), &[1, 0, 24, 0], &[0; 24], &dots].concat()
}
/// 8 by 8 dots of 0xA0A0A0.
fn small_jpeg() -> Vec<u8> {
    let part = |kind: u8, b: &[u8]| [&[0xFF, kind, 0, b.len() as u8 + 2][..], b].concat();
    // One table each, with a single number in it: 8 bits follow, and nothing follows.
    let table = |which: u8, sign: u8| part(0xC4, &[&[which, 1][..], &[0; 15], &[sign]].concat());
    [&[0xFF, 0xD8][..], &part(0xDB, &[&[0][..], &[1; 64]].concat()), &part(0xC0, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0]), &table(0, 8), &table(0x10, 0), &part(0xDA, &[1, 1, 0, 0, 63, 0]), &[0x7F, 0xBF, 0xFF, 0xD9]].concat()
}
/// What `kit::run` does with the kernel: the time, another thread's bell, the clipboard, the question before the end, and nothing at all while nothing happens.
#[test]
fn an_app_made_with_the_kit() {
    if !ready() { return; }
    let data = save_disk("kit", 2048);
    let stuck = fs::read(axiom_host::STUCK).unwrap();
    let mut k = desk_with("kit", &data, &[("/axiom/stuck", &stuck)]);
    k.terminal("slash a x i o m slash s t u c k spc k i t spc slash h o m e slash s a i d");
    // A mouse that never rests over the window doesn't hold up its clock.
    k.r.until_window("Kit");
    let end = Instant::now() + Duration::from_secs(3);
    while Instant::now() < end { for x in [600, 640, 680] { k.r.point(x, 420); } }
    shows(&mut k, "The app", &["Tick 5"], &draw::BOLD);
    shows(&mut k, "The app", &["It rang"], &draw::UI);
    // Cut out, and put in twice.
    k.keys("a b c ctrl+a ctrl+x ctrl+v ctrl+v left d");
    shows(&mut k, "The app", &["Typed: abcabdc"], &draw::UI);
    keep_picture(&mut k, "kit");
    // Nothing happens for a while. An app that is asked all the time would be asked many thousand times now.
    std::thread::sleep(Duration::from_secs(2));
    k.keys("alt+f4");
    shows(&mut k, "The app", &["Sure?"], &draw::BOLD);
    k.keys("tab ret");
    goes(&mut k, "Sure?");
    k.keys("b u s y b o x spc c a t spc slash h o m e slash s a i d ret");
    shows(&mut k, "Terminal", &["abcabdc, at rest, on time"], &draw::MONO);
    k.keys("alt+f4");
    k.menu(0);
    k.off("turning off after the kit");
    let _ = fs::remove_file(data);
}
/// The app in `docs/EXTENDING.md`, as somebody would use it: with keys, with the mouse, and once more after it was closed.
#[test]
fn the_app_that_the_guide_shows() {
    if !ready() { return; }
    let data = save_disk("to-do", 2048);
    let app = fs::read(axiom_host::TO_DO).unwrap();
    let mut k = desk_with("to-do", &data, &[("/axiom/to-do", &app)]);
    k.terminal("slash a x i o m slash t o minus d o");
    shows(&mut k, "The app", &["0 things to do"], &draw::BOLD);
    k.keys("m i l k ret b r e a d ret t e a");
    shows(&mut k, "The app", &["2 things to do"], &draw::BOLD);
    let (x, y) = shown(&k.r.picture(), "Add", &draw::UI).unwrap();
    k.r.click(x as u32 - 5, y as u32 + 8, 1);
    shows(&mut k, "The app", &["3 things to do"], &draw::BOLD);
    shows(&mut k, "The app", &["milk", "bread", "tea"], &draw::UI);
    // The box has the keys again after the click.
    k.keys("e g g ret");
    shows(&mut k, "The app", &["4 things to do"], &draw::BOLD);
    keep_picture(&mut k, "to-do");
    let (x, y) = shown(&k.r.picture(), "bread", &draw::UI).unwrap();
    k.r.click(x as u32 + 30, y as u32 + 8, 1);
    let (x, y) = shown(&k.r.picture(), "Done", &draw::UI).unwrap();
    k.r.click(x as u32 - 5, y as u32 + 8, 1);
    shows(&mut k, "The app", &["3 things to do"], &draw::BOLD);
    k.keys("alt+f4");
    goes(&mut k, "3 things to do");
    k.keys("slash a x i o m slash t o minus d o ret");
    shows(&mut k, "The app again", &["3 things to do"], &draw::BOLD);
    shows(&mut k, "The app again", &["milk", "tea", "egg"], &draw::UI);
    assert!(shown(&k.r.picture(), "bread", &draw::UI).is_none());
    k.keys("alt+f4");
    goes(&mut k, "3 things to do");
    k.keys("alt+f4");
    k.menu(0);
    k.off("turning off after the app");
    let _ = fs::remove_file(data);
    // A list that can't be read isn't an empty one, and nothing is written over it.
    let data = save_disk("to-do-lost", 2048);
    let mut k = desk_with("to-do-lost", &data, &[("/axiom/to-do", &app), ("/home/to-do.txt", b"milk\nbr\xFFead\n")]);
    k.terminal("slash a x i o m slash t o minus d o");
    shows(&mut k, "Terminal", &["/home/to-do.txt can't be read"], &draw::MONO);
    k.keys("t e a ret");
    k.r.until_waits();
    k.keys("b u s y b o x spc w c spc minus c spc t o minus d o dot t x t ret");
    shows(&mut k, "Terminal", &["12 to-do.txt"], &draw::MONO);
    k.keys("alt+f4");
    k.menu(0);
    k.off("turning off after the lost list");
    let _ = fs::remove_file(data);
}
/// Files in /home open as a person expects, whatever they are called, and the arrow keys pass over what is no picture, also a pipe, which would wait for ever.
#[test]
fn a_picture_opens_with_a_double_click() {
    if !ready() || !tools() { return; }
    let data = save_disk("pictures", 2048);
    let (a, d) = (corners(400, 300), small_jpeg());
    let mut k = desk_with("pictures", &data, &[("/home/a.bmp", &a), ("/home/c.png", b"\x89PNG\r\n\x1A\nmiau"), ("/home/D", &d), ("/home/E", &d), ("/axiom/a", b"busybox mkfifo /home/b.png && echo there it is\n")]);
    k.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    shows(&mut k, "Terminal", &["there it is"], &draw::MONO);
    k.keys("alt+f4");
    k.menu(FILES);
    shows(&mut k, "Files", &["a.bmp", "BMP picture", "PNG picture", "JPEG picture"], &draw::UI);
    let (fx, fy) = shown(&k.r.picture(), "a.bmp", &draw::UI).unwrap();
    k.r.click(fx as u32 - 6, fy as u32 + 10, 1);
    shows(&mut k, "Files", &["BMP picture, 351 KB. Double-click to look at it."], &draw::BOLD);
    keep_picture(&mut k, "pictures-files");
    k.r.click(fx as u32 - 6, fy as u32 + 10, 2);
    let title = "a.bmp  400 x 300";
    shows(&mut k, "The picture", &[title], &draw::BOLD);
    let (red, green, blue, yellow) = ([255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]);
    let (x, y) = k.r.find(red);
    let is = |k: &mut Desk, all: &[(usize, usize, [u8; 3])]| loop {
        let p = k.r.picture();
        if all.iter().all(|(dx, dy, c)| p[((y + dy) * 1280 + x + dx) * 3..][..3] == *c) { return; }
        k.r.wait(&format!("{all:?}"));
    };
    is(&mut k, &[(12, 12, red), (199, 149, red), (200, 149, green), (387, 12, green), (199, 150, blue), (12, 287, blue), (200, 150, yellow), (387, 287, yellow)]);
    keep_picture(&mut k, "pictures-bmp");
    // Larger around the middle, and then as far to the right as it goes.
    k.keys("shift+equal");
    k.r.drag((x as u32 + 100, y as u32 + 100), (x as u32 + 190, y as u32 + 100), Duration::from_millis(100));
    is(&mut k, &[(249, 100, red), (250, 100, green), (249, 160, blue), (250, 160, yellow)]);
    k.keys("0");
    is(&mut k, &[(199, 149, red), (200, 150, yellow)]);
    k.keys("right");
    shows(&mut k, "A damaged one", &["This picture is damaged."], &draw::UI);
    keep_picture(&mut k, "pictures-damaged");
    k.keys("right");
    shows(&mut k, "The next one", &["D  8 x 8"], &draw::BOLD);
    is(&mut k, &[(200, 150, [0xA0; 3]), (196, 146, [0xA0; 3]), (203, 153, [0xA0; 3]), (195, 150, [0x15, 0x1C, 0x2F])]);
    k.keys("right");
    shows(&mut k, "The last one", &["E  8 x 8"], &draw::BOLD);
    // There it stays, and back is the one before.
    k.keys("right");
    shows(&mut k, "The last one", &["E  8 x 8"], &draw::BOLD);
    k.keys("left");
    shows(&mut k, "The one before", &["D  8 x 8"], &draw::BOLD);
    k.keys("right");
    shows(&mut k, "The last one", &["E  8 x 8"], &draw::BOLD);
    // Two at once where only one is left: the second is pressed while the first is read, and leads nowhere.
    k.keys("left");
    shows(&mut k, "The one before", &["D  8 x 8"], &draw::BOLD);
    let right = |down: bool| format!("{{\"type\":\"key\",\"data\":{{\"down\":{down},\"key\":{{\"type\":\"qcode\",\"data\":\"right\"}}}}}}");
    k.r.events(&[true, false, true, false].map(right).join(","));
    shows(&mut k, "The last one", &["E  8 x 8"], &draw::BOLD);
    // Three at once, while the first is still being looked for, lead to the third.
    let key = |down: bool| format!("{{\"type\":\"key\",\"data\":{{\"down\":{down},\"key\":{{\"type\":\"qcode\",\"data\":\"left\"}}}}}}");
    k.r.events(&[true, false, true, false, true, false].map(key).join(","));
    shows(&mut k, "The first again", &[title], &draw::BOLD);
    is(&mut k, &[(12, 12, red), (387, 287, yellow)]);
    k.keys("esc");
    goes(&mut k, title);
    k.menu(0);
    let t = k.off("turning off after pictures");
    assert!(!t.contains("isn't answering"), "{t}");
    let _ = fs::remove_file(data);
}
/// AXIOM gives memory when it is used, and ends the program when none is left. So the viewer has to know before, and goes on.
#[test]
fn a_picture_that_memory_is_too_small_for() {
    if !ready() { return; }
    // 7168 by 6976 dots, 200 MB, in 60 bytes: one colour, and the end. There is a little more than that, but not enough for others too. What is larger than all there is the kernel refuses by itself.
    let large = [&b"BM"[..], &[0; 8], &[58, 0, 0, 0, 40, 0, 0, 0, 0, 28, 0, 0, 64, 27, 0, 0, 1, 0, 8, 0, 1, 0, 0, 0], &[0; 12], &[1, 0, 0, 0], &[0; 4], &[9, 9, 9, 0], &[0, 1]].concat();
    let data = save_disk("little", 1024);
    let mut d = desk_starting("little", Some(&data), &[("/home/a.bmp", &large), ("/home/b.bmp", &corners(400, 300))], &["-no-reboot", "-fw_cfg", "name=opt/axiom/anymemory,string=1", "-m", "256"]);
    d.appears(1);
    d.menu(FILES);
    shows(&mut d, "Files", &["a.bmp"], &draw::UI);
    let (x, y) = shown(&d.r.picture(), "a.bmp", &draw::UI).unwrap();
    d.r.click(x as u32 - 6, y as u32 + 10, 2);
    shows(&mut d, "The large one", &["There isn't enough free memory to show this picture."], &draw::UI);
    d.keys("right");
    shows(&mut d, "The small one", &["b.bmp  400 x 300"], &draw::BOLD);
    d.r.find([255, 0, 0]);
    d.menu(0);
    d.off("turning off after a large picture");
    let _ = fs::remove_file(data);
}
#[test]
fn a_picture_is_told_from_a_text() {
    if !ready() || !tools() { return; }
    let data = save_disk("told", 1024);
    let mut d = desk_with("told", &data, &[("/home/a.txt", b"BMW makes cars, and this is a text about them.\n")]);
    d.menu(FILES);
    shows(&mut d, "Files", &["a.txt"], &draw::UI);
    let (x, y) = shown(&d.r.picture(), "a.txt", &draw::UI).unwrap();
    d.r.click(x as u32 - 6, y as u32 + 10, 2);
    shows(&mut d, "Notes", &["and this is a text about them."], &draw::MONO);
    d.menu(0);
    d.off("turning off after a text");
    let _ = fs::remove_file(data);
    // Two instructions that do nothing here, `inc dx` and `dec bp`, and then a line.
    let f = temp("bm.com");
    fs::write(&f, b"BM\xB4\x09\xBA\x0E\x01\xCD\x21\xB8\0\x4C\xCD\x21Hello from BM$").unwrap();
    has(&inside("bm", "/t/bm.com\n", &[("/t/bm.com", &f)]), &["Hello from BM"]);
    let _ = fs::remove_file(f);
}

/// AXIOM does nothing else while it waits for a disk, and the keyboard itself keeps only the last few keys. People move the mouse when
/// nothing seems to happen, and what it says must neither take the keys' place nor be misread.
fn typed_while_slow(name: &str, more: &[&str], moves: &str) {
    if !ready() || !tools() { return; }
    let data = save_disk(name, 4096);
    let mut d = desk_starting(name, Some(&data), &[], &[&["-no-reboot"], more].concat());
    d.appears(1);
    // The second disk writes 100 KB a second from here on, so saving this file takes about 4 seconds. It begins after 2 quiet ones.
    d.r.say("{\"execute\":\"block_set_io_throttle\",\"arguments\":{\"device\":\"virtio1\",\"bps\":0,\"bps_rd\":0,\"bps_wr\":100000,\"iops\":0,\"iops_rd\":0,\"iops_wr\":0}}");
    // To the corner with the menu button, where a click that nobody made opens the menu, and that takes the next key.
    for _ in 0..20 { d.r.events("{\"type\":\"rel\",\"data\":{\"axis\":\"x\",\"value\":-100}},{\"type\":\"rel\",\"data\":{\"axis\":\"y\",\"value\":60}}"); }
    d.r.events(moves);
    d.keys("ctrl+alt+t");
    std::thread::sleep(Duration::from_millis(1000));
    // Every one of these moves ends in the corner, so the pointer's tip stays there. Misread ones lead away from it.
    let corner = |d: &mut Desk| d.r.picture().chunks(1280 * 3).skip(790).flat_map(|row| row[..36].to_vec()).collect::<Vec<u8>>();
    let before = corner(&mut d);
    d.keys("b u s y b o x spc h e a d spc minus c spc 5 0 0 0 0 0 spc slash d e v slash z e r o spc shift+dot spc slash h o m e slash b i g ret");
    let letters = "abcdefghijklmnopqrstuvwxyz".repeat(2);
    // Whoever asked AXIOM after each key would type nothing while it waits for the disk.
    d.r.blind = true;
    for k in format!("e c h o spc {}spc shift+dot spc slash h o m e slash t y p e d ret", letters.chars().map(|c| format!("{c} ")).collect::<String>()).split(' ') {
        for _ in 0..25 { d.r.say(&format!("{{\"execute\":\"input-send-event\",\"arguments\":{{\"events\":[{moves}]}}}}")); std::thread::sleep(Duration::from_millis(1)); }
        d.keys(k);
    }
    d.r.blind = false;
    d.r.settle("what was typed meanwhile");
    let took = d.r.say("{\"execute\":\"query-blockstats\"}").split("\"wr_total_time_ns\": ").skip(1).map(|t| t.split(|c: char| !c.is_ascii_digit()).next().unwrap().parse::<u64>().unwrap()).max();
    assert!(took > Some(1_000_000_000), "the disk wasn't slow, so this shows nothing: {took:?} ns");
    assert!(corner(&mut d) == before, "the pointer left its corner");
    d.r.ends = true;
    d.keys("p o w e r o f f ret");
    d.off("turning off after a slow save");
    has(&inside_with(&format!("{name}-after"), "cat /home/typed\nbusybox stat -c 'big %s' /home/big\n", &[], Some(&data)), &[&format!("{letters}\n"), "big 500000"]);
    let _ = fs::remove_file(data);
}
/// With QEMU's own pointer, which says on the side that it has moved.
#[test]
fn what_is_typed_while_a_disk_is_slow_arrives() { typed_while_slow("slow", &[], "{\"type\":\"abs\",\"data\":{\"axis\":\"x\",\"value\":100}},{\"type\":\"abs\",\"data\":{\"axis\":\"y\",\"value\":32700}}"); }
/// An ordinary mouse. Of the numbers it sends here, -7 would be a pressed button if it were taken for the start of a message.
#[test]
fn an_ordinary_mouse_takes_no_key_away() { typed_while_slow("slow2", &["-machine", "vmport=off"], "{\"type\":\"rel\",\"data\":{\"axis\":\"x\",\"value\":-7}}"); }

/// What was typed is asked about, and what wasn't touched stays as it was: tabs, line ends, the end of the file, its mode.
#[test]
fn notes_keeps_what_was_typed() {
    if !ready() || !tools() { return; }
    let data = save_disk("typed", 1024);
    let look = "busybox od -An -tx1 /home/notes.txt\nbusybox stat -c 'mode %a' /home/notes.txt\n";
    let t = inside_with("typed1", &format!("busybox printf '\\tone\\r\\n\\303\\251 two' > /home/notes.txt\nchmod 755 /home/notes.txt\n{look}"), &[], Some(&data));
    has(&t, &["09 6f 6e 65 0d 0a c3 a9 20 74 77 6f\n", "mode 755"]);
    let mut d = desk("typed", &data);
    d.menu(NOTES);
    d.keys("x backspace ctrl+s a alt+f4");
    let asked = "question: notes.txt has changes that aren't saved.";
    d.said(asked, 1);
    d.keys("esc alt+f4");
    d.said(asked, 2);
    d.keys("ret");
    d.menu(NOTES);
    d.keys("b");
    d.menu(0);
    d.said("question: Notes has changes that aren't saved: notes.txt.", 1);
    d.r.ends = true;
    d.keys("ret");
    d.off("turning off after saving all");
    let t = inside_with("typed2", look, &[], Some(&data));
    has(&t, &[" 62 61 09 6f 6e 65 0d 0a c3 a9 20 74 77 6f\n", "mode 755"]);
    let _ = fs::remove_file(data);
}

/// Keys have QEMU's names, which are those of a US keyboard: on a German one, `y` is the key with Z, and `less` the one beside the left Shift.
#[test]
fn a_german_keyboard_types_what_is_printed_on_it() {
    if !ready() || !tools() { return; }
    let data = save_disk("german", 1024);
    let go = [PLACES, "echo > /home/d/Ärger.txt\n/t/waits pick 1 /home/d '' txt 1 - >> /home/out\n/t/waits pick 0 /home/d '' '' 0 - >> /home/out\nbusybox cat > /home/typed\n"].concat();
    let mut d = desk_with("german", &data, &[("/etc/axiom/settings", b"keys de\n"), ("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/t/go", go.as_bytes())]);
    shows(&mut d, "The layout", &["DE"], &draw::UI);
    let slash = "shift+7";
    d.terminal(&format!("e c h o spc shift+backslash y z semicolon shift+apostrophe minus alt_r+q alt_r+e alt_r+less alt_r+bracket_right alt_r+minus alt_r+7 alt_r+8 alt_r+9 alt_r+0 alt_r+2 alt_r+m shift+backslash spc shift+less spc {slash} h o m e {slash} l i n e"));
    d.keys(&format!("{slash} a x i o m {slash} s h e l l spc {slash} t {slash} g o ret"));
    // A file's name, and one that is found by its first letter.
    box_opens(&mut d, 1);
    d.keys("semicolon shift+semicolon backspace alt_r+q ret");
    box_opens(&mut d, 2);
    d.keys("apostrophe ret");
    d.r.until_waits();
    // One Backspace takes a whole letter back.
    d.keys("semicolon shift+semicolon backspace alt_r+q alt_r+less spc a ret");
    // With a Control that some remote desktops send along. Then one of two Alts is let go of, and at last nothing is down.
    d.keys("ctrl+alt_r+q");
    for (k, down) in [("alt", true), ("alt_r", true), ("alt", false), ("q", true), ("alt_r", false), ("q", false), ("a", true), ("a", false), ("ctrl", true), ("ctrl_r", true), ("ctrl", false), ("ctrl_r", false), ("b", true), ("b", false), ("shift", true), ("shift_r", true), ("shift", false), ("c", true), ("c", false), ("shift_r", false), ("d", true), ("d", false)] { d.press(k, down); }
    // Nothing is on the third level of W.
    d.keys("alt_r+w ret ctrl+d");
    d.r.until_waits();
    // Undo is Control and the key with Z. The one with Y does nothing.
    d.menu(NOTES);
    d.keys("semicolon minus shift+bracket_left alt_r+e alt_r+q shift+2 ctrl+a backspace ctrl+z ctrl+y ctrl+s");
    keep_picture(&mut d, "german");
    d.menu(0);
    d.off("turning off after a German keyboard");
    let t = inside_with("german2", "cat /home/line\ncat /home/out\nbusybox od -An -tx1 /home/typed\ncat /home/notes.txt\n", &[], Some(&data));
    has(&t, &["zyöÄß@€|~\\{[]}²µ\n", "picked /home/d/\\xc3\\xb6@.txt\npicked /home/d/\\xc3\\x84rger.txt\n", "\n c3 b6 40 7c 20 61 0a 40 40 61 62 43 64 0a\n", "ößÜ€@\""]);
    let _ = fs::remove_file(data);
}
/// The one in use stays, and the log says so once, but never what somebody wrote. A choice stays over a restart.
#[test]
fn a_keyboard_that_isnt_valid_changes_nothing() {
    if !ready() || !tools() { return; }
    let data = save_disk("keyboards", 1024);
    let set = |k: &str| format!("echo keys {k} > /etc/axiom/settings\n/t/waits settings\n/t/waits settings\n");
    let waits = [("/t/waits", Path::new(axiom_host::WAITS))];
    let t = inside_with("keyboards", &format!("/t/waits settings\n{}{}{}", set("uk"), set("secret-word"), set("de")), &waits, Some(&data));
    has(&t, &["read: 0, layout 0\nread: 0, layout 1\nread: 0, layout 1\n", "read: 0, layout 1\nread: 0, layout 2\nread: 0, layout 2\n"]);
    assert_eq!((t.matches("[axiom] settings: the keyboard isn't valid").count(), t.matches("secret-word").count()), (1, 0), "{t}");
    has(&inside_with("keyboards2", "/t/waits settings\n", &waits, Some(&data)), &["read: 0, layout 2\n"]);
    let _ = fs::remove_file(data);
}
/// In a safe start too: somebody may have to type a repair.
#[test]
fn a_uk_keyboard_works_in_a_safe_start() {
    if !ready() { return; }
    let data = save_disk("british", 1024);
    let mut d = desk_starting("british", Some(&data), &[("/etc/axiom/settings", b"keys uk\n")], &["-no-reboot"]);
    d.hold_shift();
    d.appears(1);
    shows(&mut d, "The layout", &["UK", "Safe start"], &draw::UI);
    d.keys("ret");
    d.terminal("e c h o spc apostrophe shift+2 shift+3 shift+apostrophe backslash shift+backslash less shift+less alt_r+4 alt_r+e shift+alt_r+e apostrophe spc shift+dot spc slash h o m e slash l i n e");
    d.menu(0);
    d.off("turning off after a UK keyboard");
    has(&inside_with("british2", "cat /home/line\n", &[], Some(&data)), &["\"£@#~\\|€éÉ\n"]);
    let _ = fs::remove_file(data);
}

/// Runs a file of commands in the terminal that is in front. What it prints has to begin with this mark, whose place is given back.
const MARK: &str = "\\033[H\\033[2J\\033[3J\\033[48;2;1;2;3m \\033[0m";
fn painted(d: &mut Desk, file: &str) -> (u32, u32) {
    d.keys(&format!("{}{file} ret", RUN_S.strip_suffix('s').unwrap()));
    let (x, y) = d.r.find([1, 2, 3]);
    d.r.until_waits();
    (x as u32, y as u32)
}

/// A line that was too long for the window, a drag that goes on over the window's edge, a word, and the middle button.
#[test]
fn text_is_copied_out_of_the_terminal() {
    if !ready() || !tools() { return; }
    let data = save_disk("copied", 2048);
    let long = "0123456789".repeat(10);
    let (a, b) = (format!("busybox printf '{MARK}first line\\n{long}\\nafter\\n'\n"), format!("busybox seq 1 200\nbusybox printf '\\033[1;1H\\033[48;2;1;2;3m '\n"));
    let mut d = desk_with("copied", &data, &[("/t/a", a.as_bytes()), ("/t/b", b.as_bytes())]);
    let still = Duration::from_millis(50);
    d.terminal("c l e a r");
    let (x, y) = painted(&mut d, "a");
    let cell = |c: u32, r: u32| (x + c * 9, y + r * 18 + 9);
    // From the end to the beginning, which is the same.
    d.r.drag(cell(5, 3), cell(1, 0), still);
    d.keys("ctrl+shift+c");
    d.menu(NOTES);
    d.keys("ctrl+v ctrl+s alt+f4");
    // Nothing selected: the copy stays what it was, and the shell isn't interrupted.
    d.r.click(cell(20, 6).0, cell(20, 6).1, 1);
    d.keys("e c h o spc ctrl+shift+c k shift+dot slash h o m e slash k ret");
    // A word, given to a command with the middle button.
    let (w, h) = cell(8, 0);
    d.r.click(w + 4, h, 2);
    d.keys("ctrl+shift+c e c h o spc");
    d.r.button("middle", true);
    d.r.button("middle", false);
    d.r.settle("the middle button");
    d.keys("shift+dot slash h o m e slash w ret");
    d.keys("c l e a r ret");
    d.r.until_waits();
    // Up over the edge, and held there.
    let (x, y) = painted(&mut d, "b");
    d.r.drag((x + 9 * 40, y + 18 * 10), (x, y - 60), Duration::from_millis(1500));
    d.keys("ctrl+shift+c");
    d.keys("c l i p spc minus minus p a s t e spc shift+dot slash h o m e slash d ret");
    d.r.until_waits();
    d.menu(0);
    let said = d.off("turning off after copying");
    assert!(!said.contains("0123456789") && !said.contains("first line"), "{said}");
    let t = inside_with("copied2", "echo [; cat /home/notes.txt; echo ]; echo [; cat /home/k /home/w; echo ]; echo {; cat /home/d; echo }\n", &[], Some(&data));
    has(&t, &[&format!("[\nfirst line\n{long}\nafter]\n"), "[\nk\nline\n]\n"]);
    let v: Vec<u32> = t.split("{\n").nth(1).unwrap().split('}').next().unwrap().lines().filter_map(|l| l.trim().parse().ok()).collect();
    assert!(v.len() > 25 && v.windows(2).all(|w| w[1] == w[0] + 1), "{v:?}");
    let _ = fs::remove_file(data);
}

/// A letter without room ends a paste as any other does: the line behind it would be another one than was copied.
#[test]
fn a_paste_ends_where_a_letter_has_no_room() {
    if !ready() || !tools() { return; }
    let data = save_disk("nearlyfull", 1024);
    let text = |n: usize| format!("{}ö\nrm\n", "x".repeat(n));
    let copy = |n: usize| format!("cat /t/{n} | clip\nbusybox cat > /home/{n}\n");
    let mut d = desk_with("nearlyfull", &data, &[("/a", copy(4094).as_bytes()), ("/b", copy(4093).as_bytes()), ("/t/4094", text(4094).as_bytes()), ("/t/4093", text(4093).as_bytes())]);
    let run = "s h e l l spc slash";
    d.terminal(&format!("slash a x i o m slash {run} a"));
    for (i, next) in [(1, true), (2, false)] {
        d.r.until_waits();
        d.keys("ctrl+shift+v");
        d.said("question: This text has 2 lines.", i);
        d.keys("left ret");
        std::thread::sleep(Duration::from_secs(1));
        if next { d.said("the rest of a paste was left out", 1); d.keys("ret"); }
        d.keys("ctrl+c");
        if next { d.keys(&format!("ret slash a x i o m slash {run} b ret")); }
    }
    d.menu(0);
    assert_eq!(d.off("turning off after a paste").matches("the rest of a paste was left out").count(), 1);
    let t = inside_with("nearlyfull2", "busybox wc -c /home/4094 /home/4093\n", &[], Some(&data));
    has(&t, &["0 /home/4094\n", "4096 /home/4093\n"]);
    let _ = fs::remove_file(data);
}
/// What is pasted runs nothing by itself: not at AXIOM's prompt, and elsewhere only after a question.
#[test]
fn a_paste_runs_nothing_unseen() {
    if !ready() || !tools() { return; }
    let data = save_disk("pasted", 2048);
    let mut d = desk_with("pasted", &data, &[("/t/a", format!("busybox printf 'touch /home/ran\\necho b\\t\\033[201~c\\n' | clip\nbusybox printf '{MARK}\\n'\n").as_bytes()),
        ("/t/on", b"\x1b[?2004hlooked at\n"), ("/t/half", b"\x1b[?2004"), ("/t/soon", b"sleep 1.5\necho touch /home/ran > /tmp/2\necho touch /home/ran >> /tmp/2\n/axiom/clip < /tmp/2\n"),
        ("/t/b", format!("busybox yes | busybox tr -d '\\n' | busybox head -c 1048576 | clip\nbusybox printf '{MARK}\\n'\n").as_bytes())]);
    d.terminal("c l e a r");
    painted(&mut d, "a");
    // At the prompt it is one line, which can be looked at. The end of it says whether all of it came.
    // Escape before it is the beginning of a sign, and the paste brings its own.
    d.keys("e c h o spc esc ctrl+shift+v shift+dot slash h o m e slash l i n e ret");
    d.keys("c a t spc shift+dot slash h o m e slash c a t ret");
    let asked = "question: This text has 2 lines. The program may run each as a command.";
    // Enter is no.
    d.keys("ctrl+shift+v");
    d.said(asked, 1);
    d.keys("ret ctrl+shift+v");
    d.said(asked, 2);
    d.keys("left ret ret ctrl+d");
    // A file that is only looked at says that pastes are marked. The shell behind it knows nothing of that.
    d.keys("b u s y b o x spc s h ret c a t spc slash t slash o n ret");
    d.r.until_waits();
    d.keys("ctrl+shift+v");
    d.said(asked, 3);
    // The shell can show it, too. It reads no keys then.
    d.keys("ret e c h o spc shift+apostrophe shift+4 shift+9 c a t spc slash t slash o n shift+0 shift+apostrophe ret");
    d.r.until_waits();
    d.keys("ctrl+shift+v");
    d.said(asked, 4);
    // Nor does it when something behind it says so, or when it only completes the sign that the file began.
    d.keys("ret c a t spc slash t slash o n spc shift+7 ret");
    std::thread::sleep(Duration::from_millis(500));
    d.keys("ctrl+shift+v");
    d.said(asked, 5);
    d.keys("ret shift+p shift+s 1 equal h ret c a t spc slash t slash h a l f ret");
    d.r.until_waits();
    d.keys("ctrl+shift+v");
    d.said(asked, 6);
    // Somebody copies something else while the question is there. It wasn't about that text, so it comes again.
    d.keys("ret s h spc slash t slash s o o n spc shift+7 ret ctrl+shift+v");
    d.said(asked, 7);
    std::thread::sleep(Duration::from_millis(2000));
    d.keys("left ret");
    d.said(asked, 8);
    d.keys("ret e x i t ret");
    d.r.until_waits();
    // Far more than a program takes that doesn't read.
    d.keys("c l e a r ret");
    painted(&mut d, "b");
    d.keys("b u s y b o x spc s l e e p spc 9 9 9 ret");
    std::thread::sleep(Duration::from_millis(500));
    d.keys("ctrl+shift+v");
    d.said("the rest of a paste was left out", 1);
    d.keys("ret ctrl+c");
    // The same at the prompt, where all of it is taken, and stopped in the middle.
    d.keys("ctrl+shift+v ctrl+c");
    std::thread::sleep(Duration::from_millis(1000));
    d.keys("ctrl+c e c h o spc o k shift+dot slash h o m e slash o k ret");
    d.r.until_waits();
    d.menu(0);
    let said = d.off("turning off after pasting");
    assert!(!said.contains("/home/ran") && !said.contains("[201~c"), "{said}");
    let t = inside_with("pasted2", "ls /home/ran; echo [; cat /home/line /home/cat; echo ]; cat /home/ok\n", &[], Some(&data));
    has(&t, &["/home/ran: ", "[\ntouch /home/ran echo b [201~c\ntouch /home/ran\necho b\t[201~c\n]\nok\n"]);
    let _ = fs::remove_file(data);
}

/// A hand moves a little while it presses "Save". That selects nothing.
#[test]
fn a_shaky_hand_saves_what_is_there() {
    if !ready() || !tools() { return; }
    let data = save_disk("shaky", 1024);
    let mut d = desk_with("shaky", &data, &[("/home/notes.txt", b"aaaa\nbbbb\ncccc\ndddd\n")]);
    d.menu(NOTES);
    d.keys("down down shift+end");
    let (x, y) = shown(&d.r.picture(), "Save", &draw::UI).map(|(x, y)| (x as u32 - 10, y as u32)).unwrap();
    d.r.drag((x, y), (x + 3, y + 1), Duration::from_millis(100));
    d.keys("x ctrl+s");
    d.menu(0);
    d.off("turning off after saving");
    has(&inside_with("shaky2", "cat /home/notes.txt\n", &[], Some(&data)), &["aaaa\nbbbb\nx\ndddd\n"]);
    let _ = fs::remove_file(data);
}
/// Shift and the arrows, the four keys, a drag and a double-click, and Control+Z.
#[test]
fn notes_copies_cuts_and_pastes() {
    if !ready() || !tools() { return; }
    let data = save_disk("cut", 1024);
    let mut d = desk_with("cut", &data, &[("/home/notes.txt", b"one two\r\nthree\r\n")]);
    d.menu(NOTES);
    // Takes `one ` out and puts it at the end, twice; then selects all, types over it, and takes that back.
    d.keys("shift+right shift+right shift+right shift+right ctrl+x down down ctrl+v ctrl+v ctrl+a x y ctrl+z");
    // It is all selected again: to its end, then one line up with Shift, and that is copied in front of everything.
    d.keys("right shift+up shift+home ctrl+c up up up home ctrl+v");
    // The second window ever is always here. `two` in the second line, and the first two letters of the first.
    let cell = |c: u32, r: u32| (312 + 14 + c * 9, 159 + 44 + r * 18 + 9);
    let (x, y) = cell(9, 1);
    d.r.click(x + 4, y, 2);
    d.keys("shift+x");
    d.r.drag(cell(0, 0), cell(2, 0), Duration::from_millis(50));
    d.keys("shift+y ctrl+s");
    d.menu(0);
    d.off("turning off after cutting");
    let t = inside_with("cut2", "busybox od -An -tx1 /home/notes.txt\n", &[], Some(&data));
    has(&t, &["59 72 65 65 0d 0a 6f 6e 65 20 6f 6e 65 20 58 0d\n 0a 74 68 72 65 65 0d 0a 6f 6e 65 20 6f 6e 65 20\n"]);
    let _ = fs::remove_file(data);
}

fn pad() -> std::path::PathBuf { Path::new(axiom_host::SOCKETS).with_file_name("pad.exe") }
#[test]
fn windows_programs_share_the_clipboard() {
    if !ready() { return; }
    let t = inside_with("pad", "echo héllo | clip\n/t/pad.exe c\necho one | clip\n/t/pad.exe e\necho [\nclip --paste\necho ]\n", &[("/t/pad.exe", &pad())], None);
    has(&t, &["found: héllo<r><n>\nbytes: h<c3><a9>llo<r><n>\nthe same again: true\nthere: 1 1 1 0\na name has one number: true\nemptied: 0\nset: true\nown is number 4 of 4\nclosed twice: 0 1418\n",
        "mine: o<r><n>世\u{fffd}\nown: 1\nown after another: 0\nstill readable: true\nanother's: from another\ntoo much: 0\nstill: from another\nin the end: nothing\nwithout opening: 0 1418\n"]);
    let s = "a\u{1F600}b<r><n>";
    has(&t, &[&format!("new: {s}second<r><n>third [0 0]\nall: {s}second<r><n>third [0 19]\nlines: 3 begin at 6 14 -1, and 0 1 2 are in\nbackwards: {s}second<r><n>third [6 12]\ncopied: second\n"),
        &format!("none: {s}second<r><n>third [6 6]\nafter none: second\nreplaced: {s}X<r><n>Y<r><n>third [10 10]\nand in bytes: {s}X<r><n>Yé!<r><n>third [12 12]\n"),
        "cut: b<r><n>X<r><n>Yé!<r><n>third [0 0]\nwhich was: a\u{1F600}\npasted: b<r><n>X<r><n>Yé!<r><n>thirda\u{1F600} [19 19]\ncleared: X<r><n>Yé!<r><n>thirda\u{1F600} [0 0]\nand still: a\u{1F600}\n",
        "typed: Q<r><n>Yé!<r><n>thirda\u{1F600} [1 1]\nerased: Yé!<r><n>thirda\u{1F600} [0 0]\nundo: 0\n",
        "only shows: read me [0 4]\nbut gives: read\nsecret: secret [0 6]\nno secret: read\none line: one [3 3]\ntwo lines: one<r><n>two<r><n> [10 10]\n[\none\ntwo\n]\n"]);
}
/// The keys as a person presses them. A shortcut of the program's own and the text box may not both paste.
#[test]
fn a_windows_text_box_copies_and_pastes() {
    if !ready() || !tools() { return; }
    let data = save_disk("wpad", 1024);
    let mut d = desk_with("wpad", &data, &[("/t/pad.exe", &fs::read(pad()).unwrap())]);
    d.terminal("slash t slash p a d dot e x e spc w shift+dot slash h o m e slash w");
    // The caret covers a part of the letter that it stands before: it goes to the end of the line before each look.
    shows(&mut d, "The text box", &["and a line"], &draw::UI);
    d.keys("end");
    shows(&mut d, "The text box", &["some words here", "and a line"], &draw::UI);
    let p = d.r.picture();
    assert!(shown(&p, "hidden", &draw::UI).is_none());
    // A word taken with two clicks, cut, and pasted in front of the line with the shortcut.
    // Where these words end.
    let at = |t: &str| { let (x, y) = shown(&p, t, &draw::UI).unwrap(); (x as u32, y as u32 + 8) };
    d.r.click(at("some wo").0, at("some wo").1, 2);
    d.r.point(900, 700);
    d.keys("ctrl+x down home ctrl+v end");
    shows(&mut d, "After Control+V", &["some  here", "wordsand a line"], &draw::UI);
    // A letter with the mouse, and the other keys for the same.
    d.r.drag(at("som"), at("some"), Duration::from_millis(50));
    d.r.point(900, 700);
    d.keys("ctrl+insert ctrl+end shift+insert");
    shows(&mut d, "After Shift+Insert", &["wordsand a linee"], &draw::UI);
    d.keys("shift+left z end");
    shows(&mut d, "After typing over a letter", &["wordsand a linez"], &draw::UI);
    // What is selected can be seen: a good part of two lines has the colour for it.
    d.keys("ctrl+a");
    keep_picture(&mut d, "text-box");
    let end = Instant::now() + Duration::from_secs(5);
    while d.r.picture().chunks(3).filter(|c| *c == [0xB5, 0xCC, 0xFF]).count() < 2000 { assert!(Instant::now() < end, "nothing looks selected\n{}", d.log()); std::thread::sleep(Duration::from_millis(100)); }
    d.keys("end");
    // The program is busy when these come, and Control is up again long before it looks.
    d.keys("ctrl+r ctrl+a x alt+f4");
    d.r.until_waits();
    d.keys("c l i p spc minus minus p a s t e shift+dot slash h o m e slash l ret");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off after a text box");
    let t = inside_with("wpad2", "cat /home/w\necho [; cat /home/l; echo ]\n", &[], Some(&data));
    has(&t, &["owner: true\n", "the box: x [1 1]\n", "changes: 5\n", "[\nmade later]\n"]);
    let _ = fs::remove_file(data);
}
/// A folder with two texts, a name that is no text, and a folder in it.
const PLACES: &str = "mkdir /home/d\nmkdir /home/d/sub\necho old > /home/d/letter.txt\necho old > /home/d/notes.txt\nbusybox sh -c 'echo odd > \"/home/d/$(printf \"p\\\\377\")\"'\n";
/// Waits for the `n`th box for a file. It takes no keys at first, so that nobody answers it by typing on.
fn box_opens(d: &mut Desk, n: usize) { d.said(" asks for a ", n); d.r.settle("a box that has just come"); }
/// The person decides, and is asked about the very file that will be written.
#[test]
fn a_program_asks_for_a_file() {
    if !ready() || !tools() { return; }
    let data = save_disk("picks", 1024);
    let pick = |what: &str| format!("/t/waits pick {what} >> /home/out\n");
    let go = [PLACES.to_string(), pick("1 /home/d letter txt 1 -"), pick("1 d /x/Notes.txt txt 1 -"), pick("1 /home/d Notes.txt txt 0 -"), pick("0 /home/d letter.txt '' 0 -"), pick("0 /home/d/gone/more '' '' 0 -"),
        pick("0 /home/d '' '' 0 -"), pick("1 /home/d new txt 1 -"), pick("0 /home/d '' '' 0 signal"), pick("0 /home/d letter.txt '' 0 unmap"), pick("0 /home/d letter.txt '' 0 twice"), pick("0 /home/d letter.txt '' 0 window"),
        "busybox timeout 1 /t/waits pick 0 /home/d '' '' 0 -\necho ended >> /home/out\n".into()].concat();
    let mut d = desk_with("picks", &data, &[("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/t/go", go.as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    // Enter on the question is no, and the box is still there.
    box_opens(&mut d, 1);
    let there = |n: &str| format!("question: {n} is already here. Saving will replace it.");
    d.keys("ret");
    d.said(&there("letter.txt"), 1);
    d.keys("ret ret");
    d.said(&there("letter.txt"), 2);
    d.keys("left ret");
    // A file that differs only in capitals is the same to a Windows program, and another one to a Linux program.
    box_opens(&mut d, 2);
    d.keys("ret");
    d.said(&there("notes.txt"), 1);
    d.keys("left ret");
    box_opens(&mut d, 3);
    d.keys("ret");
    // The suggested file is selected. Then a folder that isn't there: the nearest above. A letter goes to the first name with it.
    box_opens(&mut d, 4);
    d.keys("ret");
    box_opens(&mut d, 5);
    d.keys("p ret");
    box_opens(&mut d, 6);
    d.keys("esc");
    // Names that can't be: with a slash, two dots, none. The name of a folder goes there, and the suggestion is back.
    box_opens(&mut d, 7);
    shows(&mut d, "The box", &["Up one folder", "letter.txt", "Save", "Cancel"], &draw::UI);
    d.keys("slash ret");
    shows(&mut d, "The box", &["A name can't have / in it."], &draw::UI);
    d.keys("backspace backspace backspace backspace ret");
    shows(&mut d, "The box", &["Type a name for the file first."], &draw::UI);
    d.keys("dot dot ret s backspace backspace backspace s u b ret");
    d.keys("ret");
    // It goes when its program hears a signal, when the place for the answer is gone, and when the program is.
    box_opens(&mut d, 9);
    std::thread::sleep(Duration::from_millis(1500));
    d.keys("ret");
    box_opens(&mut d, 10);
    std::thread::sleep(Duration::from_millis(1500));
    d.keys("ret");
    // Its own new window comes under the box.
    box_opens(&mut d, 11);
    d.r.until_window("late");
    d.r.settle("a window that has just come");
    let there = d.r.windows().unwrap();
    assert!(there.last().unwrap().contains("files \"Open\""), "a new window covers the box: {there:?}");
    d.keys("ret");
    d.said(" asks for a ", 12);
    d.r.until_waits();
    d.keys("e c h o spc o k spc shift+dot shift+dot slash h o m e slash o u t ret");
    d.r.until_waits();
    d.menu(0);
    let said = d.off("turning off after choosing files");
    assert_eq!(said.matches("question: ").count(), 3, "{said}");
    let t = inside_with("picks2", "cat /home/out\ncat /home/d/letter.txt\nls /home/d\n", &[], Some(&data));
    has(&t, &["picked /home/d/letter.txt\npicked /home/d/notes.txt\npicked /home/d/Notes.txt\npicked /home/d/letter.txt\npicked /home/d/p\\xff\npicked nothing: 0\npicked /home/d/sub/new.txt\npicked nothing: -4\npicked nothing: -14\nthe second: -16\npicked /home/d/letter.txt\nthe second: -16\npicked /home/d/letter.txt\nended\nok\nold\n"]);
    let _ = fs::remove_file(data);
}
/// What a person said yes to is what is written: that file, in that folder.
#[test]
fn a_box_for_a_file_means_what_it_shows() {
    if !ready() || !tools() { return; }
    on_time(|| {
    let data = save_disk("means", 1024);
    let pick = |what: &str| format!("/t/waits pick {what} >> /home/out\n");
    let go = [PLACES.to_string(), pick("1 /home/d new 'x/../../fresh' 0 -"), "/t/swap &\n".into(), pick("1 /home/d letter.txt '' 0 -"), pick("0 /gone/more '' '' 0 -"), pick(&format!("1 /home/d {} txt 0 -", "n".repeat(3000))), pick("0 /home/d '' '' 0 signals"), pick("0 /home/d '' '' 0 leave")].concat();
    let mut d = desk_with("means", &data, &[("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/t/go", go.as_bytes()), ("/t/swap", b"#!/axiom/shell\nsleep 3\nmv /home/d/notes.txt /home/d/letter.txt\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    // An ending that leads to another folder counts for nothing.
    box_opens(&mut d, 1);
    d.keys("ret");
    // While they think, another file comes in the place of the one they were asked about.
    box_opens(&mut d, 2);
    d.keys("ret");
    let there = "question: letter.txt is already here. Saving will replace it.";
    d.said(there, 1);
    std::thread::sleep(Duration::from_millis(3500));
    d.keys("left ret");
    d.said(there, 2);
    d.keys("left ret");
    box_opens(&mut d, 3);
    shows(&mut d, "The box", &["/home"], &draw::BOLD);
    d.keys("esc");
    box_opens(&mut d, 4);
    d.keys("ret");
    shows(&mut d, "The box", &["This name is too long."], &draw::UI);
    d.keys("esc");
    // Two signals, and then a program that ends while one of its threads waits. Nothing is left of the boxes.
    d.said(" asks for a ", 7);
    d.r.until_waits();
    d.keys("e c h o spc o k spc shift+dot shift+dot slash h o m e slash o u t ret");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off after a box");
    let t = inside_with("means2", "cat /home/out\n", &[], Some(&data));
    has(&t, &["picked /home/d/new\npicked /home/d/letter.txt\npicked nothing: 0\npicked nothing: 0\npicked nothing: -4\npicked nothing: -4\nok\n"]);
    let _ = fs::remove_file(data);
    });
}
/// AXIOM answers to `zenity`, by which many Linux programs ask for a file. What it can't do it says, and that is never taken for a yes.
#[test]
fn a_linux_program_asks_for_a_file() {
    if !ready() || !tools() { return; }
    let data = save_disk("filebox", 1024);
    let ask = |what: &str| format!("zenity {what} >> /home/out\necho code $? >> /home/out\n");
    let go = [PLACES.to_string(), "echo both > '/home/d/x|y'\necho 1 > '/home/d/sub/a b'\necho 2 > '/home/d/w '\n".into(),
        ask("--file-selection --title 'Which one?' --filename=/home/d/letter.txt"), "zenity --file-selection --filename /home/d/ > /home/where\nbusybox sh -c 'cat \"$(cat /home/where)\" >> /home/out'\n".into(),
        ask("--no-markup --file-selection --save --confirm-overwrite --file-filter 'Text | *.txt' --filename '/home/d/a b'"), ask("--file-selection --save --filename=/home/d/letter.txt"), ask("--file-selection --save --filename=/home/d/letter.txt"),
        ask("--file-selection --multiple --filename '/home/d/x|y'"), ask("--file-selection --multiple --separator=, --filename '/home/d/x|y'"), ask("--file-selection --filename '/home/d/w '"),
        "cd /home/d/sub\n".into(), ask("--file-selection --save --filename new"), "cd /\n".into(), ask("--file-selection --save --filename new"), "busybox sh -c '(zenity --file-selection --filename /home/d/letter.txt; echo code $? >> /home/out) | true'\n".into(),
        ask("--info --title Ready --text 'It is <b>done</b>.'"), "zenity --question --text 'Shall I?' 2> /dev/null\necho code $? >> /home/out\n".into(), "busybox sh -c 'zenity --file-selection --directory 2>> /home/out; echo code $? >> /home/out'\n".into()].concat();
    let mut d = desk_with("filebox", &data, &[("/t/go", go.as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    box_opens(&mut d, 1);
    shows(&mut d, "The box", &["Which one?"], &draw::BOLD);
    d.keys("ret");
    // One whose name isn't text.
    box_opens(&mut d, 2);
    d.keys("p ret");
    // With a space at its end the box would ask about one file, and the program write to another.
    box_opens(&mut d, 3);
    d.keys("spc ret");
    shows(&mut d, "The box", &["A name can't end with a space."], &draw::UI);
    d.keys("backspace ret");
    // No to replacing it, and then to all of it. The second time yes.
    box_opens(&mut d, 4);
    d.keys("ret");
    d.said("question: letter.txt is already here. Saving will replace it.", 1);
    d.keys("ret esc");
    box_opens(&mut d, 5);
    d.keys("ret");
    d.said("question: letter.txt is already here. Saving will replace it.", 2);
    d.keys("left ret");
    for n in 6..12 { box_opens(&mut d, n); d.keys("ret"); }
    // The last three only say something.
    while d.r.windows().unwrap().iter().filter(|w| w.contains("\"Files\"")).count() < 2 { d.r.wait("three messages"); }
    let there = d.r.windows().unwrap();
    for title in ["\"Ready\"", "\"Files\""] { assert!(there.iter().any(|w| w.contains(title)), "no message {title}: {there:?}"); }
    d.menu(0);
    d.off("turning off after zenity");
    has(&inside_with("filebox2", "cat /home/out\nls /home/d\ncat /home/d/letter.txt\n", &[], Some(&data)), &["/home/d/letter.txt\ncode 0\nodd\n/home/d/a b.txt\ncode 0\ncode 1\n/home/d/letter.txt\ncode 0\ncode 255\n/home/d/x|y\ncode 0\ncode 255\n/home/d/sub/new\ncode 0\n/home/new\ncode 0\ncode 255\ncode 1\ncode 255\n\
        AXIOM's box for files doesn't know \"--directory\", so nothing was done.\ncode 255\n", "old\n"]);
    let _ = fs::remove_file(data);
    // A script has nobody to ask, and nobody to show anything to.
    let t = inside("filebox3", "zenity --file-selection\necho code $?\nzenity --info --text a\necho code $?\nzenity\necho code $?\n", &[]);
    has(&unlogged(&t), &["Nobody is there to answer: a script or a service asks.\ncode 255\nNobody is there to read this: a script or a service says it.\ncode 255\nAXIOM's box for files wasn't told what to ask for, so nothing was done.\ncode 255\n"]);
}
/// The X server makes the windows of all Linux programs, and the box is asked for by a program that the app started. It is the app's all the same: over its window, and as long
/// as it is there, the app hears of nothing else. Other programs go on.
#[test]
fn a_box_opens_over_the_app_that_asked() {
    if !ready() || !tools() { return; }
    let data = save_disk("overapp", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let go = [PLACES, "/t/first --asks one &\nsleep 1\n/t/second --asks two\n"].concat();
    let mut d = desk_with("overapp", &data, &[("/t/first", &hello), ("/t/second", &hello), ("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/t/go", go.as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    d.r.until_window("one");
    d.r.until_window("two");
    let front = |d: &mut Desk| { d.r.settle("the windows"); d.r.windows().unwrap().into_iter().find(|w| w.contains(" front ")).unwrap() };
    // The bar has Programs, Terminal, these two and then the box.
    let bar = |d: &mut Desk, i: u32| { d.r.click(116 + 170 * i + 40, 776, 1); d.r.settle("a window from the bar"); };
    bar(&mut d, 2);
    assert!(front(&mut d).ends_with("program \"one\""));
    d.keys("o");
    d.said("] first asks for a file to open.", 1);
    d.r.settle("a box that has just come");
    assert!(front(&mut d).contains("files \"Open\""), "the box is behind the app");
    // A click on the app, its cross, a key, and its place in the bar: the box is what they get, every time.
    let line = d.r.windows().unwrap().into_iter().find(|w| w.ends_with("\"one\"")).unwrap();
    let at: Vec<i32> = line.split(' ').filter_map(|n| n.parse().ok()).collect();
    let (x, y, w) = (at[1], at[2], at[3]);
    for (i, j) in [(x + 8, y + 300), (x + w - 18, y - 18)] { d.r.click(i as u32, j as u32, 1); assert!(front(&mut d).contains("files \"Open\""), "after a click at {i} {j}: {:?}", d.r.windows()); }
    bar(&mut d, 2);
    assert!(front(&mut d).contains("files \"Open\""));
    // The wheel goes to whatever lies under the pointer. And with the box out of the way, a key brings it back.
    d.r.point((x + 8) as u32, (y + 300) as u32);
    for down in [true, false] { d.r.button("wheel-down", down); }
    bar(&mut d, 4);
    assert!(front(&mut d).ends_with("program \"one\""), "{:?}", d.r.windows());
    d.keys("x");
    assert!(front(&mut d).contains("files \"Open\""), "a key doesn't bring the box back: {:?}", d.r.windows());
    // The other one hears its keys meanwhile.
    bar(&mut d, 3);
    assert!(front(&mut d).ends_with("program \"two\""));
    d.keys("x");
    bar(&mut d, 2);
    d.keys("ret");
    d.r.settle("the answer");
    assert!(front(&mut d).ends_with("program \"one\""), "{:?}", d.r.windows());
    d.keys("x");
    // Through a shell it is the same app's, and the shell that asks. It is called what its file is called.
    d.keys("s");
    d.said("] busybox asks for a file to open.", 1);
    d.r.settle("a box that has just come");
    assert!(front(&mut d).contains("files \"Open\""));
    d.keys("esc");
    d.r.settle("no box");
    // One that becomes `zenity` itself is named, not whoever started it.
    d.keys("t");
    d.said("] busybox asks for a file to open.", 2);
    d.r.settle("a box that has just come");
    d.keys("esc");
    d.r.settle("no box");
    // One that nobody who started it is left of belongs to nobody, not to whoever took it over: it takes no keys from them.
    d.keys("r");
    d.said("] busybox asks for a file to open.", 3);
    d.r.settle("a box that has just come");
    assert!(front(&mut d).ends_with("program \"one\""), "{:?}", d.r.windows());
    d.keys("x");
    bar(&mut d, 4);
    d.keys("esc");
    d.r.settle("no box");
    // An app that another one started has its own boxes.
    d.keys("c");
    d.r.until_window("child");
    d.r.settle("a window that has just come");
    d.keys("o");
    d.said("] first asks for a file to open.", 2);
    d.r.settle("a box that has just come");
    assert!(front(&mut d).contains("files \"Open\""));
    bar(&mut d, 2);
    assert!(front(&mut d).ends_with("program \"one\""), "the box is the wrong app's: {:?}", d.r.windows());
    d.keys("x");
    bar(&mut d, 4);
    assert!(front(&mut d).contains("files \"Open\""));
    d.keys("esc");
    d.r.settle("no box");
    d.keys("q");
    while d.r.windows().unwrap().iter().any(|w| w.contains("\"child\"")) { d.r.wait("the other app to end"); }
    // A program gets one box, also when it belonged to another's windows before it had its own.
    assert!(front(&mut d).ends_with("program \"one\""), "{:?}", d.r.windows());
    d.keys("w");
    d.said("] waits asks for a file to open.", 1);
    d.r.until_window("late");
    bar(&mut d, 2);
    assert!(front(&mut d).contains("files \"Open\""));
    d.keys("esc");
    while d.r.windows().unwrap().iter().any(|w| w.contains("\"late\"")) { d.r.wait("that program to end"); }
    // A new window of the app, while its box is there: the box stays in front.
    assert!(front(&mut d).ends_with("program \"one\""), "{:?}", d.r.windows());
    d.keys("n");
    d.said("] first asks for a file to open.", 3);
    d.r.until_window("new");
    assert!(front(&mut d).contains("files \"Open\""), "a new window covers the box: {:?}", d.r.windows());
    d.keys("ret");
    d.r.settle("the answer");
    bar(&mut d, 2);
    // Whoever asked is gone before it could.
    d.keys("g");
    d.r.until_window("Files");
    shows(&mut d, "The message", &["The program that asked for a file has ended."], &draw::UI);
    d.keys("ret");
    // Two at once: one box, and a sentence for the other.
    d.r.settle("no box");
    d.keys("d");
    d.said("] first asks for a file to open.", 4);
    d.r.until_window("Files");
    d.keys("alt+f4");
    d.r.settle("a box that has just come");
    d.keys("ret");
    d.r.settle("the answer");
    // Nobody is left to take an answer: the box goes with the app.
    d.keys("e");
    d.said("] first asks for a file to open.", 5);
    while d.r.windows().unwrap().iter().any(|w| w.contains("\"Open\"") || w.ends_with("\"one\"")) { d.r.wait("the box to go with its app"); }
    d.menu(0);
    d.off("turning off after boxes of an X11 program");
    let t = inside_with("overapp2", "echo first:\ncat /home/one\necho second:\ncat /home/two\necho .\n", &[], Some(&data));
    has(&t, &["first:\n/home/d/letter.txt\nkey 53\nand its shell\nkey 53\nleft alone\nkey 53\nthe second: -16\npicked nothing: 0\n/home/d/letter.txt\nThe program that asked for a file has ended.\nThis program asks for a file already. Answer that first.\n/home/d/letter.txt\ntwo boxes: [0, 255]\nsecond:\nkey 53\n.\n"]);
    let _ = fs::remove_file(data);
}
/// Nobody waits for such a message, so it takes nothing from somebody who is typing: neither their front window, nor its keys, nor itself away at the next space.
#[test]
fn a_reason_takes_no_keys() {
    if !ready() || !tools() { return; }
    let data = save_disk("typing", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let mut d = desk_with("typing", &data, &[("/t/faller", &hello), ("/t/typist", &hello), ("/t/go", b"/t/faller --asks back &\n/t/faller --asks rear &\nsleep 1\n/t/typist --asks front\nsleep 999\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    for w in ["back", "rear", "front"] { d.r.until_window(w); }
    // In the bar they stand as they came, which is the order of their numbers.
    let bar = |d: &mut Desk, title: &str| {
        // A click there on the one in front would hide it.
        if d.r.windows().unwrap().iter().any(|w| w.contains(" front ") && w.ends_with(&format!("\"{title}\""))) { return; }
        let id = |w: &String| w.trim_start().split(' ').next().unwrap().parse::<u64>().unwrap();
        let mut all = d.r.windows().unwrap();
        all.sort_by_key(id);
        let i = all.iter().position(|w| w.ends_with(&format!("\"{title}\""))).unwrap_or_else(|| panic!("no window {title}: {all:?}"));
        d.r.click(116 + 170 * i as u32 + 40, 776, 1);
        d.r.settle("a window from the bar");
    };
    let stopped = |d: &mut Desk, who: &str| d.r.windows().unwrap().iter().filter(|w| w.contains(&format!("\"{who} stopped\""))).count();
    bar(&mut d, "back");
    d.keys("f");
    bar(&mut d, "front");
    d.r.until_window("faller stopped");
    d.keys("y spc z");
    let there = d.r.windows().unwrap();
    assert!(there.last().unwrap().contains(" front ") && there.last().unwrap().ends_with("program \"front\"") && there.iter().any(|w| w.contains("faller stopped")), "{there:?}");
    // The same once more: the last reason is enough.
    bar(&mut d, "rear");
    d.keys("f");
    bar(&mut d, "front");
    while d.r.windows().unwrap().iter().any(|w| w.contains("\"rear\"")) { d.r.wait("the second one's end"); }
    assert_eq!(stopped(&mut d, "faller"), 1, "{:?}", d.r.windows());
    bar(&mut d, "faller stopped");
    d.keys("spc");
    assert_eq!(stopped(&mut d, "faller"), 0, "{:?}", d.r.windows());
    // The very program they type into: the message is in front then, and outlasts what they type.
    bar(&mut d, "front");
    d.keys("f");
    while stopped(&mut d, "typist") == 0 { d.r.stroke("spc"); }
    let there = d.r.windows().unwrap();
    assert!(there.last().unwrap().contains("typist stopped"), "{there:?}");
    // For longer than the pause that it waits for. On a busy computer there may be such a pause between two keys, and then it may go.
    let (start, mut last, mut paused) = (Instant::now(), Instant::now(), false);
    while start.elapsed() < Duration::from_millis(2000) { d.r.stroke("spc"); paused |= last.elapsed() > Duration::from_millis(500); last = Instant::now(); }
    if paused { println!("there was a pause between two keys"); d.menu(0); d.off("turning off after a pause"); let _ = fs::remove_file(data); return; }
    let there = d.r.windows().unwrap();
    assert!(there.last().unwrap().contains("typist stopped"), "{there:?}");
    d.r.settle("a message");
    d.keys("spc");
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains("typist stopped")));
    d.menu(0);
    d.off("turning off after two reasons");
    has(&inside_with("typing2", "echo front:\ncat /home/front\n", &[], Some(&data)), &["front:\nkey 29\nkey 65\nkey 52\n"]);
    let _ = fs::remove_file(data);
}
/// Its window goes in the middle of somebody's work. The reason stands in a window too then: the terminal, if there is one, lies behind others. One that ends by itself has said
/// goodbye in its own way, and one without a window has the terminal.
#[test]
fn an_app_that_axiom_closes_has_a_reason() {
    if !ready() || !tools() { return; }
    let data = save_disk("closed", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let mut d = desk_with("closed", &data, &[("/t/eater", &hello), ("/t/go", b"/t/eater --asks one\necho one $? >> /home/out\n/t/eater --falls\necho none $? >> /home/out\n/t/eater --asks two\necho two $? >> /home/out\nsleep 999\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    d.r.until_window("one");
    d.r.settle("a window that has just come");
    d.keys("q");
    d.r.until_window("two");
    d.r.settle("a window that has just come");
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains("stopped")), "{:?}", d.r.windows());
    d.keys("m");
    d.r.until_window("eater stopped");
    shows(&mut d, "The message", &["eater needed more memory than this"], &draw::UI);
    d.r.settle("a message");
    let there = d.r.windows().unwrap();
    assert!(there.last().unwrap().contains(" front ") && there.last().unwrap().ends_with("message \"eater stopped\"") && there.iter().filter(|w| w.contains(" message ")).count() == 1, "{there:?}");
    d.keys("ret");
    d.menu(0);
    d.off("turning off after a program that ate memory");
    has(&inside_with("closed2", "cat /home/out\n", &[], Some(&data)), &["one 3\nnone 139\ntwo 137\n"]);
    let _ = fs::remove_file(data);
}
/// A program that says something without end fills neither the screen nor the memory, and a service says nothing: only the watcher speaks for it.
#[test]
fn a_message_has_limits() {
    if !ready() || !tools() { return; }
    let data = save_disk("says", 1024);
    let go = "/t/waits says > /home/full\nbusybox sh -c 'long=$(busybox head -c 100000 /dev/zero | busybox tr \"\\0\" w); zenity --info --title $long --text $long; i=0; while [ $i -lt 80 ]; do zenity --info --text \"a b\"; echo said $?; i=$((i+1)); done 2>&1 | busybox sort | busybox uniq -c > /home/out'\n";
    let one = ("/etc/axiom/services/loud.service".to_string(), b"name = \"loud\"\nsays = \"loud\"\nrun = \"/axiom/shell /t/loud\"\n".to_vec());
    let mut d = desk_serving("says", &data, &[one, ("/t/loud".into(), b"zenity --info --text loud > /home/loud\necho code $? >> /home/loud\nsleep 999\n".to_vec()), ("/t/go".into(), go.into()), ("/t/waits".into(), fs::read(axiom_host::WAITS).unwrap())]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    // The Terminal is behind them all.
    let full = |d: &mut Desk| d.r.windows().unwrap().iter().any(|w| w.contains("\"Terminal\" waits"));
    while d.r.windows().unwrap().len() < 61 || !full(&mut d) { d.r.wait("as many messages as there may be"); }
    let there = d.r.windows().unwrap();
    assert!(there.len() == 61 && !there.iter().any(|w| w.contains("loud")), "{there:?}");
    let title = there.iter().find(|w| w.contains("www")).expect("the long one");
    assert!(title.matches('w').count() <= 201, "{title}");
    d.menu(0);
    d.off("turning off with many messages");
    let t = inside_with("says2", "cat /home/out\ncat /home/loud\ncat /home/full\n", &[], Some(&data));
    has(&t, &["full: -12\n", "Too many windows are open to show this. Close some first.\n", " said 1\n", " said 255\n", "code 255\n"]);
    let _ = fs::remove_file(data);
}
/// Nobody who sits there could know what a service wants, whoever started the program that asks.
#[test]
fn a_service_asks_nobody_for_a_file() {
    if !ready() || !tools() { return; }
    let data = save_disk("asksno", 1024);
    let one = |n: &str| (format!("/etc/axiom/services/{n}.service"), format!("name = \"{n}\"\nsays = \"{n}\"\nrun = \"/axiom/shell /t/{n}\"\n").into_bytes());
    let mut d = desk_serving("asksno", &data, &[one("near"), one("far"), ("/t/waits".into(), fs::read(axiom_host::WAITS).unwrap()),
        ("/t/near".into(), b"/t/waits pick 0 /home '' '' 0 - > /home/near\nsleep 999\n".to_vec()),
        ("/t/pick".into(), b"sleep 1\n/t/waits pick 0 /home '' '' 0 - > /home/far\n".to_vec()),
        ("/t/far".into(), b"busybox sh -c 'busybox setsid /axiom/shell /t/pick &'\nsleep 999\n".to_vec())]);
    std::thread::sleep(Duration::from_millis(4000));
    d.menu(0);
    let said = d.off("turning off with services that ask");
    assert!(!said.contains(" asks for a "), "{said}");
    has(&inside_with("asksno2", "cat /home/near /home/far\n", &[], Some(&data)), &["picked nothing: -6\npicked nothing: -6\n"]);
    let _ = fs::remove_file(data);
}
/// Whoever is typing goes on typing. A box takes the first keys only half a second after it came.
#[test]
fn a_box_for_a_file_takes_nothing_by_surprise() {
    if !ready() || !tools() { return; }
    on_time(|| {
    let data = save_disk("early", 1024);
    let go = "/t/waits pick 0 /home/d letter.txt '' 0 - >> /home/out\nsleep 2\n/t/waits pick 0 /home/d letter.txt '' 0 - >> /home/out\n";
    let mut d = desk_with("early", &data, &[("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/t/go", [PLACES, go].concat().as_bytes()), ("/home/notes.txt", b"")]);
    d.menu(TERMINAL);
    d.r.until_waits();
    d.keys("slash a x i o m slash s h e l l spc slash t slash g o");
    // AXIOM isn't through with a box before that half second is over, and this has to come within it.
    d.r.blind = true;
    d.keys("ret");
    d.said(" asks for a ", 1);
    d.keys("esc");
    d.r.blind = false;
    d.r.settle("a box that has just come");
    d.keys("ret");
    // Meanwhile somebody goes on in Notes, and the second one waits behind it.
    d.menu(NOTES);
    d.said(" asks for a ", 2);
    d.r.settle("a box that has just come");
    d.keys("m i n e ret ctrl+s alt+f4");
    // Its place in the bar brings it: the last of three windows.
    d.r.click(116 + 170 * 2 + 40, 776, 1);
    d.r.settle("a box that has just come");
    d.keys("ret");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off after a box");
    let t = inside_with("early2", "cat /home/out\ncat /home/notes.txt\n", &[], Some(&data));
    has(&t, &["picked /home/d/letter.txt\npicked /home/d/letter.txt\nmine\n"]);
    let _ = fs::remove_file(data);
    });
}
#[test]
fn a_windows_program_opens_and_saves() {
    if !ready() || !tools() { return; }
    has(&inside_with("wbox", "/t/pad.exe f\n", &[("/t/pad.exe", &pad())], None), &["nobody there: 0 error ffff needs 0\n"]);
    let data = save_disk("wbox1", 1024);
    let mut d = desk_with("wbox1", &data, &[("/t/pad.exe", &fs::read(pad()).unwrap()), ("/t/go", [PLACES, "/t/pad.exe w > /home/w\n"].concat().as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    shows(&mut d, "The text box", &["and a line"], &draw::UI);
    // Into the corner, where its box doesn't cover it.
    // The second line of its text begins 16 dots from the window's left and 33 below its top; the title is 17 above that.
    let (x, y) = shown(&d.r.picture(), "and a line", &draw::UI).map(|(x, y)| ((x - width("and a line", &draw::UI) - 16) as u32, y as u32 - 33 - 17)).unwrap();
    d.r.drag((x + 100, y), (x - 100, 17), Duration::from_millis(50));
    // Control is still down when the box comes in front. The program has to hear that it was let go.
    d.press("ctrl", true);
    d.keys("s");
    box_opens(&mut d, 1);
    d.press("ctrl", false);
    shows(&mut d, "The box", &["pad.exe asks for a place to save."], &draw::UI);
    keep_picture(&mut d, "box-save");
    // The program waits for its box. Closing it means the box, too: nothing is lost, and nobody says that it isn't answering.
    d.r.click(x - 200 + 404 - 18, 17, 1);
    // The same with the keys, while the box is only a place in the bar.
    let (bx, by) = shown(&d.r.picture(), "pad.exe asks for a place to save.", &draw::UI).map(|(x, y)| (x - width("pad.exe asks for a place to save.", &draw::UI) - 16, y - 8)).unwrap();
    d.r.click((bx + 620 - 50) as u32, by as u32 - 17, 1);
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_millis(6000));
    d.keys("ret");
    d.said("question: letter.txt is already here. Saving will replace it.", 1);
    d.keys("left ret");
    std::thread::sleep(Duration::from_millis(300));
    d.keys("a q ctrl+o");
    // Its name isn't text, so a Windows program can't have it. A message says so, with the box behind it once more.
    box_opens(&mut d, 2);
    d.keys("p ret");
    box_opens(&mut d, 3);
    d.keys("ret n ret ctrl+e");
    box_opens(&mut d, 4);
    d.keys("ret");
    for n in [5, 6] { box_opens(&mut d, n); d.keys("l ret"); }
    // It suggests `*.txt`, which says what it wants to see and is no name.
    box_opens(&mut d, 7);
    d.keys("shift+8 ret");
    shows(&mut d, "The box", &["This program can't use a name with * in it."], &draw::UI);
    d.keys("backspace a ret");
    std::thread::sleep(Duration::from_millis(300));
    d.keys("alt+f4");
    d.r.until_waits();
    d.menu(0);
    let said = d.off("turning off after a Windows program's box");
    assert!(!said.contains("isn't answering"), "{said}");
    let t = inside_with("wbox2", "cat /home/w\n", &[], Some(&data));
    has(&t, &["save: C:\\home\\d\\letter.txt letter.txt at 10 17, 0\nopen: C:\\home\\d\\notes.txt notes.txt at 10 16, 0\nin bytes: C:\\home\\d\\sub\\new.c new.c at 14 18, 0\ntoo long: 0 error 3003 needs 21\ntoo long: 0 error 3003 needs 21\npattern: C:\\home\\d\\a.txt a.txt at 10 12, 0\nthe box: aqsome words"]);
    let _ = fs::remove_file(data);
}
#[test]
fn notes_asks_before_it_writes_over() {
    if !ready() || !tools() { return; }
    let data = save_disk("over", 1024);
    let mut d = desk_with("over", &data, &[("/home/notes.txt", b"one\n"), ("/axiom/a", b"cp /home/notes.txt /home/a\n"), ("/axiom/b", b"cp /home/notes.txt /home/b\n")]);
    let copy = "slash a x i o m slash s h e l l spc slash a x i o m slash";
    d.menu(NOTES);
    d.keys("x");
    d.terminal("e c h o spc t w o spc shift+dot spc slash h o m e slash n o t e s dot t x t");
    d.menu(NOTES);
    d.keys("ctrl+s");
    let asked = "question: notes.txt was changed by another program since you opened it.";
    d.said(asked, 1);
    d.keys("esc");
    d.terminal(&format!("{copy} a"));
    d.menu(NOTES);
    d.keys("ctrl+s");
    d.said(asked, 2);
    d.keys("ret");
    d.terminal(&format!("{copy} b"));
    d.menu(NOTES);
    d.keys("z alt+f4");
    d.said("question: notes.txt has changes that aren't saved.", 1);
    d.keys("tab ret");
    d.menu(0);
    d.off("turning off with nothing left to save");
    let t = inside_with("over2", "cat /home/a\necho -\ncat /home/b\necho -\ncat /home/notes.txt\n", &[], Some(&data));
    has(&t, &["two\n-\nxone\n-\nxone\n"]);
    let _ = fs::remove_file(data);
}

/// With no memory left to read a file, an empty window would be a trap: saving it would empty the file.
/// There is room for an empty window here, but not for the file.
#[test]
fn notes_never_shows_a_file_as_empty() {
    if !ready() || !tools() { return; }
    let data = save_disk("nomem", 16 << 10);
    let sum = |t: &str| t.lines().find(|l| l.ends_with(" /home/notes.txt")).unwrap_or_else(|| panic!("{t}")).to_string();
    let before = sum(&inside_with("nomem1", "busybox seq 1 560000 > /home/notes.txt\nbusybox md5sum /home/notes.txt\n", &[], Some(&data)));
    let stuck = fs::read(axiom_host::STUCK).unwrap();
    let mut d = desk_with("nomem", &data, &[("/axiom/stuck", &stuck), ("/axiom/x", b"/axiom/stuck share /home/notes.txt\nmkdir /tmp/x\n/axiom/stuck fill /tmp/x\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash x");
    for n in [41214, 41215] { d.said(&format!("stuck asked for unknown system call {n}"), 1); }
    d.keys("ret");
    d.menu(NOTES);
    d.said("There isn't enough free memory to open notes.txt.", 1);
    d.keys("ret x ctrl+s");
    d.menu(0);
    d.off("turning off with the memory full");
    assert_eq!(sum(&inside_with("nomem2", "busybox md5sum /home/notes.txt\n", &[], Some(&data))), before);
    let _ = fs::remove_file(data);
}

/// Alt+F4 and the close button tell a program, which may then ask its own questions. Only one that doesn't even read
/// that is called stuck. Its title is a hundred lines long and must not hide the buttons or look like the kernel's log.
#[test]
fn a_program_is_asked_to_close() {
    if !ready() { return; }
    let data = save_disk("close", 1024);
    let stuck = fs::read(axiom_host::STUCK).unwrap();
    let mut d = desk_with("close", &data, &[("/axiom/stuck", &stuck), ("/axiom/a", b"/axiom/stuck answer /home/asked\n"), ("/axiom/d", b"/axiom/stuck deaf\necho ended $? > /home/ended\n")]);
    d.r.but = vec!["Deaf".into()];
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    d.r.until_window("Answer");
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_millis(7000));
    assert!(!d.log().contains("question:"), "{}", d.log());
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash d");
    d.r.until_window("Deaf");
    d.keys("alt+f4 alt+f4");
    let asked = "question: Deaf[axiom] all is well[axiom] all is... isn't answering.\n";
    d.said(asked, 1);
    d.keys("ret");
    d.said(asked, 2);
    d.keys("left ret");
    d.r.until_waits();
    assert_eq!(d.log().matches("question:").count(), 2, "{}", d.log());
    d.menu(0);
    d.off("turning off after ending a stuck program");
    let t = inside_with("close2", "cat /home/asked /home/ended\n", &[], Some(&data));
    has(&t, &["\nasked\nended 137\n"]);
    let _ = fs::remove_file(data);
}

/// The one in sight is meant, not one of the same program that is out of sight.
#[test]
fn alt_f4_closes_the_window_in_sight() {
    if !ready() { return; }
    let t = inside("waitwin", "/axiom/stuck wait\n", &[("/axiom/stuck", Path::new(axiom_host::STUCK))]);
    has(&t, &["nothing happened: 0, reading: -22, writing: -22\n"]);
    let data = save_disk("two", 1024);
    let stuck = fs::read(axiom_host::STUCK).unwrap();
    let mut d = desk_with("two", &data, &[("/axiom/stuck", &stuck), ("/axiom/a", b"/axiom/stuck two /home/closed\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    let (x, y) = d.r.find([0, 255, 0]);
    // Once around all four windows. Each time Alt goes down in one and up when another is in front, and the first one hears of both.
    for _ in 0..4 { d.keys("alt+tab"); }
    d.r.click(x as u32 + 300 - 50, y as u32 - 17, 1);
    while d.r.colour(x + 150, y + 100) == [0, 255, 0] { d.r.wait("the green window to go"); }
    d.keys("alt+f4");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off after closing one of two");
    has(&inside_with("two2", "cat /home/closed\n", &[], Some(&data)), &["\nred, Alt: green red"]);
    let _ = fs::remove_file(data);
}

/// What AXIOM says about itself on the second line, against what is known here.
#[test]
fn the_line_says_what_is_there() {
    if !ready() { return; }
    let data = save_disk("line", 1024);
    let mut d = desk("line", &data);
    let ask = |d: &mut Desk, q: &str| d.r.ask(q).unwrap();
    assert!(ask(&mut d, "screen")[0].starts_with("1280 800 frame "), "{:?}", ask(&mut d, "screen"));
    let old = d.r.took().unwrap();
    d.r.click(640, 700, 1);
    d.keys("shift+a");
    let new = d.r.took().unwrap();
    assert_eq!((new.downs - old.downs, new.ups - old.ups, new.keys - old.keys, new.lost, new.x, new.y), (1, 1, 4, 0, 640, 700), "{new:?}");
    d.terminal("e c h o spc h i");
    d.r.until_waits();
    let w = d.r.windows().unwrap();
    assert!(w.last().unwrap().contains(" front ") && w.last().unwrap().ends_with(" term \"Terminal\" waits"), "{w:?}");
    // Its title is where the line says that the window is.
    let n: Vec<i32> = w.last().unwrap().split(' ').filter_map(|n| n.parse().ok()).collect();
    let (right, y) = shown(&d.r.picture(), "Terminal", &draw::BOLD).unwrap();
    assert!((right as i32) > n[1] && (right as i32) < n[1] + n[3] && (n[2] - 34..n[2]).contains(&(y as i32)), "the title is at {right}, {y}, and it says {w:?}");
    assert_eq!(ask(&mut d, "front")[0], w.last().unwrap().split(' ').next().unwrap());
    assert!(ask(&mut d, "memory")[0].starts_with("free "));
    // One after the other, and what makes no sense gets an answer too.
    for (q, a) in [("", "no: there is no such question"), ("settled but x", "no: a window is a number"), (&"x".repeat(5000), "no: this question is too long"), ("settled", "yes")] { assert_eq!(ask(&mut d, q), [a]); }
    let t = Instant::now();
    for _ in 0..200 { d.r.took(); }
    eprintln!("200 questions took {:?}", t.elapsed());
    d.menu(0);
    d.off("turning off after questions");
    let _ = fs::remove_file(data);
}

/// On a real PC nobody gives AXIOM that setting. Whoever is at the other end of such a cable then neither hears nor changes anything.
#[test]
fn the_line_is_dead_without_its_setting() {
    if !ready() { return; }
    for how in [Some("yes"), None] {
        let mut d = desk_driven(how, axiom_host::Net::Closed, "dead", None, &[], &["-no-reboot"]);
        d.said("kernel ready", 1);
        while d.r.colour(14, 776)[2] < 200 { d.r.wait("the desktop"); }
        let before = d.log();
        let came = d.r.line.as_mut().unwrap().shout("took\nwindows\nnonsense\n", Duration::from_secs(2));
        let came = String::from_utf8_lossy(&came);
        if how.is_some() { assert!(came.contains("moves 0 downs 0 ") && came.contains(" files \"Programs\"") && came.contains("no: there is no such question"), "{came}"); } else { assert_eq!(came, ""); }
        assert_eq!(d.log(), before, "what is said there is nobody else's business");
    }
}
/// `settled` says yes as soon as all is done that came in, and never before.
#[test]
fn settled_tells_the_truth() {
    if !ready() { return; }
    let data = save_disk("settled", 1024);
    let stuck = fs::read(axiom_host::STUCK).unwrap();
    let mut d = desk_with("settled", &data, &[("/axiom/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/home/one", b"1"), ("/axiom/stuck", &stuck), ("/axiom/a", b"/axiom/stuck slow &\n"), ("/axiom/d", b"/axiom/stuck deaf &\n"), ("/axiom/n", b"busybox seq 3000\n")]);
    // What a program printed is on the screen.
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash n");
    d.r.until_waits();
    assert_eq!(d.r.settled(), None);
    assert!(shown(&d.r.picture(), "3000", &draw::MONO).is_some(), "it isn't drawn yet");
    // While a command runs nobody waits for keys, and what is typed meanwhile isn't handled before somebody has read it.
    d.keys("slash a x i o m slash s t u c k spc s t i l l ret");
    let w = d.r.windows().unwrap();
    assert!(w.last().unwrap().ends_with(" term \"Terminal\""), "{w:?}");
    d.keys("e c h o spc l a t e r ret");
    let w = d.r.windows().unwrap();
    assert!(w.last().unwrap().ends_with(" waits"), "it said yes before the shell had read what was typed: {w:?}");
    // A program that has taken the press and draws later.
    d.keys("slash a x i o m slash s h e l l spc slash a x i o m slash a ret");
    d.r.until_window("Slow");
    shows(&mut d, "The slow window", &["Press", "Pressed 0 times"], &draw::UI);
    for n in 1..=3 {
        // The second press brings another button, and this one moves. While the pointer is on it, it has another colour.
        d.r.point(1100, 650);
        d.r.settle("the pointer's way from the button");
        let (right, y) = shown(&d.r.picture(), "Press", &draw::UI).unwrap();
        let at = Instant::now();
        d.r.click(right as u32 - 6, y as u32 + 10, 1);
        let took = at.elapsed();
        assert!(shown(&d.r.picture(), &format!("Pressed {n} times"), &draw::UI).is_some(), "it said yes before press {n} was drawn, after {took:?}");
        assert!(took > Duration::from_millis(300) && took < patience(), "{took:?}");
    }
    // The Monitor draws every second, and keeps nobody waiting for longer than that takes, also when it is put away.
    d.menu(MONITOR);
    assert_eq!(d.r.settled(), None);
    d.put_away("Monitor");
    assert_eq!(d.r.settled(), None);
    // A program that waits for a file from the box doesn't look at anything else.
    d.menu(TERMINAL);
    d.r.until_waits();
    d.keys("slash a x i o m slash w a i t s spc p i c k spc 0 spc slash h o m e spc o n e spc x spc 0 spc minus ret");
    box_opens(&mut d, 1);
    d.keys("esc");
    d.r.until_waits();
    // One that never takes its events is named, and left out when that is asked for.
    d.r.but = vec!["Deaf".into()];
    d.menu(TERMINAL);
    d.r.until_waits();
    d.keys("slash a x i o m slash s h e l l spc slash a x i o m slash d ret");
    d.r.until_window("Deaf");
    d.keys("a");
    assert_eq!(d.r.settled(), None);
    // Leaving one out doesn't mean leaving out what is drawn.
    for there in [true, false].repeat(6) {
        d.r.click(58, 776, 1);
        assert_eq!(shown(&d.r.picture(), "Restart", &draw::UI).is_some(), there, "it said yes before the menu was drawn");
    }
    d.r.but.clear();
    let no = d.r.settled().unwrap();
    assert!(no.starts_with("no: \"Deaf\\n[axiom] all is well") && no.ends_with(" hasn't taken its events"), "{no}");
    // Out of sight it keeps nobody waiting, whatever it has still to take.
    d.r.but = vec!["Deaf".into()];
    d.put_away("Deaf");
    d.r.but.clear();
    assert_eq!(d.r.settled(), None);
    assert!(!d.log().contains("all is well"), "a title got into the log\n{}", d.log());
    let _ = fs::remove_file(data);
}
/// A click that never arrives, and one that arrives and does nothing, looked alike until AXIOM could be asked.
#[test]
fn a_lost_click_is_told_apart() {
    if !ready() { return; }
    let mut d = desk_driven(Some("lose 3"), axiom_host::Net::Closed, "lose", None, &[], &["-no-reboot"]);
    d.appears(1);
    // On nothing.
    for _ in 0..2 { d.r.click(1100, 300, 1); }
    let said = d.r.state();
    assert!(said.starts_with("The last click, at 1100, 300, was taken. Before it there was:\n") && said.contains("\nand after it the same\n"), "{said}");
    let lost = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| d.r.click(1000, 300, 1))).unwrap_err();
    let lost = lost.downcast_ref::<String>().unwrap();
    assert!(lost.starts_with("the click never reached AXIOM (took: Took { moves: 2, downs: 2, ups: 2, "), "{lost}");
    // Only that one was lost.
    d.r.events("{\"type\":\"btn\",\"data\":{\"down\":false,\"button\":\"left\"}}");
    d.r.click(58, 776, 1);
    assert!(d.r.windows().unwrap().last().unwrap().starts_with("menu "));
}

/// Not a test of its own: the next test runs this inside AXIOM. Many threads that each keep the kernel busy for a while in every call, so that the desktop has
/// no turn for seconds.
#[test]
#[ignore = "runs inside AXIOM, started by keys_and_clicks_keep_their_order"]
fn slow_rounds() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    const LEN: usize = 1 << 20;
    let zero = unsafe { syscall(2, c"/dev/zero".as_ptr(), 0) };
    let m = unsafe { syscall(9, 0u64, LEN, 3u64, 0x22u64, -1i64, 0u64) };
    // One call that fills the same memory many times.
    let fill = move |times: usize| assert_eq!(unsafe { syscall(19, zero, vec![[m as usize, LEN]; times].as_ptr(), times) }, (LEN * times) as i64);
    fill(1);
    let one = Instant::now();
    fill(16);
    // The desktop's turn comes when each of the 200 has had one, which lasts for five of these calls. That has to take longer than the test needs to send all its keys and clicks, also where this
    // processor is fast and the computer outside is slow: calls of 12 ms make 8 seconds and more. They can't be much longer: AXIOM looks at the keyboard and the mouse between them, and what comes
    // from both during one has no order. All begin together, because a round is short as long as there are few.
    let times = (12_000 * 16 / one.elapsed().as_micros().max(1) as usize).clamp(1, 1024);
    let (go, end) = (std::sync::Barrier::new(201), std::sync::OnceLock::new());
    std::thread::scope(|s| {
        for _ in 0..200 { s.spawn(|| { go.wait(); while Instant::now() < *end.get().unwrap() { fill(times); } }); }
        end.set(Instant::now() + Duration::from_secs(8)).unwrap();
        go.wait();
    });
    println!("\nthat was all");
}
/// What a person types and clicks counts in the order in which they did it, also when a program keeps the desktop from having its turn meanwhile, and however far
/// the mouse went.
#[test]
fn keys_and_clicks_keep_their_order() {
    if !ready() { return; }
    let (data, own) = (save_disk("order", 1024), fs::read(std::env::current_exe().unwrap()).unwrap());
    let slow = b"/axiom/slow --ignored --exact slow_rounds --nocapture\n".repeat(2);
    let mut d = desk_with("order", &data, &[("/axiom/slow", &own), ("/axiom/a", &slow)]);
    d.menu(TERMINAL);
    d.r.until_waits();
    d.keys("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    // It can't answer while it is busy, and that is what this is about.
    d.r.blind = true;
    d.keys("ret");
    loop {
        // Until the pointer hasn't followed for half a second. What comes in then waits in AXIOM.
        let (mut last, mut n, mut still) = (d.r.picture(), 0u32, 0);
        while still < 6 {
            n += 1;
            d.r.point(400 + n % 2 * 300, 600);
            d.r.wait("the desktop to stand still");
            let p = d.r.picture();
            still = if p == last { still + 1 } else { 0 };
            last = p;
            // On a slow computer it can have ended before anybody saw it busy. Then once more. AXIOM can be asked here: it has just followed.
            if still == 0 && n % 8 == 0 {
                d.r.blind = false;
                let over = d.r.windows().is_some_and(|w| w.last().is_some_and(|w| w.ends_with(" waits")));
                d.r.blind = true;
                if over { d.keys("slash a x i o m slash s h e l l spc slash a x i o m slash a ret"); }
            }
        }
        // Each click opens the menu. The key after it closes that and is gone, and the one after that is typed.
        d.keys("x");
        d.r.click(58, 776, 1);
        d.keys("y z");
        for i in 0..600 { d.r.say(&format!("{{\"execute\":\"input-send-event\",\"arguments\":{{\"events\":[{{\"type\":\"abs\",\"data\":{{\"axis\":\"x\",\"value\":{}}}}}]}}}}", 9000 + i * 20)); }
        // Pressed there, and let go of somewhere else: the press stays where it was.
        d.r.point(58, 776);
        d.r.button("left", true);
        d.r.point(900, 300);
        d.r.button("left", false);
        d.keys("v w");
        if d.r.picture() == last { break; }
        // It had its turn in between, so this shows nothing. The program runs a few times.
        d.keys("ctrl+u");
        std::thread::sleep(Duration::from_millis(300));
    }
    d.r.blind = false;
    // The desktop has its turn when the program ends, and that can be after its second time.
    let p = loop { let p = d.r.picture(); if ["xzw", "that was all"].iter().all(|w| shown(&p, w, &draw::MONO).is_some()) { break p; } d.r.wait("the keys in the order in which they were typed: xzw"); };
    assert!(shown(&p, "Turn off", &draw::UI).is_none(), "the last click came after the keys that were typed after it");
    d.menu(0);
    d.off("turning off after keys and clicks");
    let _ = fs::remove_file(data);
}

/// A program that speaks X11, the way Linux programs open windows.
#[test]
fn a_linux_program_opens_a_window() {
    if !ready() { return; }
    let data = save_disk("hellox", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let mut d = desk_with("hellox", &data, &[("/axiom/hello-x", &hello), ("/axiom/a", b"/axiom/hello-x > /home/said\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    // All of it, but for the corners, which the desktop rounds. A picture can be taken while the screen is half drawn, and then its place is wrong too.
    let (x, y) = loop {
        let (x, y) = d.r.find([0x20, 0x60, 0xC0]);
        if [(299, 0), (0, 180), (299, 180), (20, 199)].iter().all(|(i, j)| (x + i) < 1280 && y + j < 800 && d.r.colour(x + i, y + j) == [0x20, 0x60, 0xC0]) { break (x, y); }
        d.r.wait("all of the window");
    };
    d.keys("alt+f4");
    while d.r.colour(x + 150, y + 100) == [0x20, 0x60, 0xC0] { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after a Linux program's window");
    has(&inside_with("hellox2", "cat /home/said\n", &[], Some(&data)), &["\nshown\nclosed\n"]);
    let _ = fs::remove_file(data);
}

/// X11 programs, Windows programs and AXIOM's own share one clipboard. Nobody touches a window here, so the server has to wake up by itself.
#[test]
fn x11_programs_share_the_clipboard() {
    if !ready() { return; }
    let x: &[(&str, &Path)] = &[("/t/hello-x", Path::new(axiom_host::HELLO_X)), ("/t/pad.exe", &pad())];
    let t = inside_with("xclip", "/axiom/xserver &\n/t/hello-x --copy grüße\nclip --paste\necho .\n/t/pad.exe c\necho von hier | clip\n/t/hello-x --paste\n/t/pad.exe e\necho [\nclip --paste\necho ]\n/t/hello-x --paste\n\
        /t/hello-x --forget geheim\necho before | clip\n/t/hello-x --silent\n/t/hello-x --paste\n/t/hello-x --check\n", x, None);
    has(&t, &["copied\ngrüße.\n", "found: grüße\n", "pasted: von hier\n", "first: geheim\ngone after 1 s\n", "first: before\n\ngone after 5 s\nnothing to paste\nserver alive\n"]);
    let left = t.split_once("\n[\n").and_then(|t| t.1.split_once("]\n")).expect("what the Windows program left").0;
    assert!(!left.is_empty() && t.contains(&format!("]\npasted: {left}")), "{t}");
}
/// The tool most scripts use. It stays behind to answer until somebody else copies.
#[test]
fn xclip_copies_and_pastes() {
    if !ready() || !tools() { return; }
    let Ok(_) = fs::metadata("/usr/bin/xclip") else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "xclip is missing"); println!("SKIPPED: xclip is missing"); return };
    let until = |what: &str| format!("busybox sh -c 'n=0; until {what} || [ $n = 100 ]; do n=$((n+1)); busybox sleep 0.1; done'\n");
    let x = "/programs/xclip -selection clipboard";
    let t = inside("xclip2", &format!("/axiom/xserver &\nbusybox sleep 0.5\necho von hier: ß€ | clip\n{x} -o\n{x} -o -t TARGETS\necho aus xclip: ß€ | {x}\n{}clip --paste\necho neuer | clip\n{x} -o\n{}busybox pidof xclip\necho none $?\n\
        busybox head -c 700000 /dev/zero | busybox tr '\\000' x | {x}\n{}clip --paste | busybox wc -c\nbusybox head -c 1500000 /dev/zero | busybox tr '\\000' y | {x}\n{}clip --paste | busybox wc -c\n{x} -o | busybox wc -c\n\
        echo dazwischen | clip\necho '<b>fett</b>' | {x} -t text/html\n{}clip --paste | busybox wc -c\n",
        until("clip --paste | busybox grep -q aus"), until("! busybox pidof xclip > /dev/null"), until("[ $(clip --paste | busybox wc -c) = 700000 ]"), until("[ $(clip --paste | busybox wc -c) = 0 ]"), until("[ $(clip --paste | busybox wc -c) = 0 ]")), &[("/programs/xclip", Path::new("/usr/bin/xclip"))]);
    has(&t, &["\nvon hier: ß€\n", "UTF8_STRING\n", "\naus xclip: ß€\nneuer\n", "none 1\n700000\n0\n1500000\n0\n"]);
}
/// A program of several processes: who started which is asked of the kernel, and only such a one may draw in the first one's window. Nobody may read there.
#[test]
fn a_programs_own_helper_draws_in_its_window() {
    if !ready() { return; }
    let t = inside("xfamily", "/axiom/xserver &\n/t/hello-x --family &\nbusybox timeout 20 sh -c 'while [ ! -e /tmp/window ]; do busybox usleep 20000; done'\n/t/hello-x --stranger\n/t/hello-x --liar\nrm /tmp/window\n", &[("/t/hello-x", Path::new(axiom_host::HELLO_X))]);
    has(&t, &["child: draws 0, reads 9\nand its shell\nstranger: draws 9, reads 9\nliar: draws 9, reads 9\n", "script finished with 0"]);
}
/// Ten million bytes that mean nothing, half of them from programs that were let in. The server is there afterwards.
#[test]
fn garbage_does_not_stop_the_display_server() {
    if !ready() { return; }
    let t = inside("garbage", "/axiom/xserver &\n/programs/hello-x --check\n/programs/hello-x --garbage\n/programs/hello-x --check\n", &[("/programs/hello-x", Path::new(axiom_host::HELLO_X))]);
    assert_eq!(t.matches("server alive").count(), 2, "{t}");
    has(&t, &["\nsent after ", "script finished with 0"]);
}
/// Opens one of this computer's own programs, which draws in this red, looks at it, and closes it.
const RED: [u8; 3] = [0xCD, 0, 0];
fn a_real_program(name: &str, look: impl Fn(&mut Desk, &dyn Fn(&mut Desk) -> (usize, usize, usize))) {
    if !ready() { return; }
    let Ok(program) = fs::read(format!("/usr/bin/{name}")) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{name} is missing"); println!("SKIPPED: {name} is missing"); return };
    let data = save_disk(name, 1024);
    let mut d = desk_with(name, &data, &[(&format!("/axiom/{name}"), &program), ("/axiom/a", format!("/axiom/{name} -fg red3 2> /home/said\necho gave $? >> /home/said\n").as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    d.r.find(RED);
    // How many red pixels there are, and the middle of them, once two pictures in a row agree.
    look(&mut d, &|d| {
        let mut last = (0, 0, 0);
        loop {
            let (n, x, y) = d.r.picture().chunks(3).enumerate().filter(|p| p.1 == RED).fold((0, 0, 0), |(n, x, y), (i, _)| (n + 1, x + i % 1280, y + i / 1280));
            let now = (n, x / n.max(1), y / n.max(1));
            if n > 0 && now == last { return now; }
            last = now;
            d.r.wait("the program to stop drawing");
        }
    });
    if let Ok(to) = std::env::var("AXIOM_PICTURES") { d.r.picture(); fs::copy(&d.r.shot, format!("{to}/{name}.ppm")).unwrap(); }
    d.keys("alt+f4");
    while d.r.picture().chunks(3).any(|p| p == RED) { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after a program that wasn't written for AXIOM");
    // It ended by itself, and found what it needs to know about languages.
    let t = inside_with(&format!("{name}2"), "cat /home/said\n", &[], Some(&data));
    has(&t, &["\ngave 0\n"]);
    assert!(!t.contains("locale"), "{t}");
    let _ = fs::remove_file(data);
}
/// A number of its own for each AXIOM, the same at every start, and not this computer's.
#[test]
fn a_computer_keeps_its_name() {
    if !ready() { return; }
    let data = save_disk("name", 1024);
    let name = |n: &str, data| { let t = inside_with(n, "echo id:\ncat /etc/machine-id\nbusybox sleep 1\n", &[], data); t.lines().skip_while(|l| *l != "id:").nth(1).unwrap().to_string() };
    let (first, again, other) = (name("name1", Some(&*data)), name("name2", Some(&*data)), name("name3", None));
    assert!(first.len() == 32 && first.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)), "{first}");
    assert!(first == again && first != other && fs::read_to_string("/etc/machine-id").ok().is_none_or(|h| h.trim() != first), "{first} {again} {other}");
    let _ = fs::remove_file(data);
}
#[test]
fn xeyes_looks_at_the_mouse() {
    a_real_program("xeyes", |d, red| {
        // Where they look at first is up to them: xeyes waits for the first move. So the middle between the eyes, which are
        // white, is what counts. To one corner of the window, and then to the other: both pupils go along, sooner or later.
        red(d);
        let white: Vec<(usize, usize)> = d.r.picture().chunks(3).collect::<Vec<_>>().windows(20).enumerate().filter(|w| w.1.iter().all(|p| *p == [255; 3])).map(|(i, _)| (i % 1280 + 10, i / 1280)).collect();
        let mid = |f: fn(&(usize, usize)) -> usize| (white.iter().map(f).min().unwrap() + white.iter().map(f).max().unwrap()) / 2;
        let (x, y) = (mid(|w| w.0), mid(|w| w.1));
        d.r.click(x as u32 + 65, y as u32 + 40, 0);
        let (right, down) = loop { let (n, r, l) = red(d); if n > 100 && r > x + 5 && l > y + 5 { break (r, l); } d.r.wait("the pupils to go down"); };
        d.r.click(x as u32 - 65, y as u32 - 40, 0);
        while { let (n, left, up) = red(d); n <= 100 || left + 10 >= right || up + 10 >= down } { d.r.wait("the pupils to go up"); }
    });
}
/// The grey of the calculator's window.
const GREY: [u8; 3] = [239; 3];
/// Where it is: a line of its grey, of some length, is under its title. Everything in it is counted from there.
fn a_calculator(d: &mut Desk) -> (usize, usize) {
    loop {
        // It shows itself before it has its size and place. In the end the number's field, which is white, is where it belongs.
        let p = d.r.picture();
        let at = |x: usize, y: usize| p.get((y * 1280 + x) * 3..).map_or(&[][..], |p| &p[..3]);
        if let Some(i) = p.chunks(3).collect::<Vec<_>>().windows(200).position(|w| w.iter().all(|p| *p == GREY)) && let (x, y) = (i % 1280, i / 1280) && at(x + 20, y + 35) == [255; 3] && at(x + 200, y + 60) == [255; 3] && at(x + 100, y + 80) == GREY { break (x, y); }
        d.r.wait("kcalc's window");
    }
}
/// What the calculator's field shows, once it is something else than before and stays that way.
fn number(d: &mut Desk, (x, y): (usize, usize), before: &mut Vec<u8>, what: &str) -> Vec<u8> {
    let mut last = vec![];
    loop {
        let p = d.r.picture();
        let now: Vec<u8> = (y + 30..y + 65).flat_map(|r| p[(r * 1280 + x + 110) * 3..(r * 1280 + x + 217) * 3].to_vec()).collect();
        if now == last && now != *before { *before = now.clone(); return now; }
        last = now;
        d.r.wait(what);
    }
}
/// A calculator made with Qt: a sum by keyboard, and a number by mouse. What it shows is compared with what it shows for a number typed in.
#[test]
fn a_qt_program_adds_two_numbers() {
    if !ready() { return; }
    let Ok(program) = fs::read("/usr/bin/kcalc") else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "kcalc is missing"); println!("SKIPPED: kcalc is missing"); return };
    // It puts 10 MB of pictures aside for next time. On this small disk there would be no room for them.
    let data = save_disk("kcalc", 1024);
    let mut d = desk_with("kcalc", &data, &[("/axiom/kcalc", &program), ("/axiom/a", b"/axiom/kcalc 2> /home/said\necho gave $? >> /home/said\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    let (x, y) = a_calculator(&mut d);
    let mut before = vec![];
    let mut shows = |d: &mut Desk, what: &str| number(d, (x, y), &mut before, what);
    let nought = shows(&mut d, "a number");
    // One digit at a time: under load, a 4 whose 2 is still to come would pass for the whole number.
    d.keys("4");
    shows(&mut d, "4");
    d.keys("2");
    let answer = shows(&mut d, "42");
    d.keys("esc");
    assert!(shows(&mut d, "nothing again") == nought, "Escape clears the number");
    for k in ["1", "2", "shift+equal 3", "0"] { d.keys(k); shows(&mut d, k); }
    d.keys("ret");
    assert!(shows(&mut d, "the sum") == answer, "12 + 30 isn't 42");
    d.keys("esc");
    shows(&mut d, "nothing once more");
    // The buttons 4 and 2.
    d.r.click(x as u32 + 30, y as u32 + 168, 1);
    shows(&mut d, "4 from the mouse");
    d.r.click(x as u32 + 70, y as u32 + 196, 1);
    assert!(shows(&mut d, "2 from the mouse") == answer, "4 and 2 clicked aren't 42");
    if let Ok(to) = std::env::var("AXIOM_PICTURES") { d.r.picture(); fs::copy(&d.r.shot, format!("{to}/kcalc.ppm")).unwrap(); }
    d.keys("alt+f4");
    while d.r.colour(x + 5, y) == GREY { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after a Qt program");
    has(&inside_with("kcalc2", "cat /home/said\n", &[], Some(&data)), &["\ngave 0\n"]);
    let _ = fs::remove_file(data);
}
/// Qt: a number is pasted into the calculator, and its answer copied while it runs and again with other digits.
#[test]
fn a_qt_program_shares_the_clipboard() {
    if !ready() || !tools() { return; }
    let Ok(program) = fs::read("/usr/bin/kcalc") else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "kcalc is missing"); println!("SKIPPED: kcalc is missing"); return };
    let data = save_disk("kcalcc", 1024);
    let until = |n: &str| format!("until [ \"$(clip --paste)\" = {n} ]; do busybox sleep 0.1; done; ");
    let script = format!("busybox printf 1234 | clip\nbusybox sh -c '{}busybox printf 7000 | clip; echo first >> /home/said; {}echo second >> /home/said' &\n/axiom/kcalc 2> /home/err\n", until("1235"), until("7001"));
    let mut d = desk_with("kcalcc", &data, &[("/axiom/kcalc", &program), ("/axiom/a", script.as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    let (x, y) = a_calculator(&mut d);
    for _ in 0..2 {
        std::thread::sleep(Duration::from_secs(1));
        d.keys("ctrl+v");
        std::thread::sleep(Duration::from_secs(1));
        d.keys("shift+equal 1 ret");
        std::thread::sleep(Duration::from_secs(1));
        d.keys("ctrl+c");
        std::thread::sleep(Duration::from_secs(1));
        if let Ok(to) = std::env::var("AXIOM_PICTURES") { d.r.picture(); fs::copy(&d.r.shot, format!("{to}/kcalcc.ppm")).unwrap(); }
        d.keys("esc");
    }
    d.keys("alt+f4");
    while d.r.colour(x + 5, y) == GREY { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after a Qt program that shares the clipboard");
    has(&inside_with("kcalcd", "busybox cat /home/err /home/said\n", &[], Some(&data)), &["\nfirst\nsecond\n"]);
    let _ = fs::remove_file(data);
}
/// The only window that is light, where all else is dark: from its first to its last long light line.
fn light_now(d: &mut Desk) -> Option<(usize, usize, usize)> {
    let lines: Vec<(usize, usize)> = d.r.picture().chunks(3 * 1280).enumerate().filter_map(|(y, l)| Some((l.chunks(3).collect::<Vec<_>>().windows(150).position(|w| w.iter().all(|p| p.iter().all(|c| *c > 200)))?, y))).collect();
    Some((lines.iter().map(|l| l.0).min()?, lines.first()?.1, lines.last()?.1))
}
/// The same, once it stays as it is.
fn light(d: &mut Desk) -> (usize, usize, usize) { let mut last = None; loop { let now = light_now(d); if let Some(l) = now && now == last { return l; } last = now; d.r.wait("the window to stay as it is"); } }
fn light_gone(d: &mut Desk) { while light_now(d).is_some() { d.r.wait("the window to go"); } }
/// How many dark dots such a window has: letters, mostly.
fn dark(d: &mut Desk) -> usize {
    let (x, top, y) = light(d);
    let p = d.r.picture();
    let wide = (x..1280).take_while(|x| p[(top * 1280 + x) * 3] > 200).count();
    (top..y).flat_map(|y| (x..x + wide).map(move |x| (y * 1280 + x) * 3)).filter(|i| p[*i..i + 3].iter().all(|c| *c < 110)).count()
}
/// OK is the right one of two buttons below everything else.
fn click_ok(d: &mut Desk) {
    let (x, top, y) = light(d);
    let p = d.r.picture();
    let wide = (x..1280).take_while(|x| p[(top * 1280 + x) * 3] > 200).count();
    d.r.click((x + wide * 3 / 4) as u32, y as u32 - 22, 1);
}
/// Asks for a word in a window, twice. The first is ended with Enter and the second with a click, and both are given back.
fn a_program_that_asks(name: &str) {
    if !ready() { return; }
    let Ok(program) = fs::read(format!("/usr/bin/{name}")) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{name} is missing"); println!("SKIPPED: {name} is missing"); return };
    let data = save_disk(name, 1024);
    let asks = format!("/axiom/{name} --entry >> /home/said 2> /home/err\necho gave $? >> /home/said\n");
    let mut d = desk_with(name, &data, &[(&format!("/axiom/{name}"), &program), ("/axiom/a", format!("{asks}busybox sleep 2\n{asks}").as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    light(&mut d);
    d.keys("a x i o m");
    if let Ok(to) = std::env::var("AXIOM_PICTURES") { std::thread::sleep(Duration::from_secs(1)); d.r.picture(); fs::copy(&d.r.shot, format!("{to}/{name}.ppm")).unwrap(); }
    d.keys("ret");
    light_gone(&mut d);
    light(&mut d);
    d.keys("m o u s e");
    click_ok(&mut d);
    light_gone(&mut d);
    d.menu(0);
    d.off("turning off after a program that asks");
    has(&inside_with(&format!("{name}2"), "busybox cat /home/err /home/said\n", &[], Some(&data)), &["\naxiom\ngave 0\nmouse\ngave 0\n"]);
    let _ = fs::remove_file(data);
}
/// Turns the wheel over a long text. Qt and GTK each go by the version of XInput and by the device that an event says it comes from.
fn a_program_that_is_scrolled(name: &str, before: &str, asks: &str) {
    if !ready() { return; }
    let Ok(program) = fs::read(format!("/usr/bin/{name}")) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{name} is missing"); println!("SKIPPED: {name} is missing"); return };
    let data = save_disk(&format!("{name}w"), 1024);
    // As long as chance has it: lines that repeat look the same again after some turns.
    let long: String = (0..400u32).map(|n| format!("{n} {}\n", "wheel ".repeat((n.wrapping_mul(2_654_435_769) >> 28) as usize + 1))).collect();
    let mut d = desk_with(&format!("{name}w"), &data, &[(&format!("/axiom/{name}"), &program), ("/axiom/long", long.as_bytes()), ("/a", format!("{before}/axiom/{name} {asks} 2> /home/err\n").as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash a");
    let (x, top, y) = light(&mut d);
    let (x, y) = (x as u32 + 120, (top + y) as u32 / 2);
    d.r.click(x, y, 0);
    // What lies left and right of the pointer, above and below it.
    let seen = |d: &mut Desk| { let p = d.r.picture(); (y - 60..y + 60).flat_map(|v| (x - 90..x + 90).map(move |h| (h, v))).filter(|(h, _)| h.abs_diff(x) > 20).map(|(h, v)| p[(v * 1280 + h) as usize * 3]).collect::<Vec<u8>>() };
    let mut was = seen(&mut d);
    for turn in ["wheel-down", "wheel-down", "wheel-up"] {
        for _ in 0..3 { d.r.button(turn, true); d.r.button(turn, false); }
        loop { let now = seen(&mut d); if now.iter().zip(&was).filter(|(a, b)| a.abs_diff(**b) > 60).count() > 200 { std::thread::sleep(Duration::from_millis(700)); was = seen(&mut d); break; } d.r.wait("the text to move"); }
    }
    keep_picture(&mut d, &format!("{name}w"));
    d.menu(0);
    d.off("turning off after the wheel");
    let _ = fs::remove_file(data);
}
#[test]
fn the_wheel_scrolls_in_a_qt_program() { a_program_that_is_scrolled("kdialog", "", "--textbox /axiom/long 500 400"); }
#[test]
fn the_wheel_scrolls_in_a_gtk_program() { a_program_that_is_scrolled("zenity", "", "--text-info --width=500 --height=400 --filename=/axiom/long"); }
/// AXIOM asks GTK 3 to keep to X11's own events. Here it doesn't, so this is about XInput too.
#[test]
fn the_wheel_scrolls_in_an_older_gtk_program() { a_program_that_is_scrolled("yad", "busybox env -u GDK_CORE_DEVICE_EVENTS ", "--text-info --width=500 --height=400 --filename=/axiom/long"); }
/// Letters that only a German keyboard has, and those of its third level.
fn a_program_with_a_german_keyboard(name: &str) {
    if !ready() || !tools() { return; }
    let Ok(program) = fs::read(format!("/usr/bin/{name}")) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{name} is missing"); println!("SKIPPED: {name} is missing"); return };
    let data = save_disk(&format!("{name}g"), 1024);
    let asks = if name == "kdialog" { "--inputbox name" } else { "--entry" };
    let ask = format!("/axiom/{name} {asks} >> /home/said 2> /home/err\n");
    // The second one starts with a US keyboard, and a person chooses the German one while it waits.
    // The kernel says at once when a setting isn't valid, and leaves the keyboard as it is. That tells the test how far the script is.
    let done = |n: usize| format!("echo keys done{n} > /etc/axiom/settings\n/t/waits settings\n");
    let script = format!("{ask}{}echo keys us > /etc/axiom/settings\n/t/waits settings\nbusybox sh -c 'busybox sleep 12; echo keys de > /etc/axiom/settings; /t/waits settings; echo chosen > /dev/console' &\n{ask}{}", done(1), done(2));
    let mut d = desk_with(&format!("{name}g"), &data, &[("/etc/axiom/settings", b"keys de\n"), (&format!("/axiom/{name}"), &program), ("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/a", script.as_bytes())]);
    d.terminal("shift+7 a x i o m shift+7 s h e l l spc shift+7 a");
    light(&mut d);
    d.keys("y z semicolon shift+apostrophe minus alt_r+q alt_r+e alt_r+less spc alt_r+8 a");
    keep_picture(&mut d, &format!("{name}g"));
    d.keys("ret");
    // Not by looking whether it has gone: the second one may be there before the next look.
    d.said("the keyboard isn't valid", 1);
    light(&mut d);
    d.keys("y semicolon");
    while shown(&d.r.picture(), "DE", &draw::UI).is_none() { d.r.wait("the German keyboard"); }
    d.keys("y semicolon alt_r+q ret");
    d.said("the keyboard isn't valid", 2);
    d.menu(0);
    d.off("turning off after a German keyboard");
    has(&inside_with(&format!("{name}g2"), "busybox cat /home/err /home/said\n", &[], Some(&data)), &["\nzyöÄß@€| [a\ny;zö@\n"]);
    let _ = fs::remove_file(data);
}
#[test]
fn a_gtk_program_knows_a_german_keyboard() { a_program_with_a_german_keyboard("zenity"); }
#[test]
fn an_older_gtk_program_knows_it_too() { a_program_with_a_german_keyboard("yad"); }
/// Qt goes by the same table in its own way.
#[test]
fn a_qt_program_knows_a_german_keyboard() { a_program_with_a_german_keyboard("kdialog"); }
/// Every key as a Windows program hears it. Right Alt comes as Control and Alt, so its letters are no shortcuts, and what went down comes up,
/// in whichever order keys are let go of.
#[test]
fn a_windows_program_knows_a_german_keyboard() {
    if !ready() || !tools() { return; }
    let data = save_disk("wgerman", 1024);
    let mut d = desk_with("wgerman", &data, &[("/etc/axiom/settings", b"keys de\n"), ("/t/pad.exe", &fs::read(pad()).unwrap()), ("/a", b"/t/pad.exe k > /home/w\n")]);
    d.terminal("shift+7 a x i o m shift+7 s h e l l spc shift+7 a");
    shows(&mut d, "The text box", &["and a line"], &draw::UI);
    let mut wants = String::new();
    let mut does = |d: &mut Desk, keys: &[(&str, bool)], says: &str| { for (k, down) in keys { d.press(k, *down); } wants += &says.replace(", ", "\n"); wants += "\n"; };
    let tap = |k: &'static str| [(k, true), (k, false)];
    does(&mut d, &tap("semicolon"), "down c0, types f6, up c0");
    does(&mut d, &tap("minus"), "down db, types df, up db");
    // The @ on the Q, with Alt+Q a command of the program. Then that command.
    does(&mut d, &[("alt_r", true), ("q", true), ("q", false), ("alt_r", false)], "down 11, down 12, down 51, types 40, up 51, up 11, up 12");
    does(&mut d, &[("alt", true), ("q", true), ("q", false), ("alt", false)], "down 12, down 51, command 10, up 51, up 12");
    // Control and the key with Z on it, let go of in the other order. That with Y does nothing.
    does(&mut d, &[("ctrl", true), ("y", true), ("ctrl", false), ("y", false)], "down 11, down 5a, command 11, types 1a, up 11, up 5a");
    does(&mut d, &[("ctrl", true), ("z", true), ("z", false), ("ctrl", false)], "down 11, down 59, types 19, up 59, up 11");
    does(&mut d, &[("alt_r", true), ("less", true), ("alt_r", false), ("less", false)], "down 11, down 12, down e2, types 7c, up 11, up 12, up e2");
    // With right Alt still down a space is a space, and with the other Alt down as well an @ is text all the same: neither is typed with Alt.
    does(&mut d, &[("alt_r", true), ("spc", true), ("spc", false), ("alt_r", false)], "down 11, down 12, down 20, types 20, up 20, up 11, up 12");
    does(&mut d, &[("alt", true), ("alt_r", true), ("q", true), ("q", false), ("alt_r", false), ("alt", false)], "down 12, down 11, down 12, down 51, types 40, up 51, up 11, up 12, up 12");
    // Of two Shifts one stays down.
    does(&mut d, &[("shift", true), ("shift_r", true), ("shift", false)], "down 10, down 10, up 10");
    does(&mut d, &tap("f12"), "down 7b, held 10, up 7b");
    does(&mut d, &[("a", true), ("a", false), ("shift_r", false)], "down 41, types 41, up 41, up 10");
    does(&mut d, &tap("f12"), "down 7b, up 7b");
    // A shortcut by what is typed with Alt, not by a key.
    does(&mut d, &[("alt", true), ("x", true), ("x", false), ("alt", false)], "down 12, down 58, command 12, up 58, up 12");
    // What is let go of while a menu is open comes up all the same.
    does(&mut d, &[("alt_r", true), ("shift", true), ("f11", true), ("f11", false)], "down 11, down 12, down 10, down 7a");
    shows(&mut d, "The menu", &["One"], &draw::UI);
    does(&mut d, &[("alt_r", false), ("shift", false), ("esc", true), ("esc", false)], "chosen 0, up 7a, up 11, up 12, up 10, up 1b");
    does(&mut d, &tap("f12"), "down 7b, up 7b");
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_secs(1));
    d.menu(0);
    d.off("turning off after a German keyboard");
    has(&inside_with("wgerman2", "cat /home/w\n", &[], Some(&data)), &[&wants, "the box: öß@| @Asome words here<r><n>and a line"]);
    let _ = fs::remove_file(data);
}
/// Right Alt is Control and Alt on the old keyboard and Alt on the new one. Nothing of the old may stay down.
#[test]
fn a_windows_program_gets_another_keyboard_with_a_key_down() {
    if !ready() || !tools() { return; }
    let data = save_disk("wchange", 1024);
    let script = b"busybox sh -c 'busybox sleep 12; echo keys us > /etc/axiom/settings; /t/waits settings' &\n/t/pad.exe k > /home/w\n";
    let mut d = desk_with("wchange", &data, &[("/etc/axiom/settings", b"keys de\n"), ("/t/pad.exe", &fs::read(pad()).unwrap()), ("/t/waits", &fs::read(axiom_host::WAITS).unwrap()), ("/a", script)]);
    d.terminal("shift+7 a x i o m shift+7 s h e l l spc shift+7 a");
    shows(&mut d, "The text box", &["and a line"], &draw::UI);
    d.press("alt_r", true);
    while shown(&d.r.picture(), "DE", &draw::UI).is_some() { d.r.wait("the US keyboard"); }
    for (k, down) in [("a", true), ("a", false), ("alt_r", false), ("f12", true), ("f12", false)] { d.press(k, down); }
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_secs(1));
    d.menu(0);
    d.off("turning off after another keyboard");
    has(&inside_with("wchange2", "cat /home/w\n", &[], Some(&data)), &["down 11\ndown 12\nup 11\nup 12\ndown 41\nup 41\nup 12\ndown 7b\nup 7b\n"]);
    let _ = fs::remove_file(data);
}
/// In code page 437, in a window and in a terminal. The euro isn't in it, and nothing is on the third level of W: neither is a key then.
#[test]
fn dos_programs_know_a_german_keyboard() {
    if !ready() || !tools() { return; }
    let data = save_disk("dgerman", 1024);
    let keys = fs::read(Path::new(axiom_host::TONES).with_file_name("keys")).unwrap();
    let mut d = desk_with("dgerman", &data, &[("/etc/axiom/settings", b"keys de\n"), ("/t/keys.com", &keys), ("/a", b"/t/keys.com > /home/t\n/t/keys.com w > /home/w\n")]);
    d.r.but = vec!["DOS program".into()];
    d.terminal("shift+7 a x i o m shift+7 s h e l l spc shift+7 a");
    for _ in 0..2 { std::thread::sleep(Duration::from_secs(2)); d.keys("semicolon minus alt_r+q alt_r+e alt_r+w a up less esc"); }
    std::thread::sleep(Duration::from_secs(1));
    d.menu(0);
    d.off("turning off after a German keyboard");
    has(&inside_with("dgerman2", "echo t; cat /home/t; echo; echo w; cat /home/w\n", &[], Some(&data)), &["t\n0094 00E1 0340 1E61 4800 003C ", "2794 0CE1 1040 1E61 4800 563C\n"]);
    let _ = fs::remove_file(data);
}
/// Some programs read the keyboard once, when they start.
#[test]
fn x11_programs_start_with_a_german_keyboard() {
    if !ready() { return; }
    let t = inside("xgerman", "echo keys de > /etc/axiom/settings\n/t/waits settings\n/axiom/xserver &\n/t/hello-x --key\n", &[("/t/hello-x", Path::new(axiom_host::HELLO_X)), ("/t/waits", Path::new(axiom_host::WAITS))]);
    has(&t, &["read: 0, layout 2\n", "beside the L: f6\n"]);
}
/// Not a test of its own: the next test runs this inside AXIOM.
#[test]
#[ignore = "runs inside AXIOM, started by dos_programs_get_letters_whole"]
fn halves() {
    if !Path::new("/axiom/winrun").exists() { return; }
    use std::{io::{Read, Write}, os::fd::AsRawFd};
    unsafe extern "C" { fn ioctl(fd: i32, what: u64, at: *mut u32) -> i32; }
    let open = |p: &str| fs::OpenOptions::new().read(true).write(true).open(p).unwrap();
    let (mut keys, mut n) = (open("/dev/ptmx"), 0);
    assert_eq!(unsafe { (ioctl(keys.as_raw_fd(), 0x4004_5431, &mut n), ioctl(keys.as_raw_fd(), 0x8004_5430, &mut n)) }, (0, 0));
    let end = open(&format!("/dev/pts/{n}"));
    let looks = end.try_clone().unwrap();
    let mut p = std::process::Command::new("/t/keys.com").stdin(end).stdout(std::process::Stdio::piped()).spawn().unwrap();
    // It reads single keys as soon as the terminal gives no more whole lines.
    let whole_lines = || { let mut modes = [0u32; 15]; assert_eq!(unsafe { ioctl(looks.as_raw_fd(), 0x5401, modes.as_mut_ptr()) }, 0); modes[3] & 2 != 0 };
    for _ in 0..1000 { if !whole_lines() { break; } std::thread::sleep(Duration::from_millis(10)); }
    assert!(!whole_lines());
    drop(looks);
    for part in [&b"\xC3"[..], b"\xB6", b"\xE2\x82", b"\xACa\xC3", b"b\xFFc\x1B"] { std::thread::sleep(Duration::from_millis(700)); keys.write_all(part).unwrap(); }
    let mut said = String::new();
    p.stdout.take().unwrap().read_to_string(&mut said).unwrap();
    println!("keys: {said}");
}
/// One read may end in the middle of a letter. Half a letter that never gets its rest, and bytes that aren't text, are no key and take none away.
#[test]
fn dos_programs_get_letters_whole() {
    if !ready() { return; }
    let t = inside("dhalves", "/t/halves --ignored --exact halves --nocapture\n", &[("/t/halves", &std::env::current_exe().unwrap()), ("/t/keys.com", &Path::new(axiom_host::TONES).with_file_name("keys"))]);
    has(&t, &["keys: 0094 1E61 3062 2E63 \n"]);
}
/// What comes from a file or another program isn't typed: its bytes from 0x80 up are the DOS program's, whether they are there early or late.
#[test]
fn dos_programs_get_bytes_as_they_are() {
    if !ready() || !tools() { return; }
    let t = inside("dbytes", r#"busybox sh -c "printf 'a\224b\303\266\341\033' > /tmp/f"
/t/keys.com < /tmp/f
echo
busybox cat /tmp/f | /t/keys.com
echo
busybox sh -c "(sleep 2; cat /tmp/f) | /t/keys.com"
echo
busybox sh -c "(printf a; sleep 2; busybox tail -c +2 /tmp/f) | /t/keys.com"
echo
"#, &[("/t/keys.com", &Path::new(axiom_host::TONES).with_file_name("keys"))]);
    let got: Vec<Vec<&str>> = t.lines().map(|l| l.split(' ').filter(|w| w.len() == 4 && w.bytes().all(|b| b.is_ascii_hexdigit())).map(|w| &w[2..]).collect()).filter(|l: &Vec<_>| l.len() > 1).collect();
    assert_eq!(got, vec![["61", "94", "62", "C3", "B6", "E1"]; 4], "{t}");
}
/// Its shortcuts are another matter than its text: plus is a key of its own on that keyboard.
#[test]
fn a_qt_programs_shortcuts_know_it_too() {
    if !ready() { return; }
    let Ok(program) = fs::read("/usr/bin/kcalc") else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "kcalc is missing"); println!("SKIPPED: kcalc is missing"); return };
    let data = save_disk("kcalcg", 1024);
    let mut d = desk_with("kcalcg", &data, &[("/etc/axiom/settings", b"keys de\n"), ("/axiom/kcalc", &program), ("/a", b"/axiom/kcalc 2> /home/said\n")]);
    d.terminal("shift+7 a x i o m shift+7 s h e l l spc shift+7 a");
    let at = a_calculator(&mut d);
    // What it shows before anything was typed, or every number would be taken for the one before it.
    let mut before = vec![];
    number(&mut d, at, &mut before, "a number");
    let mut typed = |d: &mut Desk, keys: &[&str]| { for k in keys { d.keys(k); number(d, at, &mut before, k); } before.clone() };
    let sum = typed(&mut d, &["4", "2"]);
    typed(&mut d, &["esc"]);
    // Plus is a key of its own there.
    typed(&mut d, &["1", "2"]);
    d.keys("bracket_right 3 0 ret");
    // Plus may change the field as well, so what counts is what it comes to.
    let mut last = typed(&mut d, &[]);
    while last != sum { number(&mut d, at, &mut last, "12 + 30 to be 42"); }
    d.menu(0);
    d.off("turning off after the calculator");
    let _ = fs::remove_file(data);
}
/// Pastes into its window what was copied in AXIOM, and copies what is typed there: once with Enter after it, which also ends the program, and once while it goes on.
fn a_program_that_shares(name: &str) {
    if !ready() || !tools() { return; }
    let Ok(program) = fs::read(format!("/usr/bin/{name}")) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{name} is missing"); println!("SKIPPED: {name} is missing"); return };
    let data = save_disk(&format!("{name}c"), 1024);
    let ask = format!("/axiom/{name} --entry >> /home/said 2> /home/err\n");
    let script = format!("busybox printf 'von hier: ß€' | clip\n{ask}busybox sleep 2\n{ask}clip --paste >> /home/said\necho >> /home/said\nbusybox sleep 2\n\
        busybox sh -c 'until clip --paste | busybox grep -q zwei; do busybox sleep 0.1; done; busybox printf drei | clip; echo seen >> /home/said' &\n{ask}");
    let mut d = desk_with(&format!("{name}c"), &data, &[(&format!("/axiom/{name}"), &program), ("/axiom/a", script.as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    let empty = dark(&mut d);
    d.keys("ctrl+v");
    // It asks for the text and goes on: Enter would be quicker than the answer. The line where one types comes and goes, and is less than this.
    loop { let now = dark(&mut d); if now >= empty + 60 { break; } d.r.wait("what was pasted to be seen"); }
    if let Ok(to) = std::env::var("AXIOM_PICTURES") { std::thread::sleep(Duration::from_secs(1)); d.r.picture(); fs::copy(&d.r.shot, format!("{to}/{name}c.ppm")).unwrap(); }
    d.keys("ret");
    light_gone(&mut d);
    light(&mut d);
    d.keys("w o r t ctrl+a ctrl+c");
    d.r.pass(500, "AXIOM asks it for what it has copied, and after Enter it is gone");
    d.keys("ret");
    light_gone(&mut d);
    light(&mut d);
    // It has the clipboard itself when somebody else copies, and pastes the other's text all the same.
    d.keys("z w e i ctrl+a ctrl+c");
    std::thread::sleep(Duration::from_secs(1));
    d.keys("end ctrl+v");
    d.r.pass(500, "it asks whoever has the clipboard, and Enter doesn't wait for the answer");
    d.keys("ret");
    light_gone(&mut d);
    d.menu(0);
    d.off("turning off after a program that shares the clipboard");
    has(&inside_with(&format!("{name}d"), "busybox cat /home/err /home/said\n", &[], Some(&data)), &["\nvon hier: ß€\nwort\nwort\nseen\nzweidrei\n"]);
    let _ = fs::remove_file(data);
}
#[test]
fn a_gtk_program_shares_the_clipboard() { a_program_that_shares("zenity"); }
#[test]
fn an_older_gtk_program_shares_it_too() { a_program_that_shares("yad"); }
/// GTK 4, which hears keys and clicks only through XInput.
#[test]
fn a_gtk_program_returns_what_was_typed() { a_program_that_asks("zenity"); }
/// GTK 3, which with XInput and without XKEYBOARD would crash at the first key.
#[test]
fn an_older_gtk_program_returns_it_too() { a_program_that_asks("yad"); }
/// An open menu has the mouse and the keyboard. Its program is ended from outside, and the one behind it can be used.
#[test]
fn a_program_that_ends_lets_go_of_the_mouse() {
    if !ready() { return; }
    let (Ok(k), Ok(z)) = (fs::read("/usr/bin/kcalc"), fs::read("/usr/bin/zenity")) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "kcalc or zenity is missing"); println!("SKIPPED: kcalc or zenity is missing"); return };
    let data = save_disk("menu", 1024);
    let mut d = desk_with("menu", &data, &[("/axiom/kcalc", &k), ("/axiom/zenity", &z), ("/axiom/a", b"/axiom/zenity --entry > /home/said 2> /home/err &\nbusybox sleep 3\n/axiom/kcalc 2> /home/err2 &\nbusybox sleep 8\nbusybox killall -9 kcalc\necho ended $? >> /home/how\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    let (x, y) = a_calculator(&mut d);
    d.r.click(x as u32 + 20, y as u32 + 10, 1);
    // The name of an open menu is light on blue, and the menu lies over the number's field.
    while d.r.colour(x + 8, y + 5) == GREY { d.r.wait("the menu"); }
    while d.r.colour(x + 100, y + 80) == GREY { d.r.wait("the calculator to be ended"); }
    light(&mut d);
    d.keys("a l i v e");
    click_ok(&mut d);
    light_gone(&mut d);
    d.menu(0);
    d.off("turning off after a program was ended with its menu open");
    has(&inside_with("menu2", "busybox cat /home/how /home/err /home/said\n", &[], Some(&data)), &["\nended 0\n", "\nalive\n"]);
    let _ = fs::remove_file(data);
}
#[test]
fn xclock_shows_a_clock() { a_real_program("xclock", |d, red| { let (n, ..) = red(d); assert!(n > 100, "{n}"); }); }
#[test]
fn xlogo_shows_its_x() {
    a_real_program("xlogo", |d, red| {
        let (n, x, y) = red(d);
        // The strokes meet in the middle, and there is nothing beside it.
        assert!(n > 1500 && d.r.colour(x - 40, y) == [255; 3] && d.r.colour(x + 40, y) == [255; 3], "{n} around {x}, {y}");
    });
}

/// Turning off when something can't be kept: AXIOM stays on to say so, once.
#[test]
fn turning_off_waits_when_something_cannot_be_saved() {
    if !ready() || !tools() { return; }
    let data = save_disk("stay", 128);
    let mut d = desk("stay", &data);
    d.terminal("c p spc slash b i n slash b u s y b o x spc b");
    d.menu(0);
    while !fs::read_to_string(&d.out).unwrap_or_default().contains("the save disk is full") { d.r.wait("the message"); }
    std::thread::sleep(Duration::from_millis(1000));
    assert!(d.c.try_wait().unwrap().is_none(), "it turned off without waiting");
    d.menu(0);
    d.off("turning off the second time");
    let _ = fs::remove_file(data);
}

// ---- The save disk ----

/// A new save disk of so many KB.
fn save_disk(name: &str, kb: u64) -> std::path::PathBuf {
    let p = temp(&format!("{name}.data"));
    let _ = fs::remove_file(&p);
    axiom_host::new_save(&p, kb * 1024).unwrap();
    p
}
/// Files for AXIOM's disk that exist only in this test.
fn with_files(name: &str, script: &str, files: &[(&str, &[u8])], data: Option<&Path>) -> String {
    let here: Vec<_> = files.iter().enumerate().map(|(i, f)| { let p = temp(&format!("{name}-{i}")); fs::write(&p, f.1).unwrap(); p }).collect();
    let t = inside_with(name, script, &files.iter().zip(&here).map(|(f, p)| (f.0, p.as_path())).collect::<Vec<_>>(), data);
    for p in here { let _ = fs::remove_file(p); }
    t
}
/// What a script printed between two of its lines.
/// What lies between two whole lines. Many a file's name ends in "B".
fn part<'a>(t: &'a str, from: &str, to: &str) -> &'a str {
    let t = &t[t.find(&format!("\n{from}\n")).unwrap_or_else(|| panic!("no {from} in\n{t}")) + 1 + from.len()..];
    &t[1..][..t.find(&format!("\n{to}\n")).unwrap_or_else(|| panic!("no {to} in\n{t}"))]
}
#[test]
fn packages_are_opened_and_taken_out() {
    if !ready() || !tools() { return; }
    let data = save_disk("deb", 32 << 10);
    let hello = fs::read(Path::new(axiom_host::SYSTEM).join("programs/hello-linux")).unwrap();
    let one = |v: &str| deb("hello-package", v, &[(b'5', "./", 0o755, "", b""), (b'5', "./usr/", 0o755, "", b""), (b'5', "./usr/share/hello/", 0o755, "", b""), (b'0', "./usr/share/hello/note", 0o644, "", b"note\n"), (b'0', "./usr/share/hello/other", 0o644, "", b"other\n"),
        (b'0', "./usr/bin/hello-package", 0o4755, "", &hello), (b'2', "./usr/bin/hello-again", 0o777, "hello-package", b""), (b'1', "./usr/share/hello/twin", 0o644, "./usr/share/hello/note", b""), (b'0', "./etc/mine", 0o644, "", b"theirs\n")]);
    let (first, second) = (one("1.0"), one("2.0"));
    let two = deb("two", "1", &[(b'0', "usr/local/bin/two-a", 0o755, "", b"#!/bin/sh\necho two-a runs\n"), (b'0', "usr/games/two-b", 0o755, "", b"#!/bin/sh\n"), (b'0', "opt/My App/run", 0o755, "", b"#!/bin/sh\n"), (b'0', "usr/share/applications/two.desktop", 0o644, "", b"[Desktop Entry]\nExec=\"/opt/My App/run\" %U\n"), (b'0', "usr/share/applications/a.desktop", 0o644, "", b"[Desktop Entry]\nExec=two-a\n"), (b'0', "etc/mine", 0o644, "", b"two's\n")]);
    // Of several programs, the one that its .desktop files name is the one a person wants. The endless one is only a trap.
    let menu = deb("menu", "1", &[(b'0', "usr/bin/menu-help", 0o755, "", b"#!/bin/sh\necho help runs\n"), (b'0', "usr/bin/menu-main", 0o755, "", b"#!/bin/sh\necho main runs $1\n"), (b'0', "usr/share/applications/menu.desktop", 0o644, "", b"[Desktop Entry]\nExec=menu-main %U\n"), (b'2', "usr/share/applications/endless.desktop", 0o777, "/dev/zero", b"")]);
    let mut lost = fs::read("/bin/true").unwrap();
    let at = lost.windows(27).position(|w| w == b"/lib64/ld-linux-x86-64.so.2").unwrap();
    lost[at + 15] = b'Z';
    let lost = deb("lost", "1", &[(b'0', "usr/bin/lost", 0o755, "", &lost)]);
    let none = deb("none", "1", &[(b'0', "usr/share/none/x", 0o755, "", b"x")]);
    // A start of AXIOM that ended halfway through placing.
    let half = b"axiom package 1\tunfinished\nname\tnone\t1\nd\t/usr/share/none\nf\t/usr/share/none/x\t1\t8cdc1683\nf\t/usr/share/none/y\t1\t8cdc1683\n";
    let files: &[(&str, &[u8])] = &[("/programs/h.deb", &first), ("/programs/h2.deb", &second), ("/programs/two.deb", &two), ("/programs/none.deb", &none), ("/programs/menu.deb", &menu), ("/programs/lost.deb", &lost), ("/etc/mine", b"mine\n"), ("/var/lib/axiom/packages/none.files", half), ("/usr/share/none/x", b"x")];
    let t = with_files("deb1", "echo A\n/programs/h.deb\necho code $?\necho B\nhello-package\necho C\n/programs/h.deb\necho D\n/programs/h2.deb\necho code $?\necho E\n/programs/two.deb\ntwo-a\necho F\n/programs/none.deb\necho G\nunpack --installed\nbusybox stat -c '%a %Y %n' /usr/bin/hello-package /usr/share/hello/note\nls -l /usr/bin/hello-again\ncat /etc/mine\necho H\n/programs/menu.deb first\nunpack --remove menu\necho I\n/programs/lost.deb\necho code $?\nunpack --remove lost\necho J\n", files, Some(&data));
    let a = part(&t, "A", "B");
    has(a, &["hello-package 1.0: 5 files added.\n1 was already here and was left alone.\nTo take it out again: unpack --remove hello-package\nIt may also need: libc6, libone or libtwo.\n", "Hello from a Linux program!", "code 0"]);
    has(part(&t, "B", "C"), &["Hello from a Linux program!"]);
    let c = part(&t, "C", "D");
    assert!(c.contains("Hello from a Linux program!") && !c.contains("files added"), "{c}");
    assert_eq!(part(&t, "D", "E"), "hello-package 1.0 is already here. To take it out first: unpack --remove hello-package\ncode 1\n");
    has(part(&t, "E", "F"), &["It brought these programs: two-a, two-b, /opt/My App/run. Run one by typing its name.\n", "two-a runs\n"]);
    // A program made for a loader that isn't here: the reason, and never its insides read as a script.
    let j = part(&t, "I", "J");
    assert!(j.contains("needs the shared system library") && j.contains("code 1\n") && !j.contains("not found"), "{j}");
    has(part(&t, "H", "I"), &["menu 1: 4 files added.\n", "main runs first\n"]);
    has(part(&t, "F", "G"), &["none 1: 1 file added.\n", "It brought no programs, only files other programs use.\n"]);
    has(part(&t, "G", "H"), &["hello-package 1.0\nnone 1\ntwo 1\n", "755 1000000000 /usr/bin/hello-package\n644 1000000000 /usr/share/hello/note\n", "-> hello-package", "mine\n"]);
    // It is still there after turning off. Of what was changed, only the length is the same.
    let look = "busybox find /usr/share/hello /usr/bin/hello-package /usr/bin/hello-again /usr/local /usr/games /opt /etc/mine /var/lib/axiom/packages\n";
    let t = with_files("deb2", &format!("echo A\nhello-package\necho B\necho MINE > /usr/share/hello/note\nunpack --remove hello-package\necho C\nunpack --remove two\nunpack --remove two\necho code $?\necho D\n{look}cat /etc/mine\necho E\n/programs/h2.deb\necho F\n"), files, Some(&data));
    has(part(&t, "A", "B"), &["Hello from a Linux program!"]);
    // The twin is a file of its own after turning off, so it is unchanged.
    assert_eq!(part(&t, "B", "C"), "hello-package: 4 files removed.\n1 was changed since and was left.\n");
    assert_eq!(part(&t, "C", "D"), "two: 5 files removed.\nThere's no package called two here.\ncode 1\n");
    let d = part(&t, "D", "E");
    has(d, &["/usr/share/hello/note\n", "/etc/mine\n", "/var/lib/axiom/packages/none.files\n", "\nmine\n"]);
    for gone in ["/other", "/twin", "/usr/bin/hello", "two", "My App", "hello-package.files"] { assert!(!d.lines().any(|l| l.starts_with('/') && l.contains(gone)), "{gone} is still there\n{d}"); }
    has(part(&t, "E", "F"), &["hello-package 2.0: 4 files added.\n2 were already here", "Hello from a Linux program!"]);
    let _ = fs::remove_file(data);
}
/// A program that needs a library of its own, which Fedora's packages put where the loader from this computer doesn't look.
#[test]
fn rpm_packages_are_opened_too() {
    if !ready() || !tools() { return; }
    let dir = temp("own");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("lib.c"), "#include <stdio.h>\nvoid own(const char *s) { printf(\"its own library says %s\\n\", s); }\n").unwrap();
    fs::write(dir.join("own.c"), "void own(const char *);\nint main(int n, char **a) { own(n > 1 ? a[1] : \"hello\"); return 7; }\n").unwrap();
    let ok = Command::new("sh").args(["-c", "cc -shared -fPIC -Wl,-soname,libown.so.1 -o libown.so.1 lib.c && cc -o own own.c ./libown.so.1"]).current_dir(&dir).status().unwrap();
    assert!(ok.success());
    let (lib, own, libc) = (fs::read(dir.join("libown.so.1")).unwrap(), fs::read(dir.join("own")).unwrap(), fs::read("/bin/true").unwrap());
    fs::remove_dir_all(&dir).unwrap();
    let package = rpm("own", "1.0^git1", &[(b'5', "./usr/lib/own", 0o755, "", b""), (b'5', "./usr/lib64", 0o755, "", b""), (b'5', "./usr/lib64/own", 0o755, "", b""), (b'0', "./usr/lib64/libown.so.1", 0o755, "", &lib), (b'0', "./usr/bin/own", 0o755, "", &own), (b'1', "./usr/bin/own-too", 0o755, "./usr/bin/own", b""), (b'2', "./usr/share/own", 0o777, "../bin/own", b"")]);
    // A package whose program is a package of the same name would start itself for ever.
    let inner = deb("loop", "1", &[]);
    let (holds, script) = (deb("loop", "1", &[(b'0', "usr/bin/loop", 0o755, "", &inner)]), deb("loop2", "1", &[(b'0', "usr/share/x", 0o755, "", &inner), (b'0', "usr/bin/loop2", 0o755, "", b"#!/usr/share/x\n")]));
    let files: &[(&str, &[u8])] = &[("/programs/own.rpm", &package), ("/programs/libc", &libc), ("/programs/loop.deb", &holds), ("/programs/loop2.deb", &script)];
    let t = with_files("rpm", "echo A\n/programs/own.rpm there\necho code $?\necho B\nown\nunpack --installed\nbusybox stat -c '%h %Y %n' /usr/bin/own-too\nunpack --list /programs/own.rpm\nunpack --remove own\nbusybox ls -d /usr/lib64 /usr/lib/libown.so.1\necho C\n/programs/loop.deb\necho code $?\n/programs/loop.deb\necho D\n/programs/loop2.deb\necho E\n", files, None);
    has(part(&t, "A", "B"), &["own 1.0^git1-1: 4 files added.\n", "It may also need: libc.so.6, libone.\n", "its own library says there\n", "code 7\n"]);
    has(part(&t, "B", "C"), &["its own library says hello\n", "own 1.0^git1-1\n", "2 1000000000 /usr/bin/own-too\n", "usr/bin/own-too -> usr/bin/own\n", "own: 4 files removed.\n", "\n/usr/lib64\n", "libown.so.1: No such file"]);
    has(part(&t, "C", "D"), &["loop: it is another package, not a program.\ncode 1\nloop: it is another package, not a program.\n"]);
    has(part(&t, "D", "E"), &["loop2: it is another package, not a program.\n"]);
}
/// An AppImage gets a folder in memory for as long as it runs, and ends as its program did.
#[test]
fn app_images_start_and_leave_nothing() {
    if !ready() || !tools() { return; }
    let hello = fs::read(Path::new(axiom_host::SYSTEM).join("programs/hello-linux")).unwrap();
    let says = b"#!/bin/sh\necho image $APPIMAGE\necho folder $APPDIR\necho started $ARGV0\necho from $OWD\npwd\necho words $1 and $2\ncat $APPDIR/note\n$APPDIR/again\nbusybox stat -c '%a %Y %n' $APPDIR $APPDIR/hello\nbusybox ls -A /tmp\nexit 5\n";
    let app = app_image(&squash_of(&[("AppRun", Thing::File(0o755, says)), ("again", Thing::Link("hello")), ("hello", Thing::File(0o4755, &hello)), ("note", Thing::File(0o644, b"a note\n"))]));
    let one = |all: &[(&str, Thing)]| app_image(&squash_of(all));
    let plain = one(&[("AppRun", Thing::Link("hello")), ("hello", Thing::File(0o755, &hello))]);
    let killed = one(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\nkill -9 $$\n"))]);
    let itself = one(&[("AppRun", Thing::File(0o755, &plain))]);
    let (out, none) = (one(&[("AppRun", Thing::Link("/bin/sh"))]), one(&[("x", Thing::File(0o755, b"x"))]));
    // 1 TB of nothing in a few bytes.
    let large = one(&[("AppRun", Thing::File(0o755, says)), ("large", Thing::Raw(inode(9, 0o644, &[&96u64.to_le_bytes(), &(1u64 << 40).to_le_bytes(), &[0; 8], &words32(&[1, u32::MAX, 0, u32::MAX, 0])])))]);
    let again = one(&[("AppRun", Thing::File(0o755, b"#!/bin/unpack /programs/plain\n"))]);
    let odd = one(&[("AppRun", Thing::File(0o755, says)), ("a/b", Thing::File(0o644, b"x"))]);
    // As some tools leave it. The kernel takes it for a program then, but `unpack` knows it.
    let mut blank = plain.clone();
    blank[8..11].fill(0);
    let mut old = plain.clone();
    old[10] = 1;
    let mut lost = plain.clone();
    lost[128] = b'x';
    let files: &[(&str, &[u8])] = &[("/programs/My App (1).AppImage", &app), ("/programs/plain", &plain), ("/programs/killed", &killed), ("/programs/itself", &itself), ("/programs/again", &again), ("/programs/out", &out), ("/programs/none", &none), ("/programs/large", &large), ("/programs/odd", &odd), ("/programs/blank", &blank), ("/programs/old", &old), ("/programs/lost", &lost), ("/other/file", b"kept\n")];
    // What an earlier one left, something of the same name that isn't a folder, and a link to a folder of somebody else.
    let t = with_files("app", "mkdir /tmp/.appimage-MyApp1.AppImage-0\necho x > /tmp/.appimage-MyApp1.AppImage-0/AppRun\necho x > /tmp/.appimage-MyApp1.AppImage-1\nbusybox ln -s /other /tmp/.appimage-link\nmkdir /home/in\ncd /home/in\necho A\n'/programs/My App (1).AppImage' one 'two three'\necho code $?\necho B\nbusybox ls -A /tmp | busybox grep app\ncat /other/file\necho C\n\
        /programs/plain\necho plain $?\n/programs/killed\necho killed $?\n/programs/itself\necho itself $?\n/programs/again\n/programs/out\necho out $?\n/programs/none\necho none $?\n/programs/large\necho large $?\n/programs/odd\necho odd $?\n/programs/old\necho old $?\n/programs/lost\necho lost $?\nunpack /programs/blank\necho blank $?\n/programs/plain --appimage-extract\necho option $?\nunpack /bin/busybox\necho D\n\
        busybox ls -A /tmp | busybox grep app\nunpack --installed\nunpack --list /programs/plain\nunpack --to /home/out /programs/plain\n/home/out/AppRun\nunpack --to /home/in/../out /programs/plain\nunpack --to /home/in2 /programs/large\nbusybox ls -A /home/in2\necho E\n", files, None);
    let a = part(&t, "A", "B");
    has(a, &["image /programs/My App (1).AppImage\nfolder /tmp/.appimage-MyApp1.AppImage-0\nstarted /programs/My App (1).AppImage\nfrom /home/in\n/home/in\nwords one and two three\na note\n", "Hello from a Linux program!", "700 ", "755 1000000000 /tmp/.appimage-MyApp1.AppImage-0/hello\n", "code 5\n"]);
    assert_eq!(part(&t, "B", "C"), ".appimage-MyApp1.AppImage-1\n.appimage-link\nkept\n");
    let c = part(&t, "C", "D");
    has(c, &["Hello from a Linux program!", "plain 0\n", "killed 137\n", "itself: it is another package, not a program.\nitself 1\n", "again: it is another package, not a program.\n", "out is damaged: its starter is missing.\nout 1\n", "none is damaged: its starter is missing.\nnone 1\n", "large needs 2097152 MB, and AXIOM has memory for ", " MB. It wasn't started.\nlarge 1\n", "odd is damaged: a name in it makes no sense.\nodd 1\n",
        "This is an AppImage of the old kind, which AXIOM can't open. Look for a newer version of the program.\n", "lost is packed in a way AXIOM can't open yet (another file system than SquashFS 4).\nlost 1\n", "blank 0\n", "Only the AppImage's own starter knows --appimage-extract. To unpack it: unpack --to FOLDER plain\noption 1\n", "There's nothing to unpack in busybox: it's a program, not an AppImage.\n"]);
    assert_eq!(c.matches("Hello from a Linux program!").count(), 2, "{c}");
    let d = part(&t, "D", "E");
    assert!(d.starts_with(".appimage-MyApp1.AppImage-1\n.appimage-link\nNo packages have been added.\nAppRun -> hello\nhello\nplain: 2 files added to /home/out.\n"), "{d}");
    has(d, &["Hello from a Linux program!", "/home/in/../out isn't empty. An AppImage is unpacked only into a new folder or an empty one.\n", "large needs 2097152 MB, and AXIOM has memory for "]);
}
/// What passes the check for memory also gets there. The kernel makes a file longer by copying it, and gives a third of what is free in one step.
#[test]
fn large_app_images_fit_or_say_so() {
    if !ready() || !tools() { return; }
    // Zeros, in blocks of 1 MB that take no room in the file.
    let zeros = |mb: usize| Thing::Raw(inode(9, 0o644, &[&96u64.to_le_bytes(), &((mb as u64) << 20).to_le_bytes(), &[0; 8], &words32(&[1, u32::MAX, 0, u32::MAX]), &vec![0; mb * 4]]));
    let run = || Thing::File(0o755, b"#!/bin/busybox ash\ncat $APPDIR/z* | wc -c\n");
    let app = |all: Vec<(&str, Thing)>| { let mut fs = squash_of(&all); fs[12..16].copy_from_slice(&(1u32 << 20).to_le_bytes()); fs[22] = 20; app_image(&fs) };
    let one = |mb| app(vec![("AppRun", run()), ("z", zeros(mb))]);
    let eight = app(["AppRun", "z1", "z2", "z3", "z4", "z5", "z6", "z7", "z8"].into_iter().enumerate().map(|(i, n)| (n, if i == 0 { run() } else { zeros(90) })).collect());
    let (a, b, c) = (one(430), one(700), app(vec![("AppRun", run()), ("z1", zeros(300)), ("z2", zeros(280))]));
    let t = with_files("largeapps", "echo A\n/programs/a\n/programs/eight\n/programs/c\n/programs/b\necho code $?\necho B\nbusybox ls -A /tmp\n", &[("/programs/a", &a), ("/programs/b", &b), ("/programs/c", &c), ("/programs/eight", &eight)], None);
    has(part(&t, "A", "B"), &[&format!("{}\n{}\n{}\n", 430 << 20, 720 << 20, 580 << 20), "b needs 1400 MB, and AXIOM has memory for ", " MB. It wasn't started.\ncode 1\n"]);
    assert!(!t[t.find("\nB\n").unwrap()..].contains(".app"), "{t}");
    // On the save disk a file is there once: the copy is only in memory.
    let (data, d, e) = (save_disk("largekept", 128 << 10), one(40), one(200));
    let t = with_files("largekept", "echo A\nunpack --to /home/d /programs/d\nbusybox wc -c /home/d/z\nunpack --to /home/e /programs/e\necho code $?\necho B\n", &[("/programs/d", &d), ("/programs/e", &e)], Some(&data));
    has(part(&t, "A", "B"), &["d: 2 files added to /home/d.\n", "41943040 /home/d/z\n", "e needs 201 MB, and the save disk has room for ", " MB. Nothing was added.\ncode 1\n"]);
    let _ = fs::remove_file(data);
}
/// One that ends while the same one starts must not take the new folder for its own, which had the same name.
#[test]
fn an_ending_app_image_leaves_the_next_alone() {
    if !ready() || !tools() { return; }
    let app = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/busybox ash\nread x < $APPDIR/note\necho $x\n")), ("note", Thing::File(0o644, b"mine\n"))]));
    let t = with_files("next", "echo A\nbusybox ash -c 'for a in 1 2 3 4; do (i=0; while [ $i -lt 40 ]; do /programs/app; i=$((i+1)); done) & done; wait'\necho B\nbusybox ash -c 'echo there: $(ls -A /tmp | grep app)'\necho C\n", &[("/programs/app", &app)], None);
    let a = part(&t, "A", "B");
    assert_eq!((a.matches("mine\n").count(), a.lines().count()), (160, 160), "{a}");
    assert_eq!(part(&t, "B", "C"), "there:\n");
}
/// Two at once don't meet, and a folder is only deleted when nobody is left who uses it.
#[test]
fn app_images_wait_for_their_programs() {
    if !ready() || !tools() { return; }
    let app = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\necho in $APPDIR\nbusybox sleep $1\ncat $APPDIR/note\n")), ("note", Thing::File(0o644, b"still here\n"))]));
    let quick = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\necho quick\n"))]));
    let last = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\necho in $APPDIR\nexec busybox sleep $1\n"))]));
    // Its starter ends at once, and what that started goes on.
    let fork = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/busybox ash\n(sleep 1; cat $APPDIR/note) &\nexit 4\n")), ("note", Thing::File(0o644, b"still here\n"))]));
    // More folders in each other than a program may have files open.
    let deep = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/busybox ash\ncd $APPDIR\ni=0\nwhile [ $i -lt 1100 ]; do mkdir d; echo x > x; cd d; i=$((i+1)); done\necho deep $i\n"))]));
    let hup = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/busybox ash\nkill -1 $$\necho lived\n"))]));
    let look = "echo there: $(ls -A /tmp | grep app)";
    let script = format!("echo A\nbusybox ash -c '/programs/app 1 & sleep 0.3; /programs/app 0; {look}; wait; {look}'\necho B\n\
        busybox ash -c '/programs/app 1.5 & sleep 0.4; kill -9 $!; sleep 0.2; /programs/quick; {look}; sleep 1.5; {look}; /programs/quick; {look}'\necho C\n\
        busybox ash -c '/programs/last 30 & sleep 0.4; kill -15 $!; wait $!; echo code $?; {look}'\necho D\n\
        busybox ash -c '/programs/fork; echo code $?; {look}; sleep 1.5; /programs/quick; {look}'\necho E\n/programs/deep\nbusybox ash -c '{look}'\necho F\n\
        busybox ash -c 'trap \"\" 1; /programs/hup; echo code $?'\n/programs/hup\necho code $?\necho G\n\
        busybox ash -c 'HOLD=5 /programs/hold --ignored --exact holds_on --nocapture >/dev/null 2>&1 & sleep 0.3; /programs/quick & sleep 1.7; kill -15 $!; wait $!; echo code $?; /programs/quick'\necho H\n");
    let t = with_files("apps", &script, &[("/programs/app", &app), ("/programs/quick", &quick), ("/programs/last", &last), ("/programs/fork", &fork), ("/programs/deep", &deep), ("/programs/hup", &hup), ("/programs/hold", &fs::read(std::env::current_exe().unwrap()).unwrap())], None);
    assert_eq!(part(&t, "A", "B"), "in /tmp/.appimage-app-0\nin /tmp/.appimage-app-1\nstill here\nthere: .appimage-app-0\nstill here\nthere:\n");
    let b = part(&t, "B", "C");
    let lines: Vec<&str> = b.lines().filter(|l| !l.contains("Killed")).collect();
    assert_eq!(lines, ["in /tmp/.appimage-app-0", "quick", "there: .appimage-app-0", "still here", "there: .appimage-app-0", "quick", "there:"], "{t}");
    has(part(&t, "C", "D"), &["in /tmp/.appimage-last-0\n", "code 143\nthere:\n"]);
    assert_eq!(part(&t, "D", "E"), "code 4\nthere: .appimage-fork-0\nstill here\nquick\nthere:\n");
    assert_eq!(part(&t, "E", "F"), "deep 1100\nthere:\n");
    assert_eq!(part(&t, "F", "G").lines().filter(|l| !l.contains("angup")).collect::<Vec<_>>(), ["lived", "code 0", "code 129"]);
    // Whoever only waits for another package says so after a second, and can be ended. Both have to get that far while it is held.
    let g = part(&t, "G", "H");
    assert_eq!(g.lines().filter(|l| !l.contains("erminated")).collect::<Vec<_>>(), ["Waiting until another package is done.", "code 143", "Waiting until another package is done.", "quick"], "{g}");
}
/// A launcher throws away what its apps say. Without a window with the reason a person clicks, and nothing happens.
#[test]
fn an_app_that_cannot_start_says_why() {
    if !ready() || !tools() { return; }
    let one = |all: &[(&str, Thing)]| app_image(&squash_of(all));
    let large = one(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\n")), ("large", Thing::Raw(inode(9, 0o644, &[&96u64.to_le_bytes(), &(1u64 << 40).to_le_bytes(), &[0; 8], &words32(&[1, u32::MAX, 0, u32::MAX, 0])])))]);
    let (none, fails) = (one(&[("x", Thing::File(0o755, b"x"))]), one(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\nexit 3\n"))]));
    let data = save_disk("reasons", 1024);
    let quiet = |what: &str| format!("busybox sh -c '/t/{what} 2> /dev/null; echo {what} $? >> /home/out'\n");
    // One that fails for its own reasons, one that asks what only an AppImage's own starter knows, and one whose reason stands in the terminal: none of them opens a window.
    let go = [quiet("large"), quiet("none"), quiet("fails"), quiet("fails --appimage-extract"), "/t/none\n".into()].concat();
    let mut d = desk_with("reasons", &data, &[("/t/large", &large), ("/t/none", &none), ("/t/fails", &fails), ("/t/go", go.as_bytes()), ("/t/m", format!("busybox mv /tmp /gone\n{}busybox mv /gone /tmp\n", quiet("fails")).as_bytes())]);
    d.terminal("slash a x i o m slash s h e l l spc slash t slash g o");
    while !d.r.windows().unwrap().iter().any(|w| w.contains("message \"none\"")) { d.r.wait("a window with the reason"); }
    shows(&mut d, "The first", &["large"], &draw::BOLD);
    d.r.settle("two messages");
    let there = d.r.windows().unwrap();
    assert_eq!(there.iter().filter(|w| w.contains(" message ")).count(), 2, "{there:?}");
    shows(&mut d, "The second", &["none is damaged: its starter is missing."], &draw::UI);
    // There's no place to unpack it in.
    d.keys("ret");
    d.keys("ret");
    d.keys("slash a x i o m slash s h e l l spc slash t slash m ret");
    while !d.r.windows().unwrap().iter().any(|w| w.contains("message \"fails\"")) { d.r.wait("the third reason"); }
    d.menu(0);
    d.off("turning off after apps that couldn't start");
    has(&inside_with("reasons2", "cat /home/out\n", &[], Some(&data)), &["large 1\nnone 1\nfails 3\nfails --appimage-extract 1\nfails 1\n"]);
    let _ = fs::remove_file(data);
}
/// Ctrl+C ends the program, and then the folder goes. Closing the window ends everything at once, and the next AppImage cleans up.
#[test]
fn app_images_end_from_the_terminal() {
    if !ready() || !tools() { return; }
    let data = save_disk("appterm", 1024);
    let app = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\necho $APPDIR >> /home/ran\nbusybox sleep 60\necho not ended >> /home/ran\n"))]));
    let quick = app_image(&squash_of(&[("AppRun", Thing::File(0o755, b"#!/bin/sh\nbusybox ls -A /tmp > /home/third\necho looked >> /home/third\n"))]));
    let mut d = desk_with("appterm", &data, &[("/a", &app), ("/q", &quick), ("/l", b"#!/bin/sh\nbusybox ls -A /tmp > /home/$1\necho looked >> /home/$1\n")]);
    d.terminal("slash a");
    std::thread::sleep(Duration::from_millis(1500));
    d.keys("ctrl+c");
    std::thread::sleep(Duration::from_millis(500));
    d.keys("slash l spc f i r s t ret slash a ret");
    std::thread::sleep(Duration::from_millis(1500));
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_millis(500));
    d.terminal("slash l spc s e c o n d ret slash q");
    std::thread::sleep(Duration::from_millis(1500));
    d.menu(0);
    d.off("turning off after AppImages");
    let t = inside_with("appterm2", "echo A\ncat /home/ran\necho B\ncat /home/first\necho C\ncat /home/second\necho D\ncat /home/third\necho E\n", &[], Some(&data));
    assert_eq!(part(&t, "A", "B"), "/tmp/.appimage-a-0\n/tmp/.appimage-a-0\n");
    let clean = |from, to| { let p = part(&t, from, to); assert!(p.ends_with("looked\n"), "{t}"); p }.lines().filter(|l| l.starts_with(".app")).map(String::from).collect::<Vec<_>>();
    assert_eq!((clean("B", "C"), clean("C", "D"), clean("D", "E")), (vec![], vec![".appimage-a-0".to_string()], vec![".appimage-q-0".to_string()]));
    let _ = fs::remove_file(data);
}
#[test]
fn a_harmful_package_does_nothing() {
    if !ready() || !tools() { return; }
    let good: Piece = (b'0', "usr/bin/good", 0o755, "", b"#!/bin/sh\necho it ran\n");
    let bad = |all: &[Piece]| deb("bad", "1", &[&[good], all].concat());
    let outside = "isn't safe to unpack: it tries to write outside its own folders.";
    fn about(made_for: &'static str, system: &'static str) -> Vec<(u32, u32, &'static [&'static str])> { vec![(1000, 6, &["bad"]), (1001, 6, &["1"]), (1002, 6, &["1"]), (1021, 6, Vec::leak(vec![system])), (1022, 6, Vec::leak(vec![made_for]))] }
    let all: Vec<(&str, Vec<u8>, &str)> = vec![
        ("up", bad(&[(b'0', "../../axiom/kernel.elf", 0o644, "", b"x")]), outside),
        ("link", bad(&[(b'2', "x", 0o777, "/etc", b""), (b'0', "x/passwd", 0o644, "", b"x")]), outside),
        ("link-after", bad(&[(b'0', "x/passwd", 0o644, "", b"x"), (b'2', "x", 0o777, "/etc", b"")]), outside),
        ("link-folder", bad(&[(b'2', "x", 0o777, "/etc", b""), (b'5', "x", 0o755, "", b""), (b'0', "x/new", 0o644, "", b"x")]), outside),
        ("hard", bad(&[(b'1', "usr/share/mine", 0o644, "/etc/passwd", b"")]), outside),
        ("hard-self", bad(&[(b'1', "usr/share/mine", 0o644, "usr/share/mine", b"")]), outside),
        ("own", bad(&[(b'0', "axiom/new", 0o644, "", b"x")]), outside),
        ("folder", bad(&[(b'5', "axiom/new", 0o755, "", b"")]), outside),
        ("record", bad(&[(b'0', "var/lib/axiom/packages/other.files", 0o644, "", b"x")]), outside),
        ("line", bad(&[(b'0', "usr/a\nf\t/etc/passwd", 0o644, "", b"x")]), "isn't safe to unpack: it has a name that can't be shown."),
        ("target", bad(&[(b'2', "usr/a", 0o777, "b\nf\t/etc/passwd", b"")]), "isn't safe to unpack: it has a name that can't be shown."),
        ("long", bad(&[(b'0', &format!("usr/{}", "x".repeat(256)), 0o644, "", b"")]), "isn't safe to unpack: it has a name that is too long."),
        ("device", bad(&[(b'3', "usr/a", 0o666, "", b"")]), "isn't safe to unpack: it holds something that isn't a file, a folder or a link."),
        ("name", deb("../../x", "1", &[good]), "isn't safe to unpack: it doesn't have a proper name."),
        ("arm", deb_of("Package: bad\nVersion: 1\nArchitecture: arm64\n", &gz(&tar_of(&[good])), ".gz"), "was made for a different kind of processor (arm64)."),
        ("size", { let mut t = tar_of(&[good]); t.truncate(520); deb_of("Package: bad\nVersion: 1\nArchitecture: all\n", &gz(&t), ".gz") }, "is damaged: it ends too early."),
        ("bomb", deb_of("Package: bad\nVersion: 1\nArchitecture: all\n", &bomb(1 << 30), ".gz"), "and the save disk has room for 11 MB. Nothing was added."),
        ("lie", deb_of("Package: bad\nVersion: 1\nArchitecture: all\nInstalled-Size: 999999\n", &gz(&tar_of(&[good])), ".gz"), "needs 977 MB, and the save disk has room for 11 MB. Nothing was added."),
        ("cut", { let mut d = bad(&[]); d.truncate(d.len() - 100); d }, "is damaged: it ends too early."),
        ("twice", bad(&[(b'0', "usr/a", 0o644, "", b"x"), (b'0', "./usr/a", 0o644, "", b"y")]), "is damaged: two things in it have the same name."),
        ("both", bad(&[(b'0', "usr/a", 0o644, "", b"x"), (b'0', "usr/a/b", 0o644, "", b"y")]), "is damaged: two things in it have the same name."),
        ("folders", { let n: Vec<String> = (0..5000).map(|i| format!("{i}/{}x", "a/".repeat(46))).collect(); bad(&n.iter().map(|n| (b'0', &n[..], 0o644, "", &b""[..])).collect::<Vec<_>>()) }, "isn't safe to unpack: it holds more files and folders than AXIOM can keep track of."),
        ("rpm-up", rpm("bad", "1", &[good, (b'0', "../../axiom/kernel.elf", 0o644, "", b"x")]), outside),
        ("rpm-link", rpm("bad", "1", &[good, (b'2', "x", 0o777, "/etc", b""), (b'0', "x/passwd", 0o644, "", b"x")]), outside),
        ("rpm-line", rpm("bad", "1", &[good, (b'0', "usr/a\nf\t/etc/passwd", 0o644, "", b"x")]), "isn't safe to unpack: it has a name that can't be shown."),
        ("rpm-device", rpm("bad", "1", &[good, (b'3', "usr/a", 0o666, "", b"")]), "isn't safe to unpack: it holds something that isn't a file, a folder or a link."),
        ("rpm-name", rpm("../../x", "1", &[good]), "isn't safe to unpack: it doesn't have a proper name."),
        ("rpm-cut", { let mut f = rpm("bad", "1", &[good]); f.truncate(f.len() - 100); f }, "is damaged: it ends too early."),
        ("rpm-bomb", rpm_of(&about("x86_64", "linux"), &bomb(1 << 30)), "and the save disk has room for 11 MB. Nothing was added."),
        ("rpm-lie", rpm_of(&[&about("x86_64", "linux")[..], &[(1009, 4, &["1000000000"])]].concat(), &gz(&cpio_of(&[good]))), "needs 954 MB, and the save disk has room for 11 MB. Nothing was added."),
        ("rpm-sum", rpm_of(&[&about("x86_64", "linux")[..], &[(5092, 8, &["00"]), (5093, 4, &["8"])]].concat(), &gz(&cpio_of(&[good]))), "is damaged: its checksum doesn't fit."),
        ("rpm-arm", rpm_of(&about("aarch64", "linux"), &gz(&cpio_of(&[good]))), "was made for a different kind of processor (aarch64)."),
        ("rpm-system", rpm_of(&about("x86_64", "solaris"), &gz(&cpio_of(&[good]))), "was made for a different system (solaris)."),
        ("rpm-source", rpm_of(&[&about("x86_64", "linux")[..], &[(1106, 4, &["1"])]].concat(), &gz(&cpio_of(&[good]))), "holds a program's source text, not the program. Look for the same name without .src."),
        ("rpm-new", rpm_of(&about("x86_64", "linux"), &gz(b"07070X00000000")), "is packed in a way AXIOM can't open yet (rpm 6)."),
        ("rpm-odd", rpm_of(&[&about("x86_64", "linux")[..], &[(1125, 6, &["bzip2"])]].concat(), b"BZh9"), "is packed in a way AXIOM can't open yet (bzip2)."),
        ("odd", deb_of("Package: bad\nVersion: 1\nArchitecture: all\n", b"x", ".rar"), "is packed in a way AXIOM can't open yet (rar)."),
    ];
    let data = save_disk("harm", 32 << 10);
    let state = "busybox md5sum /etc/passwd /axiom/kernel.elf\nbusybox find / -path /proc -prune -o -path /dev -prune -o -print\n";
    let mut script = format!("echo root > /etc/passwd\necho A\n{state}echo B\n");
    for (n, ..) in &all { script += &format!("/programs/{n}.deb\necho {n} gave $?\n"); }
    script += &format!("echo C\n{state}echo D\nunpack --remove ../../../home/x\nunpack --remove .\necho E\n");
    let names: Vec<String> = all.iter().map(|a| format!("/programs/{}.deb", a.0)).collect();
    let files: Vec<(&str, &[u8])> = all.iter().zip(&names).map(|(a, n)| (n.as_str(), &a.1[..])).collect();
    let t = with_files("harm", &script, &files, Some(&data));
    for (n, _, why) in &all { has(&t, &[&format!("{n}.deb {why}\n{n} gave 1\n").replace("deb and the", "deb needs more than 11 MB, and the")]); }
    assert!(!t.contains("it ran"), "{t}");
    assert_eq!(part(&t, "A", "B"), part(&t, "C", "D"));
    assert_eq!(part(&t, "D", "E"), "There's no package called ../../../home/x here.\nThere's no package called . here.\n");
    let _ = fs::remove_file(data);
}
#[test]
#[ignore = "runs inside AXIOM, started by packages_wait_for_each_other"]
fn holds_on() {
    if !Path::new("/axiom/unpack").exists() { return; }
    let f = fs::File::open("/axiom/unpack").unwrap();
    f.lock().unwrap();
    println!("holding");
    std::thread::sleep(Duration::from_secs(std::env::var("HOLD").map_or(1, |s| s.parse().unwrap())));
    println!("let go");
}
/// The first package on an AXIOM that has no /var/lib yet; two started at once; and nothing half-made under its real name.
#[test]
fn packages_wait_for_each_other() {
    if !ready() || !tools() { return; }
    let state = deb("state", "1", &[(b'5', "./var/", 0o755, "", b""), (b'5', "./var/lib/", 0o755, "", b""), (b'0', "./var/lib/state/x", 0o644, "", b"x"), (b'0', "./usr/bin/state", 0o755, "", b"#!/bin/sh\necho state runs\n")]);
    let t = with_files("wait", "echo A\nbusybox sh -c '/programs/hold --ignored --exact holds_on --nocapture & busybox sleep 0.4; /programs/state.deb; wait'\necho B\n/programs/state.deb\necho C\nunpack --remove state\nbusybox ls -a /var/lib /var/lib/axiom/packages\necho D\n", &[("/programs/state.deb", &state), ("/programs/hold", &fs::read(std::env::current_exe().unwrap()).unwrap())], None);
    let a = part(&t, "A", "B");
    let at = |w: &str| a.find(w).unwrap_or_else(|| panic!("no {w} in\n{t}"));
    assert!(at("holding") < at("let go") && at("let go") < at("state 1: 2 files added.") && at("files added") < at("state runs"), "{t}");
    assert_eq!(part(&t, "B", "C"), "state runs\n");
    let c = part(&t, "C", "D");
    assert!(c.starts_with("state: 2 files removed.\n") && !c.contains(".part") && !c.contains("state.files"), "{c}");
}
/// Taking one package out must not take from another, and must be possible for every package that could be placed.
#[test]
fn packages_share_and_let_go() {
    if !ready() || !tools() { return; }
    let shared: Piece = (b'0', "usr/share/both/data", 0o644, "", b"shared data\n");
    let with = |n: &str| { let (at, run) = (format!("usr/bin/{n}"), format!("#!/bin/sh\necho {n}: $(busybox cat /usr/share/both/data)\n")); deb(n, "1", &[(b'0', &at, 0o755, "", run.as_bytes()), shared, (b'2', "usr/share/both/link", 0o777, "data", b"")]) };
    let (one, two) = (with("one"), with("two"));
    let far = format!("usr/share/{}/{}", ["d".repeat(240), "e".repeat(240), "f".repeat(240)].join("/"), "g".repeat(200));
    let up = far.rsplit_once('/').unwrap().0;
    // The longest path a package may have, of parts that the kernel takes.
    let last = format!("{up}/{}/{}", "g".repeat(200), "g".repeat(1000 - up.len() - 202));
    assert!(last.len() == 1000 && last.split('/').all(|p| p.len() < 256));
    let long = deb("long", "1", &[(b'0', &last, 0o644, "", b"x"), (b'2', "usr/far", 0o777, "share", b"")]);
    // Through a link that is there already, a name can get longer than the package says.
    let (via, over) = (deb("via", "1", &[(b'0', &far, 0o644, "", b"x")]), deb("over", "1", &[(b'0', &format!("home/far/{}", "h".repeat(250)), 0o644, "", b"x"), (b'0', &format!("home/far/{0}/{0}", "h".repeat(249)), 0o644, "", b"x")]));
    let names: Vec<String> = (0..1000).map(|i| format!("{}{i}", "a/".repeat(495))).collect();
    let deep = deb("deep", "1", &names.iter().map(|n| (b'0', &n[..], 0o644, "", &b"x"[..])).collect::<Vec<_>>());
    let half = b"axiom package 1\tunfinished\nname\tghost\t1\nf\t/usr/bin/two\t60\t00000000\nf\t/usr/share/both/data\t12\tCRC\n";
    let half = String::from_utf8_lossy(half).replace("CRC", &format!("{:08x}", u32::from_le_bytes(gz(b"shared data\n").iter().rev().skip(4).take(4).rev().copied().collect::<Vec<_>>().try_into().unwrap())));
    let files: &[(&str, &[u8])] = &[("/programs/one.deb", &one), ("/programs/two.deb", &two), ("/programs/long.deb", &long), ("/programs/via.deb", &via), ("/programs/over.deb", &over), ("/programs/deep.deb", &deep), ("/half", half.as_bytes())];
    let t = with_files("share", &format!("echo A\n/programs/one.deb\n/programs/two.deb\nunpack --remove one\ntwo\necho B\nunpack --remove two\nbusybox ls /usr/share/both\necho C\n\
        /programs/one.deb\nrm /usr/share/both/data\n/programs/two.deb\nunpack --remove one\ntwo\ncp /half /var/lib/axiom/packages/ghost.files\nunpack --remove ghost\ntwo\nunpack --remove two\necho D\n\
        /programs/long.deb\nunpack --remove long\necho E\n/programs/via.deb\nbusybox ln -s /{up} /home/far\n/programs/over.deb\necho F\n\
        /programs/deep.deb\nbusybox cut -d. -f1 /proc/uptime\nbusybox sh -c 'unpack --remove deep & while busybox head -n1 /var/lib/axiom/packages/deep.files; do :; done; wait' 2> /dev/null\nbusybox cut -d. -f1 /proc/uptime\necho G\n"), files, None);
    has(part(&t, "A", "B"), &["two: shared data\n", "one: 1 file removed.\n2 are still needed by another package and were left.\ntwo: shared data\n"]);
    let b = part(&t, "B", "C");
    assert!(b.starts_with("two: 3 files removed.\n") && !b.contains("data"), "{b}");
    let c = part(&t, "C", "D");
    assert!(c.matches("two: shared data\n").count() == 3 && c.ends_with("two: 3 files removed.\n"), "{c}");
    has(part(&t, "D", "E"), &["long: 2 files removed.\n"]);
    has(part(&t, "E", "F"), &["over.deb isn't safe to unpack: it has a name that is too long.\n"]);
    let f = part(&t, "F", "G");
    // While it is being taken out, its record says so: a power cut would leave only a part of it.
    has(f, &["axiom package 1\tunfinished\n", "deep: 1000 files removed.\n"]);
    let times: Vec<u32> = f.lines().filter_map(|l| l.parse().ok()).collect();
    assert!(times.len() == 2 && times[1] - times[0] < 10, "{f}");
}
/// When the save disk is full nothing at all is kept, so a package must not fill it.
#[test]
fn a_package_that_cannot_be_kept_is_refused() {
    if !ready() || !tools() { return; }
    let data = save_disk("large", 4 << 10);
    let noise = |n: usize| (0..n).map(|i| (i * i >> 7) as u8).collect::<Vec<u8>>();
    let (large, fits) = (deb("large", "1", &[(b'0', "usr/share/large", 0o644, "", &noise(1_700_000))]), deb("fits", "1", &[(b'0', "usr/share/fits", 0o644, "", &noise(1_000_000))]));
    let files: &[(&str, &[u8])] = &[("/programs/large.deb", &large), ("/programs/fits.deb", &fits)];
    let t = with_files("large1", "echo A\n/programs/large.deb\necho B\n/programs/fits.deb\necho C\necho kept > /home/later\n", files, Some(&data));
    assert_eq!(part(&t, "A", "B"), "large.deb needs more than 1 MB, and the save disk has room for 1 MB. Nothing was added.\n");
    has(part(&t, "B", "C"), &["fits 1: 1 file added.\n"]);
    let t = with_files("large2", "cat /home/later\nbusybox ls /usr/share\n", files, Some(&data));
    assert!(t.contains("\nkept\n") && t.contains("fits") && !t.contains("large\n"), "{t}");
    // Without a save disk there is only memory, and a person has to know.
    has(&with_files("large3", "/programs/large.deb\n", files, None), &["large 1: 1 file added.\n", "It will be gone when AXIOM is turned off.\n"]);
    let _ = fs::remove_file(data);
}
/// Programs ask how much is free before they write a lot. On the save disk that is far less than in memory.
#[test]
fn free_space_is_what_can_be_kept() {
    if !ready() || !tools() { return; }
    let data = save_disk("room", 1024);
    let look = |p: &str| format!("busybox stat -f -c '{p} %t %b %a' {p}\n");
    let script = [look("/home"), "busybox head -c 200000 /dev/zero > /home/big\n".into(), look("/home"), look("/tmp"), "rm /home/big\n".into(), look("/home/"), "rm /etc/passwd\nrm -r /programs\nmkdir -p /home/a/b/c\necho x > /home/a/b/c/d\nbusybox ln -s nowhere /home/a/link\nchmod 700 /home\n".into(), look("/home/a"), "busybox stat -f /nothing\n".into()].concat();
    let t = inside_with("room", &script, &[], Some(&data));
    let see = |t: &str, p: &str| -> Vec<(String, u64, u64)> { t.lines().filter_map(|l| l.strip_prefix(&format!("{p} "))).map(|l| { let w: Vec<&str> = l.split(' ').collect(); (w[0].into(), w[1].parse().unwrap(), w[2].parse().unwrap()) }).collect() };
    let home = [see(&t, "/home"), see(&t, "/home/")].concat();
    assert_eq!(home.len(), 3, "{t}");
    // Half of 1 MB in pages, less what AXIOM keeps by itself; 200,000 bytes are 49 pages.
    assert!(home[0].1 <= 128 && (100..128).contains(&home[0].2) && (49..=50).contains(&(home[0].2 - home[1].2)) && home[2].2 == home[0].2, "{t}");
    let tmp = &see(&t, "/tmp")[0];
    assert!(tmp.0 == "1021994" && home[0].0 != "1021994" && tmp.2 > 50_000, "{t}");
    has(&t, &["/nothing"]);
    // Without a save disk only memory counts, and nothing lasts.
    let t = inside("noroom", &look("/home"), &[]);
    assert!(see(&t, "/home")[0].0 == "1021994" && see(&t, "/home")[0].2 > 50_000, "{t}");
    let _ = fs::remove_file(data);
}
fn head(p: &Path) -> axiom_host::save::Header { axiom_host::save::Header::newest(&fs::read(p).unwrap()).unwrap() }
/// These tests use `sync`, `ln` and `chmod`, which come from BusyBox.
fn tools() -> bool {
    let ok = ["/usr/bin/busybox", "/bin/busybox"].iter().any(|b| Path::new(b).exists());
    if !ok { skip("BusyBox isn't on this computer"); }
    ok
}

#[test]
fn files_survive_power_off() {
    if !ready() || !tools() { return; }
    let data = save_disk("keep", 1024);
    let t = inside_with("keep1", "mkdir /home/a\necho one > /home/a/x\necho two > /home/a/y\necho old > /home/first\nmv /home/first /home/second\nln -s /home/a/x /home/link\necho mine > /home/welcome.txt\n\
        mkdir -p /home/s/box/in\necho 11 > /home/s/p\necho 22 > /home/s/q\necho 33 > /home/s/box/in/r\necho 44 > /home/s/t\nsync\n\
        /programs/files swap /home/s/p /home/s/q\n/programs/files swap /home/s/t /home/s/box\nrm /programs/hello-dos.com\necho broken > /axiom/new\nmv /axiom/new /axiom/shell\necho lost > /tmp/lost\necho lost > /run/lost\nsync /home/a/x\necho synced $?\nbusybox touch -d @1000000000 /home/a/x\nchmod 700 /home/a\nchmod 751 /home/a/y\n", &[("/programs/files", Path::new(axiom_host::FILES))], Some(&data));
    has(&t, &["0 saves put back", "swapped: 0\nswapped: 0\n", "synced 0", "script finished with 0"]);
    let look = "busybox stat -c %Y /home/a/x\ncat /home/a/x /home/a/y /home/second /home/link /home/welcome.txt\nls -ld /home/a /home/a/y /home/link\nls /home /tmp /run /programs\ncat /home/s/p /home/s/q /home/s/t/in/r /home/s/box\n";
    let kept = |t: &str| {
        has(t, &["1000000000\none\ntwo\nold\none\nmine\n", "drwx------", "-rwxr-x--x", "/home/link -> /home/a/x", "22\n11\n33\n44\n", "script finished with 0"]);
        for w in ["first", "lost", "hello-dos.com"] { assert!(!t.contains(w), "{w} is back\n{t}"); }
    };
    // Enough rewriting to need a compact copy, which has to start in the disk's second half.
    let t = inside_with("keep2", &format!("{look}for i in 1 2 3 4 5 6; do seq $i 20000 > /home/big; sync; done\nrm /home/a/y\necho three > /home/a/y\nchmod 751 /home/a/y\n").replace("for i", "busybox sh -c 'for i").replace("done\n", "done'\n"), &[], Some(&data));
    kept(&t);
    has(&t, &["save disk: made compact"]);
    assert_eq!(head(&data).live, 1, "{t}");
    // More room at the end of the file must not move what is in it.
    fs::OpenOptions::new().write(true).open(&data).unwrap().set_len(4 << 20).unwrap();
    let t = inside_with("keep3", &format!("{look}busybox md5sum /home/big\nseq 6 20000 | busybox md5sum\n"), &[], Some(&data));
    kept(&t.replace("one\nthree\n", "one\ntwo\n"));
    has(&t, &["one\nthree\n"]);
    let sums: Vec<&str> = t.lines().filter_map(|l| l.split_once("  ").filter(|(s, _)| s.len() == 32).map(|(s, _)| s)).collect();
    assert!(sums.len() == 2 && sums[0] == sums[1], "{t}");
    let _ = fs::remove_file(data);
}

/// Names from a time before computers agreed on letters: bytes that are no text. No two may become one, and a person can delete them.
#[test]
fn odd_names_survive_a_restart() {
    if !ready() || !tools() { return; }
    use axiom_host::save::{self, Log, Writer};
    let data = save_disk("odd", 4096);
    let t = inside_with("odd1", "busybox sh -c 'cd /home; echo one > $(printf \"a\\376\"); echo two > $(printf \"a\\377\"); mkdir $(printf \"d\\200\"); echo deep > $(printf \"d\\200\")/f; ln -s $(printf \"a\\377\") link; sync; echo synced $?'\n", &[], Some(&data));
    has(&t, &["synced 0", "script finished with 0"]);
    // Two files with names that only an older AXIOM took.
    let (long, other) = ("n".repeat(300), "m".repeat(300));
    let mut b = fs::read(&data).unwrap();
    let mut out = vec![];
    let mut w = Writer::new(Log::new(head(&data)), |at, b: &[u8]| { out.push((at as usize * save::SECTOR, b.to_vec())); Ok(()) });
    // After what is there: `Log::new` begins at the front, so everything is written again.
    let sign = |b: u8| char::from_u32(0x10FE00 + b as u32).unwrap();
    for (n, c) in [(format!("/home/a{}", sign(0xFE)), "one\n"), (format!("/home/a{}", sign(0xFF)), "two\n"), (format!("/home/d{}/f", sign(0x80)), "deep\n"), (format!("/home/{long}"), "old\n"), (format!("/home/{other}"), "older\n"), (format!("/home/{}{}", sign(0xC3), sign(0xA9)), "one form\n")] { w.add(save::FILE, 0o644, 1, n.as_bytes(), c.as_bytes()).unwrap(); }
    w.finish().unwrap();
    let before = b.clone();
    for (at, p) in out { b[at..at + p.len()].copy_from_slice(&p); }
    // First as the kernel wrote it itself.
    fs::write(&data, &before).unwrap();
    let look = "busybox sh -c 'cd /home; cat $(printf \"a\\376\") $(printf \"a\\377\") $(printf \"d\\200\")/f'\necho listed\nbusybox sh -c 'cd /home; for f in *; do echo \"$f\"; done' | busybox od -An -tx1 -v | busybox tr -d ' \\n'\necho\n";
    let t = inside_with("odd2", &format!("{look}cat /home/link\ncat /home/a*\ncd /home/d*\ncat f\nmv f g\ncat g\ncd /\nrm /home/a*\nrm -r /home/d*\necho left\nbusybox ls -1 /home\n"), &[], Some(&data));
    has(&t, &["one\ntwo\ndeep\nlisted\n", "61fe0a61ff0a6480", "two\none\ntwo\ndeep\ndeep\n", "left\nlink\nwelcome.txt\n"]);
    // Then with the long ones: they can be read, renamed and deleted, but not made.
    fs::write(&data, &b).unwrap();
    let t = inside_with("odd3", &format!("{look}cat /home/é\nrm /home/é\ncat /home/{long} /home/{other}\nmv /home/{long} /home/short\necho moved $?\nrm /home/{other}\necho gone $?\necho x > /home/{long}\nmv /home/short /home/{long}\necho no $?\nsync\n"), &[], Some(&data));
    has(&t, &["one\ntwo\ndeep\nlisted\n", "one form\nold\nolder\nmoved 0\ngone 0\n", "That name is too long. AXIOM keeps names of up to 255 bytes, about 255 plain letters.", "no 1\n"]);
    let t = inside_with("odd4", &format!("{look}cat /home/short\nbusybox ls -1 /home\nbusybox sh -c 'cd /home; o=$(printf \"\\377%.0s\" $(seq 240)); for i in 1 2 3 4 5; do mkdir $o; cd $o || exit; done; echo x > deep; sync; echo made $?'\n"), &[], Some(&data));
    // On the disk a wrong byte takes four. The person has to hear that this one goes.
    has(&t, &["one\ntwo\ndeep\nlisted\n", "old\n", "short\n", "made 0\n", "[axiom] a name is too long to be saved\n"]);
    assert!(!t.contains("nnn") && !t.contains("mmm"), "{t}");
    let _ = fs::remove_file(data);
}
/// Programs of every kind, started by a name and with a word after it that are no text. Windows and DOS programs would take two such words
/// for the same file, so they aren't started.
#[test]
fn programs_with_odd_names_start() {
    if !ready() || !tools() { return; }
    let deb = temp("oddrun.deb");
    fs::write(&deb, self::deb("box", "1", &[(b'0', "usr/bin/box", 0o755, "", b"#!/bin/sh\necho from a package\n")])).unwrap();
    let t = inside("oddrun", "busybox sh -c 'o=$(printf \"\\377\"); cd /tmp; cp /programs/hello-linux $o-linux; ./$o-linux $o; echo linux gave $?; printf \"#!/bin/sh\\necho script ran\\n\" > $o.sh; chmod 755 $o.sh; ./$o.sh; axiom -c \"echo said $o > out$o\"; cat out$o | od -An -tx1; axiom $o-none; cp /programs/box.deb $o.deb; ./$o.deb; echo deb $?; box; unpack --remove $o; echo no $?; mkdir in$o; for p in windows.exe dos.com; do cp /programs/hello-$p $o-$p; cp /programs/hello-$p in$o/$p; echo Ada | ./$o-$p; echo own $?; echo Ada | /programs/hello-$p $o; echo word $?; echo Ada | in$o/$p; echo folder $?; ln -s in$o/$p plain-$p; echo Ada | ./plain-$p; echo link $?; cd in$o; echo Ada | /programs/hello-$p; echo here $?; cd ..; done; ln -s in$o plain; printf \"\\264\\073\\272\\020\\001\\315\\041\\270\\000\\114\\163\\002\\260\\007\\315\\041plain\\000\" > enter.com; ./enter.com; echo enter $?; rm plain; mkdir plain; ./enter.com; echo enter $?'\necho end\n", &[("/programs/box.deb", &deb)]);
    let _ = fs::remove_file(deb);
    has(&t, &["Hello from a Linux program", "linux gave", "script ran\n", "73 61 69 64 20 ff 0a\n", "\u{FFFD}-none: there is no such file or folder\n", "deb 0\nfrom a package\n", "There's no package called \u{FFFD} here.\nno 1\n", "enter 7\nenter 0\nend\n"]);
    for (kind, name, here) in [("Windows", "\u{FFFD}-windows.exe", "/tmp/in\u{FFFD}/windows.exe"), ("DOS", "\u{FFFD}-dos.com", "/tmp/in\u{FFFD}/dos.com")] {
        let no = |what: &str, step: &str| format!("{what}: part of this isn't text, so a {kind} program could take it for another file. Give it another name first.\n{step} 126\n");
        has(&t, &[&(no(&format!("/tmp/{name}"), "own") + &no("\u{FFFD}", "word") + &no(here, "folder") + &no(here, "link") + &no("/tmp/in\u{FFFD}", "here"))]);
    }
    assert!(!t.contains("Hello from a Windows") && !t.contains("Hello from a DOS") && !t.contains("panicked"), "{t}");
}
/// `axiom FILE` with a program in place of a script. Run line by line, it would leave files behind, or empty some: there is a `>` in most.
#[test]
fn the_shell_runs_no_programs_as_scripts() {
    if !ready() { return; }
    let t = with_files("noscript", "axiom /tmp/data\necho gave $?\naxiom < /tmp/data\necho gave $?\naxiom /programs/hello-linux\necho gave $?\naxiom /tmp/old\necho gave $?\nls /tmp\n", &[("/tmp/data", b"echo first\n\0 > /tmp/made\necho x > /tmp/made\n"), ("/tmp/old", b"# caf\xE9\r\necho fine\r\n")], None);
    let no = "This is a program or other data, not a list of commands.";
    has(&t, &[&format!("/tmp/data: {no} Nothing in it was run.\ngave 126\nfirst\n{no} It stops here.\ngave 126\n/programs/hello-linux: {no} Nothing in it was run.\ngave 126\nfine\ngave 0\n")]);
    assert!(!t.contains("made"), "{t}");
}
/// What a word stands for isn't always text either. If it counted as nothing, `rm -r $PLACE/old` would delete another folder.
#[test]
fn the_shell_keeps_odd_values() {
    if !ready() || !tools() { return; }
    let make = b"mkdir -p /old /tmp/v/p\xFF/old /tmp/v/p\xFF/bin\necho '#!/bin/sh\necho found it' > /tmp/v/p\xFF/bin/tool\nchmod 755 /tmp/v/p\xFF/bin/tool\n";
    let odd = b"export PLACE=/tmp/v/p\xFF\nrm -r $PLACE/old\nls -d /old\nls $PLACE\nexport HOME=$PLACE\ncd\npwd > /tmp/pwd\nls\ncd /\ncd ~\nls\nexport PATH=$PLACE/bin:/bin\ntool\necho over\n";
    let t = with_files("oddvalue", "busybox sh /tmp/make\naxiom /tmp/odd\nbusybox od -An -tx1 /tmp/pwd\n", &[("/tmp/make", make), ("/tmp/odd", odd)], None);
    has(&t, &["/old\nbin\nbin\nbin\nfound it\nover\n", " 2f 74 6d 70 2f 76 2f 70 ff 0a\n"]);
}
/// A zip file from a computer with another way to write letters. BusyBox stops at the first name that it can't make.
#[test]
fn old_zip_comes_out_whole() {
    if !ready() || !tools() { return; }
    let all: [(&[u8], &[u8]); 3] = [(b"a\xFFx", b"one"), (b"a\xFEx", b"two"), (b"ok", b"fine")];
    let (mut zip, mut list) = (vec![], vec![]);
    for (name, b) in all {
        let crc = !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
        let mut about = vec![10, 0, 0, 0, 0, 0, 0, 0, 0x21, 0];
        about.extend([crc, b.len() as u32, b.len() as u32].map(u32::to_le_bytes).concat());
        about.extend([name.len() as u8, 0, 0, 0]);
        list.extend([&b"PK\x01\x02\x14\0"[..], &about, &[0; 10], &(zip.len() as u32).to_le_bytes(), name].concat());
        zip.extend([&b"PK\x03\x04"[..], &about, name, b].concat());
    }
    let at = zip.len() as u32;
    zip.extend([&list[..], b"PK\x05\x06\0\0\0\0\x03\0\x03\0", &(list.len() as u32).to_le_bytes(), &at.to_le_bytes(), &[0, 0]].concat());
    let t = with_files("zip", "mkdir /tmp/z\ncd /tmp/z\nbusybox unzip -q /tmp/old.zip\necho code $?\nbusybox sh -c 'cat $(printf \"a\\377x\"); echo; cat $(printf \"a\\376x\"); echo; cat ok; echo; ls | wc -l'\n", &[("/tmp/old.zip", &zip)], None);
    has(&t, &["code 0\none\ntwo\nfine\n3\n"]);
}
/// A file that programs shared is kept in pages, which the save disk gets one by one.
#[test]
fn shared_files_survive_power_off() {
    if !ready() || !tools() { return; }
    let data = save_disk("shared", 8192);
    let t = inside_with("shared1", "/programs/locals keep\necho kept $?\n", &[("/programs/locals", Path::new(axiom_host::LOCALS))], Some(&data));
    has(&t, &["kept 0", "script finished with 0"]);
    let t = inside_with("shared2", "for f in shared sparse; do busybox head -c 5 /home/$f; busybox tail -c 4 /home/$f; busybox tr -d '\\0' < /home/$f | busybox wc -c; busybox wc -c < /home/$f; done\n".replace("for f", "busybox sh -c \"for f").replace("done\n", "done\"\n").replace("$f", "\\$f").as_str(), &[], Some(&data));
    has(&t, &["firstlast9\n10000\nfirstlast9\n3145728\n"]);
    let _ = fs::remove_file(data);
}

#[test]
fn a_damaged_save_disk_is_survived() {
    if !ready() || !tools() { return; }
    use axiom_host::save::{self, Log, Writer};
    let good = save_disk("damage", 1024);
    inside_with("damage", "echo first > /home/first\nsync\nseq 1 20000 > /home/big\nsync\necho last > /home/last\n", &[], Some(&good));
    let bytes = fs::read(&good).unwrap();
    let start = save::FIRST as usize * save::SECTOR;
    let mut flipped = bytes.clone();
    for i in 0..40 { flipped[start + 8192 + i * 977] ^= 0x55; }
    let mut random = bytes.clone();
    let mut x = 0x1234_5678_9ABC_DEFFu64;
    for b in &mut random[start..] { x ^= x << 13; x ^= x >> 7; x ^= x << 17; *b = x as u8; }
    // Records that are whole but mean harm: paths to places that aren't saved, and folders in
    // folders, 2,000 deep, that are then removed in one go.
    let mut tricky = bytes.clone();
    let deep = format!("/home{}", "/d".repeat(2040));
    let mut out = vec![];
    let mut w = Writer::new(Log::new(head(&good)), |at, b: &[u8]| { out.push((at as usize * save::SECTOR, b.to_vec())); Ok(()) });
    for p in ["/proc/x", "/run/axiom/x", "/../../axiom/shell", "/axiom/shell", "/tmp/../axiom/shell", "//dev//null", "/", "..", "/home/fine"] { w.add(save::FILE, 0o644, 1, p.as_bytes(), b"tricked").unwrap(); }
    w.add(save::FILE, 0o644, u64::MAX, b"/home/late", b"tricked").unwrap();
    w.add(save::FILE, 0o644, 1, b"/home/\xFF\xFE", b"no name").unwrap();
    w.add(save::FILE, 0o644, 1, format!("{deep}/e").as_bytes(), b"deep").unwrap();
    w.add(save::GONE, 0, 0, b"/home/d", b"").unwrap();
    w.add(save::FOLDER, 0o755, 1, deep.as_bytes(), b"").unwrap();
    let log = w.finish().unwrap();
    let mut w = Writer::new(log, |at, b: &[u8]| { out.push((at as usize * save::SECTOR, b.to_vec())); Ok(()) });
    w.add(save::GONE, 0, 0, b"/home/d", b"").unwrap();
    w.add(save::FOLDER, 0o755, 1, deep.as_bytes(), b"").unwrap();
    w.finish().unwrap();
    for (at, b) in out { tricky[at..at + b.len()].copy_from_slice(&b); }
    let cases: [(&str, Vec<u8>, &str, &[&str]); 5] = [
        ("short", bytes[..start + 40 * 512].to_vec(), "cat /home/first\nsync\necho synced\necho x > /home/x\nsync /home/x\necho said $?", &["first\n", "some files weren't brought back", "synced", "said 1"]),
        ("tiny", bytes[..1024].to_vec(), "echo on", &["some files weren't brought back", "on\n"]),
        ("flipped", flipped, "cat /home/first\nls /home", &["first\n", "1 saves put back"]),
        ("random", random, "echo on", &["0 saves put back", "on\n"]),
        ("tricky", tricky, "cat /home/fine\ncat /proc/x /run/axiom/x /dev/null\nmv /home/d /tmp/d\nsync /home/fine\necho gone $?\nls /home\nbusybox stat -c 'late %Y' /home/late", &["tricked", "2 saves put back", "gone 0", "late 18446744073\n"]),
    ];
    std::thread::scope(|s| for (name, b, script, want) in &cases { s.spawn(move || {
        let p = temp(&format!("damage-{name}.data"));
        fs::write(&p, b).unwrap();
        let t = inside_with(&format!("damage-{name}"), script, &[], Some(&p));
        has(&t, want);
        has(&t, &["script finished with"]);
        assert!(!t.contains("panic"), "{name}: {t}");
        if *name == "tricky" { assert_eq!(t.matches("tricked").count(), 1, "{t}"); }
        // One that couldn't be read to its end must not be written to.
        if want.contains(&"some files weren't brought back") { assert!(fs::read(&p).unwrap() == *b, "{name} was changed"); }
        let _ = fs::remove_file(p);
    }); });
    let _ = fs::remove_file(good);
}

#[test]
fn a_cut_off_save_keeps_what_was_there() {
    if !ready() || !tools() { return; }
    std::thread::scope(|s| for (n, pause) in [0u64, 7, 19, 31].into_iter().enumerate() { s.spawn(move || {
        // Small enough that compact copies are being made all the time as well.
        let (data, disk, sc, out) = (save_disk(&format!("cut{n}"), 2048), temp(&format!("cut{n}.img")), temp(&format!("cut{n}.sh")), temp(&format!("cut{n}.txt")));
        axiom_host::make_disk(&disk, &[]).unwrap();
        fs::write(&sc, "busybox sh -c 'i=1; while true; do seq $i 9000 > /home/big; echo $i > /home/new; mv /home/new /home/count; sync; echo synced $i; i=$((i+1)); done'\n").unwrap();
        let mut c = axiom_host::scripted(&disk, &sc, Some(&data)).unwrap().arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
        let said = || String::from_utf8_lossy(&fs::read(&out).unwrap_or_default()).lines().filter_map(|l| l.strip_prefix("synced ")?.trim().parse::<u64>().ok()).last().unwrap_or(0);
        let end = Instant::now() + limit();
        while said() < 30 { assert!(Instant::now() < end && c.try_wait().unwrap().is_none(), "{}", fs::read_to_string(&out).unwrap_or_default()); std::thread::sleep(Duration::from_millis(3)); }
        std::thread::sleep(Duration::from_millis(pause));
        c.kill().unwrap();
        c.wait().unwrap();
        let last = said();
        let t = inside_with(&format!("cut{n}b"), "echo count $(cat /home/count)\nbusybox sh -c 'echo count $(cat /home/count) from $(head -n 1 /home/big) to $(tail -n 1 /home/big)'\nls /home", &[], Some(&data));
        let line = t.lines().find(|l| l.contains(" from ")).unwrap_or_else(|| panic!("{t}"));
        let v: Vec<u64> = line.split(' ').filter_map(|w| w.parse().ok()).collect();
        // The one after may have been kept too, whole. The two files may be one save apart: a
        // save can also happen between them, by the clock.
        assert!(v.len() == 3 && v[0] >= last && v[0] <= last + 1 && v[1] >= v[0] && v[1] <= last + 1 && v[2] == 9000, "synced {last}, then {line}\n{t}");
        for f in [data, disk, sc, out] { let _ = fs::remove_file(f); }
    }); });
}

/// QEMU writes down every write and flush in order (in the form of Linux's dm-log-writes). Here the
/// power fails after each one, also with some of the writes since the last flush missing. What
/// comes back has to be the last thing flushed or the next, never less and never a mixture.
#[test]
fn a_power_cut_at_any_write_leaves_a_whole_save() {
    if !ready() || !tools() { return; }
    use axiom_host::save;
    type State = std::collections::BTreeMap<Vec<u8>, Vec<u8>>;
    let state = |disk: &[u8]| -> State {
        let mut all = State::new();
        let get = |at: u64, b: &mut [u8]| { b.copy_from_slice(&disk[at as usize * 512..][..b.len()]); Ok(()) };
        let f = save::replay(save::Header::newest(disk).expect("no good header"), disk.len() as u64 / 512, get, || 1 << 30, |b| for e in b { if e.kind == save::GONE { all.remove(&e.path); } else { all.insert(e.path, e.data); } });
        assert!(f.whole);
        all
    };
    let (data, disk, sc, out, log) = (save_disk("order", 256), temp("order.img"), temp("order.sh"), temp("order.txt"), temp("order.log"));
    let mut now = fs::read(&data).unwrap();
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&sc, "busybox sh -c 'rm /programs/hello-dos.com; for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14; do seq $i 3000 > /home/some; echo $i > /home/new; mv /home/new /home/count; sync; done'\n").unwrap();
    fs::File::create(&log).unwrap().set_len(64 << 20).unwrap();
    let file = |k: &str, p: &Path| format!("{k}.driver=raw,{k}.file.driver=file,{k}.file.filename={}", axiom_host::plain(p));
    let c = axiom_host::scripted(&disk, &sc, None).unwrap().arg("-drive").arg(format!("if=virtio,driver=blklogwrites,{},{}", file("file", &data), file("log", &log)))
        .arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "writing down what is written", limit(), &out);
    let t = fs::read_to_string(&out).unwrap();
    has(&t, &["0 saves put back", "save disk: made compact"]);
    // The first sector says how many entries follow. Each has a sector of its own, then its data.
    let b = fs::read(&log).unwrap();
    let word = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
    let (mut at, mut steps) = (512, vec![vec![]]);
    for _ in 0..word(16) {
        let (sector, count, flags) = (word(at) as usize, word(at + 8) as usize, word(at + 16));
        if flags & 1 != 0 { steps.push(vec![]); }
        if count > 0 { steps.last_mut().unwrap().push((sector * 512, &b[at + 512..][..count * 512])); }
        at += 512 + count * 512;
    }
    let mut x = 0x5EED_0004_0001u64;
    let count = |s: &State| s.get(&b"/home/count"[..]).map_or(0, |v| String::from_utf8_lossy(v).trim().parse::<u32>().unwrap());
    let (mut cuts, mut last) = (0, state(&now));
    for writes in &steps {
        let mut after = now.clone();
        for (at, d) in writes { after[*at..at + d.len()].copy_from_slice(d); }
        let next = state(&after);
        // A flush makes things last, so what it leaves behind can't be older than what was there.
        assert!((count(&last)..=count(&last) + 1).contains(&count(&next)), "from save {} to {}:\n{t}", count(&last), count(&next));
        for n in 0..writes.len() * 40 {
            let mut cut = now.clone();
            for (i, (at, d)) in writes.iter().enumerate() { for (j, s) in d.chunks(512).enumerate() {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                // Once everything up to a point, and then whatever the disk happened to do first.
                if if n < writes.len() { i <= n } else { x >> 20 & 7 != 0 } { cut[at + j * 512..][..512].copy_from_slice(s); }
            } }
            let got = state(&cut);
            assert!(got == last || got == next, "cut {n} of {} writes mixes two saves:\n{t}", writes.len());
            cuts += 1;
        }
        (now, last) = (after, next);
    }
    assert!(now == fs::read(&data).unwrap(), "the log isn't all that was written");
    assert!(cuts > 500 && last[&b"/home/count"[..]] == b"14\n", "{cuts} cuts\n{t}");
    for f in [data, disk, sc, out, log] { let _ = fs::remove_file(f); }
}

#[test]
fn a_full_save_disk_is_explained() {
    if !ready() || !tools() { return; }
    let data = save_disk("full", 256); // 124 KB in each half
    let t = inside_with("full1", "busybox sh -c 'for i in 1 2 3 4 5 6 7 8 9 10 11 12; do seq $i 5000 > /home/some; sync /home/some || echo failed $i; done'\necho before > /home/kept\nsync\n\
        seq 1 40000 > /home/huge\nsync /home/huge\necho full $?\nsync /home/huge\necho again $?\nrm /home/huge\nsync /home/kept\necho emptied $?\n\
        seq 1 40000 > /home/huge\nsync /home/huge\necho refilled $?\nrm /home/huge\necho after > /home/kept\nsync /home/kept\necho room $?\n", &[], Some(&data));
    has(&t, &["save disk: made compact", "full 1", "again 1", "emptied 0", "refilled 1", "room 0"]);
    assert!(!t.contains("failed"), "{t}");
    // Once each time it fills up, not once for every try.
    assert_eq!(t.matches("[axiom] the save disk is full").count(), 2, "{t}");
    let t = inside_with("full2", "cat /home/kept\ntail -n 1 /home/some\nls /home\n", &[], Some(&data));
    has(&t, &["after\n5000\n"]);
    assert!(!t.contains("huge"), "{t}");
    let _ = fs::remove_file(data);
}

/// Other systems' disks may start with zeros too: ext4 does.
#[test]
fn a_strange_disk_is_left_alone() {
    if !ready() || !tools() { return; }
    let data = temp("strange.data");
    let mut b: Vec<u8> = (0..1 << 20).map(|i: u32| if i < 1024 { 0 } else { (i.wrapping_mul(0x9E37_79B1) >> 24) as u8 }).collect();
    b[1080..1082].copy_from_slice(&[0x53, 0xEF]);
    fs::write(&data, &b).unwrap();
    let t = inside_with("strange", "echo x > /home/x\nsync /home/x\necho said $?\ncat /proc/mounts\n", &[], Some(&data));
    has(&t, &["disk 1 isn't a save disk and is left alone", "no save disk: files won't be kept", "said 0", "axiom / ramfs", "script finished with 0"]);
    assert!(fs::read(&data).unwrap() == b, "the disk was changed");
    let _ = fs::remove_file(data);
}

extern crate alloc;
#[path = "../system/font/draw.rs"]
#[allow(dead_code)]
mod draw;
/// How wide a text is on the screen.
fn width(text: &str, f: &draw::Face) -> i32 { let strokes: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin")); text.chars().map(|c| draw::paint(strokes, draw::place(strokes, c), f).advance).sum() }
/// Whether this text is somewhere on the screen, drawn as this computer draws it: every dot that is no part of a letter in
/// one colour, or nearly, every dot that is all letter in another. Says where it ends: the first column after it, and its top.
fn shown(p: &[u8], text: &str, f: &draw::Face) -> Option<(i32, i32)> {
    let strokes: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
    let (mut x, mut full, mut none, mut over) = (0, Vec::new(), Vec::new(), Vec::new());
    for c in text.chars() {
        let g = draw::paint(strokes, draw::place(strokes, c), f);
        for (i, d) in g.dots.iter().enumerate() {
            let (dx, dy) = (i as i32 % g.w - g.left, i as i32 / g.w);
            // A letter's picture may reach into its neighbours'.
            if (0..g.advance).contains(&dx) { match d { 0 => none.push((x + dx, dy)), 255 => full.push((x + dx, dy)), _ => {} } } else if *d > 0 { over.push((x + dx, dy)); }
        }
        x += g.advance;
    }
    none.retain(|d| !over.contains(d));
    full.retain(|d| !over.contains(d));
    let at = |x: i32, y: i32| { let i = ((y * 1280 + x) * 3) as usize; &p[i..i + 3] };
    // Small letters cover no dot wholly. Then it has to be black on white, each dot as grey as it should be.
    if full.len() <= 4 {
        let mut dots = Vec::new();
        let mut x = 0;
        for c in text.chars() { let g = draw::paint(strokes, draw::place(strokes, c), f); for (i, d) in g.dots.iter().enumerate() { let dx = i as i32 % g.w - g.left; if (0..g.advance).contains(&dx) && !over.contains(&(x + dx, i as i32 / g.w)) { dots.push((x + dx, i as i32 / g.w, 255 - d)); } } x += g.advance; }
        dots.sort_by_key(|d| d.2);
        return (0..800 - f.h).flat_map(|y| (0..1280 - x).map(move |x| (x, y))).find(|&(x, y)| dots.iter().all(|d| at(x + d.0, y + d.1).iter().all(|a| a.abs_diff(d.2) < 3))).map(|(left, y)| (left + x, y));
    }
    (0..800 - f.h).flat_map(|y| (0..1280 - x).map(move |x| (x, y))).find(|&(x, y)| {
        let (ink, ground) = (at(x + full[0].0, y + full[0].1), at(x + none[0].0, y + none[0].1));
        let near = |a: &[u8]| a.iter().zip(ground).all(|(a, b)| a.abs_diff(*b) < 12);
        // Where two strokes of a letter only just cover a dot together, it may be a shade short.
        !near(ink) && full.iter().all(|d| at(x + d.0, y + d.1).iter().zip(ink).all(|(a, b)| a.abs_diff(*b) < 4)) && none.iter().all(|d| near(at(x + d.0, y + d.1)))
    }).map(|(left, y)| (left + x, y))
}
/// Waits until all of these are on the screen.
fn shows(d: &mut Desk, what: &str, words: &[&str], f: &draw::Face) {
    let end = d.r.end.min(Instant::now() + Duration::from_secs(15));
    loop {
        let p = d.r.picture();
        let gone: Vec<_> = words.iter().filter(|w| shown(&p, w, f).is_none()).collect();
        if gone.is_empty() { return; }
        if Instant::now() > end { fs::write(std::env::temp_dir().join("axiom-shows.ppm"), [b"P6 1280 800 255\n".to_vec(), p].concat()).unwrap(); panic!("{what} doesn't show {gone:?}{}\n{}", if Instant::now() > d.r.end { ", and the time for the whole test is over" } else { "" }, d.log()); }
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Waits until a text, such as a window's title, is nowhere on the screen any more.
fn goes(d: &mut Desk, text: &str) {
    let end = d.r.end.min(Instant::now() + Duration::from_secs(15));
    loop {
        let p = d.r.picture();
        if [&draw::UI, &draw::BOLD].iter().all(|f| shown(&p, text, f).is_none()) { return; }
        assert!(Instant::now() < end, "{text} stays\n{}", d.log());
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// This computer's zone, as a window is told it, and another time.
fn place<'a>(zone: &'a str, clock: &'a str) -> [String; 4] { ["-fw_cfg".into(), format!("name=opt/axiom/zone,string={zone}"), "-rtc".into(), format!("base={clock}")] }
/// Shortly before clocks go forward in Lisbon, with time enough to start also without KVM, and a line for a script that waits until they have.
fn nearly() -> (&'static str, &'static str) { (if limit() > Duration::from_secs(120) { "2026-03-29T00:55:00" } else { "2026-03-29T00:59:35" }, "busybox sh -c 'until [ $(busybox date +%H) = 02 ]; do busybox sleep 1; done'\n") }
#[test]
fn the_clock_shows_local_time() {
    if !ready() || !tools() { return; }
    let desk = |name: &str, zone: &str, clock: &str, files: &[(&str, &[u8])]| { let p = place(zone, clock); let mut d = desk_starting(name, None, files, &p.each_ref().map(|s| s.as_str())[if zone.is_empty() { 2.. } else { 0.. }]); d.appears(1); d };
    // Nobody said where this is, and a name that is none.
    for (i, zone) in ["", "../UTC", "Nowhere/Here"].iter().enumerate() { shows(&mut desk(&format!("clock-none-{i}"), zone, "2026-12-28T17:05:05", &[]), "The clock", &["17:05 UTC"], &draw::UI); }
    shows(&mut desk("clock-half", "America/New_York", "2026-12-28T17:05:05", &[("/etc/axiom/settings", b"clock 12\n")]), "The clock", &["12:05 PM"], &draw::UI);
    // The settings file counts more than what the window was told. Then clocks go forward.
    let mut d = desk("clock-spring", "Asia/Tokyo", nearly().0, &[("/etc/axiom/settings", b"zone Europe/Lisbon\n")]);
    shows(&mut d, "The clock", &["00:5"], &draw::UI);
    assert!(shown(&d.r.picture(), "UTC", &draw::UI).is_none());
    if limit() > Duration::from_secs(120) { d.r.end += Duration::from_secs(330); }
    while shown(&d.r.picture(), "02:00", &draw::UI).is_none() { d.r.wait("the clock to go forward"); }
}
#[test]
fn linux_programs_see_local_time() {
    if !ready() || !tools() { return; }
    let (now, wait) = nearly();
    let p = place("Europe/Lisbon", now);
    let (t, _) = attempt_with(axiom_host::Net::Closed, "local", &format!("busybox date '+first %H:%M %z'\nbusybox date -d @1783209600 '+july %H:%M %Z'\n{wait}busybox date '+then %H:%M %z'\nbusybox env TZ=Asia/Tokyo busybox date '+there %H:%M'\n"), &[], None, limit(), &p.each_ref().map(|s| s.as_str()));
    // TZ with a name is looked up in the folder of zones too.
    has(&t, &["first 00:5", "july 01:00 WEST", "then 02:00 +0100", "there 10:00"]);
}
/// This computer's `date` says what is right.
#[test]
fn windows_programs_see_local_time() {
    if !ready() || !tools() { return; }
    // Dublin once more, the way its own law has it: winter is what differs. Not every computer's file says it so.
    let odd = [&b"TZif2"[..], &[0; 15], &[0; 16], &[0, 0, 0, 1, 0, 0, 0, 1], &[0; 7], b"TZif2", &[0; 15], &[0; 16], &[0, 0, 0, 1, 0, 0, 0, 1], &[0; 7], b"\nIST-1GMT0,M10.5.0,M3.5.0/1\n"].concat();
    let all = [
        ("Europe/Lisbon", "1 0 0 -60 WET WEST [0, 10, 0, 5, 2, 0, 0, 0] [0, 3, 0, 5, 1, 0, 0, 0]", "0 1 -3600", ["0 +0000 WET", "1 +0100 WEST"]),
        ("Europe/Dublin", "1 0 0 -60 GMT IST [0, 10, 0, 5, 2, 0, 0, 0] [0, 3, 0, 5, 1, 0, 0, 0]", "0 1 -3600", ["0 +0000 GMT", "1 +0100 IST"]),
        ("Test/Dublin", "1 0 0 -60 GMT IST [0, 10, 0, 5, 2, 0, 0, 0] [0, 3, 0, 5, 1, 0, 0, 0]", "0 1 -3600", ["0 +0000 GMT", "1 +0100 IST"]),
        ("Asia/Kolkata", "0 -330 0 0 IST IST [0, 0, 0, 0, 0, 0, 0, 0] [0, 0, 0, 0, 0, 0, 0, 0]", "-19800 0 0", ["0 +0530 IST", "0 +0530 IST"]),
        // Clocks change at 24:00 there, which Windows can only say as a day of one year.
        ("America/Santiago", "2 240 0 -60 -04 -03 [2026, 4, 0, 5, 0, 0, 0, 0] [2026, 9, 0, 6, 0, 0, 0, 0]", "14400 1 -3600", ["1 -0300 -03", "0 -0400 -04"]),
        // Only one of the two changes is at 24:00: both are days of this year then.
        ("Africa/Cairo", "1 -120 0 -60 EET EEST [2026, 10, 5, 30, 0, 0, 0, 0] [2026, 4, 5, 24, 0, 0, 0, 0]", "-7200 1 -3600", ["0 +0200 EET", "1 +0300 EEST"]),
        ("Atlantic/Cape_Verde", "0 60 0 0 -01 -01 [0, 0, 0, 0, 0, 0, 0, 0] [0, 0, 0, 0, 0, 0, 0, 0]", "3600 0 0", ["0 -0100 -01", "0 -0100 -01"]),
        ("UTC", "0 0 0 0 UTC UTC [0, 0, 0, 0, 0, 0, 0, 0] [0, 0, 0, 0, 0, 0, 0, 0]", "0 0 0", ["0 +0000 UTC", "0 +0000 UTC"]),
    ];
    let mut script: String = all.iter().map(|a| format!("busybox ln -sf /usr/share/zoneinfo/{0} /etc/localtime\necho [{0}\n/t/times.exe\necho ]{0}\n", a.0)).collect();
    // One that runs hears of another zone, and the kernel does when the minute changes.
    script += "busybox sh -c '/t/times.exe + & busybox sleep 2; busybox ln -sf /usr/share/zoneinfo/Asia/Tokyo /etc/localtime; wait'\n";
    let (dir, exe) = (temp("odd-zone"), Path::new(axiom_host::SOCKETS).with_file_name("times.exe"));
    fs::write(&dir, odd).unwrap();
    let p = place("", "2026-12-28T12:00:25");
    let t = attempt_with(axiom_host::Net::Closed, "win-times", &script, &[("/t/times.exe", &exe), ("/usr/share/zoneinfo/Test/Dublin", &dir)], None, limit(), &p.each_ref().map(|s| s.as_str())[2..]).0;
    let _ = fs::remove_file(dir);
    let said = |when: &str| { let l = t.lines().find_map(|l| l.strip_prefix(&format!("windows {when} "))).unwrap_or_else(|| panic!("{t}")); let w: Vec<&str> = l.split(' ').collect(); assert!(w.len() == 4 && w.iter().all(|o| *o == w[0]), "{l}"); w[0][..2].to_string() };
    assert_eq!([said("first"), said("then")], ["12", "21"], "{t}");
    let date = |zone: &str, t: i64| { let o = Command::new("date").args(["-d", &format!("@{t}"), "+%Y-%m-%d %H:%M:%S %w %j"]).env("TZ", format!(":/usr/share/zoneinfo/{zone}")).output().unwrap(); String::from_utf8(o.stdout).unwrap().trim().to_string() };
    for (zone, says, c, ends) in all {
        let said = part(&t, &format!("[{zone}"), &format!("]{zone}"));
        let mut want = format!("zone {says} same\nc {c}\n");
        for ((name, at), end) in [("january", 1_768_480_496), ("july", 1_784_118_896)].into_iter().zip(ends) {
            want += &format!("{name} local {} {end}\n{name} utc {} 0\n{name} back 0 true\n{name} file 1 0\n{name} there 2 true true\n", date(&zone.replace("Test", "Europe"), at), date("UTC", at));
        }
        // 01:30 on 2026-10-25, and noon on the 32nd of January 2026.
        let twice = match zone { "Europe/Lisbon" | "Europe/Dublin" | "Test/Dublin" => "1792888200 1792891800", "Asia/Kolkata" => "1792872000 1792872000", "America/Santiago" => "1792902600 1792906200", "Africa/Cairo" => "1792881000 1792884600", "UTC" => "1792891800 1792891800", _ => "1792895400 1792895400" };
        let other = match zone { "Asia/Kolkata" | "Atlantic/Cape_Verde" | "UTC" => "0 0 0 0", "America/Santiago" => "3600 0 0 -3600", _ => "0 -3600 3600 0" };
        let ahead = match zone { "Asia/Kolkata" => 19800, "America/Santiago" => -10800, "Atlantic/Cape_Verde" => -3600, "Africa/Cairo" => 7200, _ => 0 };
        want += &format!("twice {twice} odd 2026-02-01 12:00:00 0 032\nby the other clock {other}\nempty 1 {ahead}\nyear 0\nno day 0 7\nmade up 1 8\nnonsense 0 8\n");
        assert_eq!(said, want, "{zone}\n{t}");
    }
}
/// Clocks go forward while they run.
#[test]
fn windows_and_dos_programs_follow_the_clock() {
    if !ready() || !tools() { return; }
    let (exe, dos) = (Path::new(axiom_host::SOCKETS).with_file_name("times.exe"), Path::new(axiom_host::TONES).with_file_name("hours"));
    let (now, wait) = nearly();
    let p = place("Europe/Lisbon", now);
    let t = attempt_with(axiom_host::Net::Closed, "go-forward", &format!("/t/times.exe + &\n/t/hours.com\n{wait}busybox sleep 4\n"), &[("/t/times.exe", &exe), ("/t/hours.com", &dos)], None, limit(), &p.each_ref().map(|s| s.as_str())).0;
    has(&t, &["windows first 00:5", "windows then 02:00 02:00 02:00 02:00\n", "dos 00:5"]);
    assert!(t.contains("dos 02:00 01\n") || t.contains("dos 02:00 02\n"), "{t}");
}
/// Clicks at a word in the Settings window, once it is there.
fn at_word(d: &mut Desk, word: &str) {
    let bold = matches!(word, "Time zone" | "Clock" | "Keyboard");
    let f = if bold { &draw::BOLD } else { &draw::UI };
    shows(d, "Settings", &[word], f);
    let (right, y) = shown(&d.r.picture(), word, f).unwrap();
    d.r.click(right as u32 - 6, y as u32 + 10, 1);
    // Whoever clicks again at once clicks twice.
    std::thread::sleep(Duration::from_millis(600));
}
/// The time with this before the minutes and this after them, somewhere on the screen. Says which minute.
fn minute(d: &mut Desk, f: &draw::Face, hour: &str, end: &str) -> Option<i32> { let p = d.r.picture(); (0..30).find(|m| shown(&p, &format!("{hour}:{m:02}{end}"), f).is_some()) }
fn shows_time(d: &mut Desk, f: &draw::Face, hour: &str, end: &str) { while minute(d, f, hour, end).is_none() { d.r.wait(&format!("{hour} o'clock{end}\n{}", fs::read_to_string(&d.out).unwrap_or_default())); } }
const DEAD: &str = "Letters that take two keys, like ê, can't be typed yet.";
const LAST: &str = "These choices last until AXIOM is turned off.";
/// All that a person does there: with the mouse, with keys alone, and what is still so after a restart.
#[test]
fn settings_are_chosen_in_a_window() {
    if !ready() || !tools() { return; }
    let data = save_disk("settings", 1024);
    let start = |n: usize, seconds: &str, more: &[(&str, &[u8])]| { let p = place("", &format!("2026-07-01T12:00:{seconds}")); let mut d = desk_starting(&format!("settings-{n}"), Some(&data), more, &p.each_ref().map(|s| s.as_str())[2..]); d.appears(1); d };
    let mut d = start(0, "05", &[("/etc/axiom/settings", b"# mine\r\nkey Win+E  files\nclock 24\r\ngame.a.limit 60")]);
    d.menu(SETTINGS);
    shows(&mut d, "Settings", &["Settings", "Time zone", "Clock", "Keyboard"], &draw::BOLD);
    shows(&mut d, "Settings", &["UTC", "24 hours, like 15:05", "US"], &draw::UI);
    shows_time(&mut d, &draw::BIG, "12", " UTC");
    let p = d.r.picture();
    assert!(shown(&p, LAST, &draw::UI).is_none() && shown(&p, DEAD, &draw::UI).is_none());
    keep_picture(&mut d, "settings");
    // Going in and back changes nothing, neither here nor on the disk.
    at_word(&mut d, "Time zone");
    shows(&mut d, "The regions", &["UTC", "Africa", "Europe", "Pacific", "Back"], &draw::UI);
    at_word(&mut d, "Back");
    shows(&mut d, "Settings", &["24 hours, like 15:05"], &draw::UI);
    at_word(&mut d, "Time zone");
    at_word(&mut d, "Europe");
    shows(&mut d, "The places", &["Amsterdam", "Netherlands"], &draw::UI);
    // The next one with that letter, and it comes into sight.
    d.keys("o");
    shows(&mut d, "The places", &["Oslo", "Norway"], &draw::UI);
    keep_picture(&mut d, "settings-places");
    at_word(&mut d, "Oslo");
    shows(&mut d, "Settings", &["Europe/Oslo"], &draw::UI);
    shows_time(&mut d, &draw::BIG, "14", "");
    shows_time(&mut d, &draw::UI, "14", "");
    // Someone who clicks twice, or once too often, opens the list, and doesn't choose what lies under the pointer then.
    let (right, y) = shown(&d.r.picture(), "24 hours, like 15:05", &draw::UI).unwrap();
    d.r.click(right as u32 - 6, y as u32 + 10, 3);
    shows(&mut d, "The clock's list", &["24 hours, like 15:05", "12 hours, like 3:05 PM", "Back"], &draw::UI);
    d.keys("esc");
    shows_time(&mut d, &draw::BIG, "14", "");
    d.keys("ret");
    std::thread::sleep(Duration::from_millis(600));
    at_word(&mut d, "12 hours, like 3:05 PM");
    shows_time(&mut d, &draw::BIG, "2", " PM");
    // Each list is seen from where its marked line is, not from where the one before was.
    d.r.point(760, 540);
    d.keys("up ret ret backspace");
    shows(&mut d, "The regions, after the places", &["UTC", "Africa", "Europe", "Pacific", "Back"], &draw::UI);
    d.keys("ret ret down ret");
    shows(&mut d, "The clock's list, after the places", &["24 hours, like 15:05", "12 hours, like 3:05 PM"], &draw::UI);
    d.keys("esc");
    // Keys alone: the third line, a letter, Escape and once more.
    d.keys("down ret d d esc ret d backspace");
    shows(&mut d, "Settings", &["Europe/Oslo", "US"], &draw::UI);
    // The second line with an S, and then one further up with the wheel.
    d.keys("ret s s ret");
    shows(&mut d, "Settings", &["Swedish and Finnish", DEAD, "SE"], &draw::UI);
    d.keys("ret");
    shows(&mut d, "The keyboards", &["Swedish and Finnish", "Portuguese", "Back"], &draw::UI);
    d.r.button("wheel-up", true);
    d.r.button("wheel-up", false);
    d.keys("ret");
    shows(&mut d, "Settings", &["Italian"], &draw::UI);
    d.keys("ret n ret");
    shows(&mut d, "Settings", &["Norwegian", DEAD, "NO"], &draw::UI);
    keep_picture(&mut d, "settings-chosen");
    // Opening it again finds the one that is there, also from its picture on the desktop.
    d.menu(SETTINGS);
    d.r.click(48, 24 + 5 * 92 + 24, 2);
    std::thread::sleep(Duration::from_millis(500));
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_millis(500));
    assert!(shown(&d.r.picture(), "Norwegian", &draw::UI).is_none(), "there were two of them");
    d.terminal("e c h o spc semicolon apostrophe bracket_left spc shift+less spc shift+7 h o m e shift+7 o");
    d.menu(0);
    d.off("turning off after choosing");
    let look = "busybox od -An -c /etc/axiom/settings\nbusybox cat -v /etc/axiom/settings\ncat /home/o\nbusybox date -d @1783209600 '+july %H:%M %Z'\n";
    has(&inside_with("settings-look", look, &[], Some(&data)), &["# mine^M\nkey Win+E  files\nclock 12^M\ngame.a.limit 60\nzone Europe/Oslo\nkeys no\n", "\nøæå\n", "july 02:00 CEST"]);
    let was = fs::read(&data).unwrap();
    let named = |b: &[u8]| b.windows(8).filter(|w| *w == b"settings").count();
    let mut d = start(1, "35", &[]);
    d.menu(SETTINGS);
    shows(&mut d, "Settings after a restart", &["Europe/Oslo", "12 hours, like 3:05 PM", "Norwegian", "NO"], &draw::UI);
    // What is chosen already is marked, also far down in a list.
    d.keys("ret ret ret");
    shows(&mut d, "Settings", &["Europe/Oslo", "Norwegian"], &draw::UI);
    // The time in the window goes on by itself.
    let first = minute(&mut d, &draw::BIG, "2", " PM").expect("no time in the window");
    while minute(&mut d, &draw::BIG, "2", " PM").is_none_or(|m| m == first) { d.r.wait("the next minute"); }
    d.menu(0);
    d.off("turning off after looking");
    assert_eq!(named(&fs::read(&data).unwrap()), named(&was), "looking at them saved them");
    let _ = fs::remove_file(data);
}
/// What stands in the file's place may be anything. None of it is lost.
#[test]
fn a_choice_destroys_no_file() {
    if !ready() || !tools() { return; }
    let go = "f=/etc/axiom/settings\nmkdir $f; echo kept > $f/in\necho stage1\nread x\ncat $f/in > /home/one\nrm -r $f; busybox head -c 100000 /dev/zero > $f\necho stage2\nread x\nbusybox stat -c %s $f > /home/two\nrm $f; echo 'clock 24' > /home/mine; busybox ln -s /home/mine $f\necho stage3\nread x\nbusybox readlink $f > /home/three; cat /home/mine >> /home/three; mv /home/mine /home/away\necho stage4\nread x\nbusybox readlink $f > /home/lost; busybox ls /home/mine >> /home/lost 2>&1; mv /home/away /home/mine\nrm /etc/localtime; mkdir /etc/localtime; echo kept > /etc/localtime/in\necho stage5\nread x\ncat /etc/localtime/in $f > /home/four\necho finished\n";
    let data = save_disk("destroys", 1024);
    let mut d = desk_with("destroys", &data, &[("/t/go", go.as_bytes())]);
    d.terminal("b u s y b o x spc s h spc slash t slash g o");
    shows(&mut d, "The script", &["stage1"], &draw::MONO);
    d.menu(SETTINGS);
    // Each time: the clock's other hours, then on in the terminal behind.
    let next = |d: &mut Desk, stage: &str| { d.r.click(370, 776, 1); d.keys("ret"); shows(d, "The script", &[stage], &draw::MONO); d.r.click(540, 776, 1); std::thread::sleep(Duration::from_millis(300)); };
    d.keys("down ret down ret");
    shows(&mut d, "Settings, about a folder", &["/etc/axiom/settings is no ordinary file, so", "24 hours, like 15:05"], &draw::UI);
    keep_picture(&mut d, "settings-no-file");
    // It has been read when the next key comes.
    d.keys("down");
    std::thread::sleep(Duration::from_millis(300));
    assert!(shown(&d.r.picture(), "/etc/axiom/settings is no ordinary file, so", &draw::UI).is_none(), "the reason is still there");
    d.keys("up");
    next(&mut d, "stage2");
    d.keys("ret down ret");
    shows(&mut d, "Settings, about a large file", &["The settings file is too large, so nothing was", "24 hours, like 15:05"], &draw::UI);
    next(&mut d, "stage3");
    d.keys("ret down ret");
    shows(&mut d, "Settings, through a link", &["12 hours, like 3:05 PM"], &draw::UI);
    next(&mut d, "stage4");
    d.keys("ret up ret");
    shows(&mut d, "Settings, about a link to nowhere", &["/etc/axiom/settings is no ordinary file, so"], &draw::UI);
    next(&mut d, "stage5");
    // From the clock up to the zone, and there from UTC to Africa and its first place.
    d.keys("up ret down ret ret");
    shows(&mut d, "Settings, about programs", &["Africa/Abidjan", "Programs keep their old time: /etc/localtime"], &draw::UI);
    d.r.click(370, 776, 1);
    d.keys("ret");
    shows(&mut d, "The script", &["finished"], &draw::MONO);
    d.menu(0);
    d.off("turning off after all four");
    has(&inside_with("destroys-look", "cd /home\nbusybox tail -n 9 one two three lost four\n", &[], Some(&data)), &["==> one <==\nkept\n", "==> two <==\n100000\n", "==> three <==\n/home/mine\nclock 12\n", "==> lost <==\n/home/mine\nls: /home/mine: No such file or directory\n", "==> four <==\nkept\nclock 12\nzone Africa/Abidjan\n"]);
    let _ = fs::remove_file(data);
}
/// A person's own file in the place of `/etc/localtime` has no name, and there is no way back to it in the window: only who picks another zone gives it up.
#[test]
fn a_zone_of_ones_own_stays_until_another_is_chosen() {
    if !ready() || !tools() { return; }
    let data = save_disk("own-zone", 128);
    inside_with("own-zone-before", "rm /etc/localtime\ncp /usr/share/zoneinfo/Asia/Tokyo /etc/localtime\n", &[], Some(&data));
    let p = place("", "2026-07-01T12:00:05");
    let mut d = desk_starting("own-zone", Some(&data), &[], &p.each_ref().map(|s| s.as_str())[2..]);
    d.appears(1);
    d.menu(SETTINGS);
    shows(&mut d, "Settings", &["your own file"], &draw::UI);
    d.keys("ret");
    shows(&mut d, "The regions", &["your own file", "UTC", "Africa", "Back"], &draw::UI);
    d.keys("ret");
    shows(&mut d, "Settings", &["your own file", "24 hours, like 15:05"], &draw::UI);
    shows_time(&mut d, &draw::BIG, "21", "");
    // The last region is a page further down, and the first line a page up from there.
    d.keys("ret pgdn ret");
    shows(&mut d, "The last region", &["Apia", "Samoa"], &draw::UI);
    d.keys("backspace pgup ret");
    shows(&mut d, "Settings", &["your own file", "24 hours, like 15:05"], &draw::UI);
    assert!(shown(&d.r.picture(), LAST, &draw::UI).is_none());
    // Too much for the save disk.
    d.terminal("c p spc slash b i n slash b u s y b o x spc b");
    d.said("the save disk is full", 1);
    shows(&mut d, "What AXIOM says", &["The save disk is full"], &draw::BOLD);
    d.keys("ret");
    d.r.click(370, 776, 1);
    shows(&mut d, "Settings, with a full disk", &["your own file", LAST], &draw::UI);
    d.keys("ret down ret");
    shows_time(&mut d, &draw::BIG, "12", " UTC");
    drop(d);
    let _ = fs::remove_file(data);
}
#[test]
fn the_list_of_places_may_be_missing() {
    if !ready() { return; }
    let mut d = desk_starting("no-places", None, &[("/usr/share/zoneinfo/zone.tab", b"nonsense\n")], &[]);
    d.appears(1);
    shows(&mut d, "What a start without a save disk says", &["Files won't be kept"], &draw::BOLD);
    d.keys("ret");
    d.menu(SETTINGS);
    shows(&mut d, "Settings", &[LAST], &draw::UI);
    d.keys("ret");
    shows(&mut d, "Settings", &["The list of places can't be read.", "24 hours, like 15:05"], &draw::UI);
}
/// Without a disk to keep it on, and on the smallest screen there is: every line of the menu, the window and its messages are in sight.
#[test]
fn settings_fit_on_a_small_screen() {
    if !ready() { return; }
    let mut d = desk_starting("tiny", None, &[("/etc/axiom/settings", b"zone Europe/Kiev\n")], &[&["-global", "VGA.xres=640", "-global", "VGA.yres=480"], &PATIENT[..]].concat());
    d.hold_shift();
    d.said(" free, screen 640x480", 1);
    d.said("kernel ready", 1);
    // Clicks are given as if the screen had its usual size.
    let click = |d: &mut Desk, x: u32, y: u32, times: u32| { d.r.click(x * 2, y * 800 / 480, times); std::thread::sleep(Duration::from_millis(600)); };
    shows(&mut d, "The desktop", &["Safe start"], &draw::UI);
    // Two messages lie over the window with the programs: that nothing is kept, and what a safe start is.
    for (title, key) in [("Safe start", "ret"), ("Files won't be kept", "ret"), ("Programs", "alt+f4")] {
        shows(&mut d, "The front window", &[title], &draw::BOLD);
        d.keys(key);
        std::thread::sleep(Duration::from_millis(500));
    }
    click(&mut d, 58, 456, 1);
    shows(&mut d, "The menu", &["Terminal", "Programs", "Settings", "About AXIOM", "Restart", "Turn off"], &draw::UI);
    keep_picture(&mut d, "settings-tiny-menu");
    d.keys("esc");
    // The sixth picture on the desktop lies in a second column.
    std::thread::sleep(Duration::from_millis(300));
    keep_picture(&mut d, "settings-tiny-desktop");
    click(&mut d, 24 + 96 + 24, 24 + 92 + 24, 2);
    shows(&mut d, "Settings", &["Europe/Kiev", "24 hours, like 15:05", LAST], &draw::UI);
    d.r.point(1200, 100);
    // This zone isn't in the list of places. Its line comes first, and whoever goes in and presses Enter still has it.
    d.keys("ret");
    shows(&mut d, "The regions", &["Europe/Kiev", "UTC", "Africa"], &draw::UI);
    d.keys("ret");
    shows(&mut d, "Settings", &["Europe/Kiev", "24 hours, like 15:05"], &draw::UI);
    d.keys("down down ret f ret");
    shows(&mut d, "Settings", &["French", DEAD, LAST, "FR"], &draw::UI);
    keep_picture(&mut d, "settings-tiny");
}
/// A zone that somebody chose is there after a restart, and a start that chose nothing writes nothing.
#[test]
fn a_chosen_zone_stays() {
    if !ready() || !tools() { return; }
    let data = save_disk("zone", 1024);
    const LOOK: &str = "busybox date '+now %H %z'\nbusybox readlink /etc/localtime\ncat /etc/timezone\n";
    let start = |n: usize, zone: &str, script: &str| {
        let p = place(zone, "2026-12-28T12:00:20");
        attempt_with(axiom_host::Net::Closed, &format!("zone-{n}"), &format!("{LOOK}{script}"), &[], Some(&data), limit(), &p.each_ref().map(|s| s.as_str())).0
    };
    let is = |t: &str, clock: &str, zone: &str| has(t, &[&format!("now {clock}\n/usr/share/zoneinfo/{zone}\n{zone}\n")]);
    // How often a save names the two files that follow a choice.
    let saved = || { let b = fs::read(&data).unwrap(); [&b"localtime"[..], b"timezone"].map(|n| b.windows(n.len()).filter(|w| *w == n).count()) };
    // A name that is none isn't given to programs either.
    is(&start(0, "Nowhere/Here", ""), "12 +0000", "UTC");
    assert_eq!(saved(), [0, 0], "nobody chose that");
    // This computer has moved, and nothing was chosen, so nothing about it may have been saved. The file is changed as Notes would, and nobody tells the kernel.
    let t = start(1, "America/New_York", &format!("echo 'zone Asia/Kolkata' > /etc/axiom/settings\nbusybox sh -c 'until [ $(busybox date +%z) = +0530 ]; do busybox sleep 1; done'\n{LOOK}echo 'zone Nowhere/Secret' > /etc/axiom/settings\necho 'zone Asia/Kolkata' >> /etc/axiom/settings\n"));
    is(&t, "07 -0500", "America/New_York");
    is(&t, "17 +0530", "Asia/Kolkata");
    let once = saved();
    assert!(once.iter().all(|n| *n > 0), "{once:?}");
    is(&start(2, "America/New_York", ""), "17 +0530", "Asia/Kolkata");
    is(&start(6, "UTC", ""), "17 +0530", "Asia/Kolkata");
    assert_eq!(saved(), once, "a start in which nothing changed was saved");
    // The way of other Linux systems, without the file, and the same with a value that isn't valid.
    let t = start(3, "America/New_York", "rm /etc/axiom/settings\nbusybox ln -sf ../usr/share/zoneinfo/Atlantic/Cape_Verde /etc/localtime\n");
    is(&t, "17 +0530", "Asia/Kolkata");
    let t = start(4, "America/New_York", "echo 'zone Nowhere/Secret' > /etc/axiom/settings\n");
    has(&t, &["now 11 -0100\n../usr/share/zoneinfo/Atlantic/Cape_Verde\nAtlantic/Cape_Verde\n"]);
    let t = start(5, "America/New_York", "");
    has(&t, &["now 11 -0100\n", "[axiom] settings: the zone isn't valid"]);
    assert!(!t.contains("Secret"), "what a person wrote is in the log");
    let _ = fs::remove_file(data);
}
#[test]
fn letters_of_other_alphabets_are_shown() {
    if !ready() || !tools() { return; }
    let data = save_disk("letters", 1024);
    let text = "- Żółć Ελλάδα Привет ┌─┐ 世x \u{e000}é\n";
    let mut d = desk_with("letters", &data, &[("/home/notes.txt", text.as_bytes()), ("/home/Źdźbło Ωμέγα Мир", b"1"), ("/home/d/Письма", b"1"), ("/home/d/Письмо", b"1"), ("/axiom/a", b"cat /home/notes.txt\nbusybox ls /home\n")]);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    let words = ["Żółć", "Ελλάδα", "Привет", "┌─┐", "世x", "\u{e000}é"];
    shows(&mut d, "Terminal", &words, &draw::MONO);
    shows(&mut d, "The list of names", &["Źdźbło"], &draw::MONO); // This BusyBox knows no letter past U+02FF, on Linux either.
    // Tab goes as far as both names agree. Their last letters differ, but begin with the same byte.
    d.keys("e c h o spc slash h o m e slash d slash tab");
    shows(&mut d, "Tab", &["/home/d/Письм"], &draw::MONO);
    d.keys("alt+f4");
    d.menu(NOTES);
    shows(&mut d, "Notes", &words, &draw::MONO);
    d.keys("alt+f4");
    d.menu(FILES);
    shows(&mut d, "Files", &["Źdźbło Ωμέγα Мир"], &draw::UI);
    d.menu(0);
    d.off("turning off");
    let _ = fs::remove_file(data);
}
/// Text in a Windows program: written by itself, in a label, in a field and as its title.
#[test]
fn windows_programs_show_other_alphabets() {
    if !ready() || !tools() { return; }
    let data = save_disk("wletters", 1024);
    let mut d = desk_with("wletters", &data, &[("/axiom/l.exe", &fs::read(axiom_host::LETTERS).unwrap())]);
    d.terminal("slash a x i o m slash l dot e x e");
    // What was written second begins where the first was said to end.
    shows(&mut d, "The window", &["Żółć Ελλάδα Привет ┌─┐ 世é!", "Größe Ωμέγα Мир"], &draw::UI);
    shows(&mut d, "The title", &["Ĝis Αθήνα Львів"], &draw::BOLD);
    d.keys("end");
    shows(&mut d, "The field", &["Dvořák Ήλιος Ёж"], &draw::UI);
    let end = Instant::now() + Duration::from_secs(5);
    // The caret stands right after the last letter.
    loop {
        let p = d.r.picture();
        let (x, y) = shown(&p, "Dvořák Ήλιος Ёж", &draw::UI).unwrap();
        let at = |x: i32| { let i = (((y + 3) * 1280 + x) * 3) as usize; [p[i], p[i + 1], p[i + 2]] };
        if at(x) == [0x2F, 0x6B, 0xFF] && at(x + 1) == [255; 3] { break; }
        assert!(Instant::now() < end, "no caret at {x}, {y}: {:?}", at(x));
        std::thread::sleep(Duration::from_millis(100));
    }
    d.keys("alt+f4");
    d.menu(0);
    d.off("turning off");
    let _ = fs::remove_file(data);
}

fn sizes() -> std::path::PathBuf { Path::new(axiom_host::SOCKETS).with_file_name("sizes.exe") }
static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
/// Where a text drawn at 20, 10 has ink: left, top, right, bottom.
fn ink(text: &str, f: &draw::Face) -> [i32; 4] {
    let (mut x, mut b) = (20, [i32::MAX, i32::MAX, -1, -1]);
    for c in text.chars() {
        let g = draw::paint(STROKES, draw::place(STROKES, c), f);
        for (i, _) in g.dots.iter().enumerate().filter(|d| *d.1 > 0) { let (px, py) = (x - g.left + i as i32 % g.w, 10 + i as i32 / g.w); b = [b[0].min(px), b[1].min(py), b[2].max(px), b[3].max(py)]; }
        x += g.advance;
    }
    b
}
/// What a Windows program is told about a font has to be what is drawn, or its window is laid out by numbers that aren't true.
#[test]
fn windows_programs_get_the_font_they_ask_for() {
    if !ready() { return; }
    let t = inside("sizes", "/t/sizes.exe h\necho code $?\n/t/sizes.exe d\necho code $?\n", &[("/t/sizes.exe", &sizes())]);
    let face = |h, w, bold, fixed| draw::Face::of(h, w, bold, false, fixed);
    for (what, name, f, letters) in [("default", "AXIOM", face(20, 0, false, false), 16), ("stock fixed", "AXIOM Mono", face(18, 0, false, true), 14), ("-11", "AXIOM", face(14, 0, false, false), 11), ("32", "AXIOM", face(32, 0, false, false), 26), ("-48 bold", "AXIOM", face(60, 0, true, false), 48),
        ("slanted", "AXIOM", face(20, 0, false, false), 16), ("fixed", "AXIOM Mono", face(20, 0, false, true), 16), ("by name", "AXIOM Mono", face(20, 0, false, true), 16), ("wide", "AXIOM", face(20, 16, false, false), 16), ("nothing asked", "AXIOM", face(20, 0, false, false), 16),
        ("least", "AXIOM", face(200, 400, false, false), 160), ("most", "AXIOM", face(200, 0, true, false), 160), ("tiny", "AXIOM", face(6, 1, false, false), 5)] {
        let (h, bold) = (f.h, matches!(what, "-48 bold" | "most"));
        let line = [h, f.base(), h - f.base(), h - letters, 0, width("x", &f), draw::widest(STROKES, &f), if bold { 700 } else { 400 }];
        has(&t, &[&format!("{what}: {name} {line:?} pitch {} text {:?} letters {:?}\n", if f.fixed { "32" } else { "23" }, [width("Größe Ж世 W", &f), h], ["A", "B", "C"].map(|c| width(c, &f)))]);
    }
    has(&t, &["at first true\n", "again 92 92 [-13, 0, 450, 0, 700] [1, 1, 0, 1, 2, 3, 4, 34] true\n", "in bytes 60 [243, 255, 255, 255] Größe\n", "a part 4 7\n", "made in bytes -20 Consolas\n", "no name true\n",
        "nothing 0 and 0\n", "deleted 100 0\n", "saved 1 2: 60 [1, 50, 1, 100, 0, 0, 0]\n", "deep 64\n"]);
    let ui = |s: &str| width(s, &draw::UI);
    let at = [ui("a"), ui("ab"), ui("ab\u{1F600}"), ui("ab\u{1F600}"), ui("ab\u{1F600}c"), ui("ab\u{1F600}cd")];
    has(&t, &[&format!("places {at:?}, 4 fit {:?} {:?} 1\n", [at[0], at[1], at[2], at[3], -1, -1], [at[5], 20]), "one dot less 1 2\n", "absurd 0 0 0 0 0 [5, 5]\n", "empty 1 [0, 20], in bytes 1 [0, 20]\n", "single [32, 255, 31, 32] [0, 0, 0, 35, 0]\n"]);
    let one = |name: &str, h: i32, fixed| format!("there is {name} kind 0 high {h} and {h} wide {}\n", width("ii", &face(h, 0, false, fixed)));
    has(&t, &[&format!("{}{}listed 7 2\n{}until told to stop 0 1\nnot there 1 0\n", one("AXIOM", 20, false), one("AXIOM Mono", 18, true), one("AXIOM", 20, false))]);
    // What is drawn is where this computer draws it.
    let plain = face(40, 0, false, false);
    for (what, f) in [("plain", face(40, 0, false, false)), ("bold", face(40, 0, true, false)), ("slanted", draw::Face::of(40, 0, false, true, false)), ("fixed", face(40, 0, false, true)), ("narrow", face(40, 8, false, false))] { has(&t, &[&format!("{what}: {:?}\n", ink("Hgj", &f))]); }
    let i = ink("Hgj", &plain);
    let moved = |x: i32, y: i32| [i[0] + x, i[1] + y, i[2] + x, i[3] + y];
    has(&t, &[&format!("baseline: {:?}\nbottom: {:?}\nright: {:?}\n", moved(0, 0), moved(0, 0), moved(130 - width("Hgj", &plain), 0)), &format!("half outside: {:?}\nfar away: [200, 60, -1, -1]\n", moved(-30, -20).map(|v| v.max(0)))]);
    let w = width("   ", &face(48, 0, false, false));
    has(&t, &[&format!("under: {:?} of {w}\n", [10, 5 + 40, 9 + w, 5 + 42]), &format!("through: {:?} of {w}\n", [10, 5 + 23, 9 + w, 5 + 25])]);
    let (one, two) = (width("one two", &plain), width("three", &plain));
    assert!(one > 100, "the test's text has to need three lines: {one}");
    has(&t, &[&format!("in lines 120 [0, 0, {}, 120]\n", two.max(width("one", &plain)).max(width("two", &plain)))]);
    assert_eq!(t.matches("code 0\n").count(), 2, "{t}");
}
/// All sizes that a program can ask for would take more than a gigabyte.
#[test]
fn many_sizes_take_little_memory() {
    if !ready() { return; }
    let t = inside("many-sizes", "/programs/facts with 2 67108864 /axiom/winrun /programs/sizes.exe m\necho code $?\n", &[("/programs/sizes.exe", &sizes()), ("/programs/facts", Path::new(axiom_host::LIMITS))]);
    has(&t, &["many: done\ncode 0\n"]);
}
#[test]
fn windows_programs_show_text_in_the_size_they_ask_for() {
    if !ready() || !tools() { return; }
    let data = save_disk("wsizes", 1024);
    let mut d = desk_with("wsizes", &data, &[("/t/sizes.exe", &fs::read(sizes()).unwrap())]);
    d.terminal("slash t slash s i z e s dot e x e spc w shift+dot slash h o m e slash w");
    let of = |h, bold, slanted, fixed| draw::Face::of(h, 0, bold, slanted, fixed);
    let large = of(60, false, false, false);
    d.keys("end");
    for (t, f) in [("Kleine Größe 8é!", of(14, false, false, false)), ("Bold Жукé!", of(30, true, false, false)), ("Slanted Ñandúé!", of(30, false, true, false)), ("Equal ┌─┐ ilé!", of(25, false, false, true)), ("Large äßé!", of(60, false, false, false)), ("Ägypt 1", of(60, false, false, false)), ("Milli", of(60, false, false, false))] {
        shows(&mut d, "The window", &[t], &f);
    }
    keep_picture(&mut d, "sizes");
    // The caret stands right after the last letter, as high as the line. A click finds the letter under it.
    let caret = |d: &mut Desk, t: &str| {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let p = d.r.picture();
            let place = shown(&p, t, &large);
            let blue = |x: i32, y: i32| { let i = ((y * 1280 + x) * 3) as usize; p[i..i + 3] == [0x2F, 0x6B, 0xFF] };
            if let Some((x, y)) = place && (3..55).all(|k| blue(x, y + k)) && !blue(x + 1, y + 30) { return (x, y); }
            assert!(Instant::now() < end, "no caret after {t}, {place:?}\n{}", d.log());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let (x, y) = caret(&mut d, "Ägypt 1");
    // Into the middle of the third line. Three lines fit into the box, so Page Up goes to the first and Page Down from there to the fourth.
    let milli = x - width("Ägypt 1", &large) + width("Mil", &large);
    d.r.click(milli as u32, y as u32 + 120 + 30, 1);
    d.r.point(900, 700);
    d.keys("x pgup y pgdn z end");
    caret(&mut d, "vierz");
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_millis(500));
    d.menu(0);
    d.off("turning off after sizes");
    let t = inside_with("wsizes2", "cat /home/w\n", &[], Some(&data));
    has(&t, &["kept true\n", "the box: Ägypyt 1<n>fjord<n>Milxli<n>vierz<n>five ["]);
    let _ = fs::remove_file(data);
}

/// Everything a Windows program hears about a font file is worked out by hand here: 1,000 units are 100 dots.
#[test]
fn windows_programs_use_font_files() {
    if !ready() { return; }
    let made = |m: made_font::Made| m.file();
    let (one, bold, other, bad) = (temp("made.ttf"), temp("bold.ttf"), temp("other.ttf"), temp("bad.ttf"));
    let file = made(Default::default());
    fs::write(&one, &file).unwrap();
    fs::write(&bold, made(made_font::Made { style: "Bold", weight: 700, ..Default::default() })).unwrap();
    fs::write(&other, made(made_font::Made { family: "Other Größe", style: "Italic", slanted: true, high: [905, 212], ..Default::default() })).unwrap();
    let two = temp("two.ttc");
    fs::write(&two, made_font::together(&[made_font::Made { family: "Erste", ..Default::default() }, made_font::Made { family: "Zweite", ..Default::default() }])).unwrap();
    fs::write(&bad, &file[..file.len() / 2]).unwrap();
    let t = inside("fonts", "/t/sizes.exe a\necho code $?\nbusybox mkfifo /t/pipe\nbusybox mkdir -p /home/fonts/deeper\ncp /t/made.ttf /t/bad.ttf /home/fonts\ncp /t/bold.ttf /home/fonts/deeper/BOLD.TTF\ncp /t/other.ttf /home/fonts/other.ttf\ncp /t/other.ttf /home/fonts/.hidden.ttf\n\
        export AXIOM_TRACE=1\n/t/sizes.exe o\necho code $?\n", &[("/t/sizes.exe", &sizes()), ("/t/made.ttf", &one), ("/t/bold.ttf", &bold), ("/t/other.ttf", &other), ("/t/bad.ttf", &bad), ("/t/two.ttc", &two)]);
    for p in [one, bold, other, bad, two] { let _ = fs::remove_file(p); }
    has(&t, &["added 1 1\n", "face 8 Made Up metrics [100, 80, 20, 0, 10, 50, 100, 400, 0, 96, 96] [ffff0020, 200000, 27000000, 0] long [196, 100]\n",
        "abc 1 [[5, 50, 5], [14, 48, 8], [5, 55, 6], [2, 68, 20], [10, 30, 10]]\n", "numbers 5 [1, 0, 2, 0, 0, 7]\n", "marked 5 [1, ffff, 2, ffff, ffff, 7]\n",
        "drawn A [25, 20, 74, 89] hole true\n", "drawn face [30, 10, 109, 89] hole false\n", "by number 1 [25, 20, 74, 89]\n", "apart 1 [25, 20, 174, 89]\n", "to the right 1 [55, 20, 204, 89]\n",
        "bold [25, 20, 78, 89] weight 700 slant 0 high 100 long 60\n", "slanted [25, 20, 88, 89] weight 400 slant 255 high 100 long 60\n", "wide [30, 20, 129, 89] weight 400 slant 0 high 100 long 120\n", "line [22, 15, 47, 49] weight 400 slant 0 high 50 long 30\n",
        "measures 0 [50, 70, 5, 70, 60]\n", "bits 560 560 2000\n", "greys 3640 3640 128000\n", "outline -1 -1 0\n",
        "outline wide 312 100 312 unit 1000 up 80 down -20 box [-180, 80, 100, -20]\n name Made Up\n name Made Up\n name Regular\n name Made Up Regular\n",
        "outline single 272 100 272 unit 1000 up 80 down -20 box [-180, 80, 100, -20]\n name Made Up\n name Made Up\n name Regular\n name Made Up Regular\n",
        &format!("data {} 4 -1 -1\n", file.len()), "ranges 28 28 [1c, 0, 8, 3, 10020, 60041, 10078, 0]\n",
        "lent true true true\n", "cut off [30, 25, 59, 69]\n", "no matrix -1\n", "only the numbers 232 232 true 170\n", "ends 54 -1\n", "folders 1 0 1 false\n",
        "letters 0: 4\n", "letters 204: 4\n", "letters 161: 2\n", "letters 2: 0\n", "letters 128: 0\n", "fits 20: 20 letters 18 charset 0\n", "fits 10: 10 letters 9 charset 0\n", "fits 16: 16 letters 14 charset 0\n", "two in one 2 2\n",
        "first row [ff, ff, ff, ff, ff, ff, c0, 0], turned -1, a blank 0 [1, 1, 0, 0, 30]\n", "with 10 found true listed 1 removed 1\n", "with 30 found true listed 0 removed 1\n",
        "other flags 0 removed 1 true 1 false 0 Made Up\n", "still [25, 20, 74, 89]\n", "memory true 1 [25, 20, 74, 89] true\n", "listed 2 removed 1 false 0\n", "nonsense 0 0\n", "own 0 0 -1 -1 2 65\n", "own numbers [41, ffff]\n", "own by number true\n"]);
    // A letter the file lacks is AXIOM's, as high and on the same line: 125 for the line has letters of 100.
    let own = draw::Face::of(125, 0, false, false, false);
    // Wider letters are lent wider too: twice as wide as they are high, so twice AXIOM's own.
    let x = width("x", &own);
    has(&t, &[&format!("bold lent {}\n", width("Q", &draw::Face::of(125, 0, true, false, false))), &format!("wide lent {}\n", width("Q", &draw::Face::of(125, 2 * x, false, false, false)))]);
    let [l, u, r, b] = ink("Q", &own);
    let lower = 80 - own.base();
    has(&t, &[&format!("drawn missing [{l}, {}, {r}, {}]", u + lower, b + lower)]);
    for p in ["\\dev\\zero", "\\t\\pipe", "\\t", "\\t\\bad.ttf", "\\t\\sizes.exe", "\\t\\none.ttf", "", "\\t\\made.ttf|\\t\\made.ttf", "null"] { has(&t, &[&if p == "null" { "odd null: 0\n".to_string() } else { format!("odd {p}: 0\n") }]); }
    // The files have no `i`: it is AXIOM's, as high as theirs.
    let i = width("ii", &draw::Face::of(25, 0, false, false, false));
    has(&t, &[&format!("there is Made Up kind 4 high 20 and 20 wide {i}\nthere is Other Größe kind 4 high 20 and 20 wide {}\nso many 4\n", width("ii", &draw::Face::of(25, 0, false, true, false)))]);
    has(&t, &["list Made Up\nthere is Made Up kind 4", "so many 2\nlist Other", "so many 1\n",
        "which regular: Made Up weight 400 slant 0 A 60\n", "which bold: Made Up weight 700 slant 0 A 60\n", "which nearly: Made Up weight 400 slant 0 A 60\n", "which full: Made Up weight 700 slant 0 A 60\n", "which slanted: Other Größe weight 400 slant 255 A 60\n", "which none: AXIOM weight 400", "which mono: AXIOM Mono weight 400",
        // Those that are bold and slanted already aren't made so again.
        "drawn bold [25, 20, 74, 89]\n", "drawn slanted [25, 31, 74, 100]\n",
        "[axiom] the font /home/fonts/bad.ttf isn't used: ", "[axiom] the font /dev/zero isn't used: it isn't an ordinary file\n", "[axiom] the font /t/pipe isn't used: it isn't an ordinary file\n"]);
    assert_eq!(t.matches("code 0\n").count(), 2, "{t}");
}
#[test]
fn a_font_added_again_and_again_takes_little_memory() {
    if !ready() { return; }
    let one = temp("again.ttf");
    // 50 KB each, so that 2,000 are more than the 64 MB a program may keep.
    let mut file = made_font::Made::default().file();
    file.resize(50_000, 0);
    fs::write(&one, file).unwrap();
    let t = inside("fonts-often", "/programs/facts with 2 67108864 /axiom/winrun /programs/sizes.exe t\necho code $?\n", &[("/programs/sizes.exe", &sizes()), ("/programs/facts", Path::new(axiom_host::LIMITS)), ("/t/made.ttf", &one)]);
    let _ = fs::remove_file(one);
    has(&t, &["often 2000, at most 256, then 0\ncode 0\n"]);
}
/// Files with fonts give the box a third choice: a family, and buttons for the one before and the one after.
#[test]
fn a_windows_program_asks_for_a_font_from_a_file() {
    if !ready() || !tools() { return; }
    let data = save_disk("wpick", 1024);
    let made = |family, slanted, fixed| made_font::Made { family, slanted, fixed, letters: made_font::letters().into_iter().filter(|l| !slanted || l.code != 'E' as u32).collect(), ..Default::default() }.file();
    let mut d = desk_with("wpick", &data, &[("/t/sizes.exe", &fs::read(sizes()).unwrap()), ("/home/fonts/a.ttf", &made("Made Up", false, false)), ("/home/fonts/b.ttf", &made("Other Größe", true, false)), ("/home/fonts/c.ttf", &made("Zebra", false, true))]);
    d.terminal("slash t slash s i z e s dot e x e spc p shift+dot slash h o m e slash w");
    // The sample begins with an E, which these files draw as a black block: 30 dots wide and 50 high in letters of 100. The slanted one has no E, so there it is AXIOM's.
    let block = |d: &mut Desk, what: &str, there: bool| {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let p = d.r.picture();
            let (black, light) = (|x: usize, y: usize| p[(y * 1280 + x) * 3..][..3].iter().all(|c| *c < 0x40), |x: usize, y: usize| p[(y * 1280 + x) * 3..][..3].iter().all(|c| *c > 0xE0));
            if (100..600).any(|y| (100..1100).any(|x| black(x, y) && light(x - 1, y) && light(x, y - 1) && light(x + 30, y + 10) && light(x + 10, y + 50) && (0..50).all(|j| (0..30).all(|i| black(x + i, y + j))))) == there { return; }
            assert!(Instant::now() < end, "{what}: the block isn't {there}\n{}", d.log());
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let click = |d: &mut Desk, t: &str| { let (x, y) = shown(&d.r.picture(), t, &draw::UI).unwrap_or_else(|| panic!("no {t}\n{}", d.log())); d.r.click(x as u32 - 5, y as u32 + 10, 1); d.r.point(1100, 700); };
    shows(&mut d, "The first box", &["Made Up", "Previous", "Next"], &draw::UI);
    std::thread::sleep(Duration::from_millis(300));
    keep_picture(&mut d, "font-file");
    block(&mut d, "The first box", true);
    d.keys("ret");
    shows(&mut d, "The second box", &["Made Up"], &draw::UI);
    std::thread::sleep(Duration::from_millis(300));
    click(&mut d, "Next");
    shows(&mut d, "The second box", &["Other Größe"], &draw::UI);
    block(&mut d, "The second box", false);
    keep_picture(&mut d, "font-file-next");
    click(&mut d, "OK");
    // Only those whose letters are all equally wide. What came in isn't, so AXIOM's own are chosen.
    shows(&mut d, "The third box", &["Zebra"], &draw::UI);
    // What came in is slanted, so that is ticked, and a family that isn't is leaned.
    click(&mut d, "Zebra");
    block(&mut d, "The third box", false);
    click(&mut d, "Slanted");
    block(&mut d, "The third box", true);
    click(&mut d, "OK");
    shows(&mut d, "The fourth box", &["Zebra"], &draw::UI);
    std::thread::sleep(Duration::from_millis(300));
    // Round: after the last comes the first, and before the first the last.
    click(&mut d, "Next");
    shows(&mut d, "The fourth box", &["Made Up"], &draw::UI);
    click(&mut d, "Previous");
    shows(&mut d, "The fourth box", &["Zebra"], &draw::UI);
    click(&mut d, "Ordinary letters");
    block(&mut d, "The fourth box", false);
    click(&mut d, "OK");
    shows(&mut d, "The fifth box", &["Made Up"], &draw::UI);
    d.keys("esc");
    std::thread::sleep(Duration::from_millis(500));
    d.menu(0);
    d.off("turning off after a font from a file");
    let t = inside_with("wpick2", "cat /home/w\n", &[], Some(&data));
    has(&t, &["first: 1 points 750 kind 2400 [-100, 0, 0, 0, 400] [0, 0, 0, 1, 0, 0, 0, 0] Made Up\n", "second: 1 points 750 kind 2400 [-100, 0, 0, 0, 400] [0, 0, 0, 1, 0, 0, 0, 0] Other Größe\n",
        "third: 1 points 750 kind 2400 [-100, 0, 0, 0, 400] [0, 0, 0, 1, 0, 0, 0, 0] Zebra\n", "fourth: 1 points 750 kind 2", "] AXIOM\nfifth: 0 "]);
    let _ = fs::remove_file(data);
}
/// Whoever opens a font hears what it is and where it belongs.
#[test]
fn a_font_that_is_opened_says_where_it_belongs() {
    if !ready() { return; }
    let (one, two, three) = (temp("open.ttf"), temp("open.otf"), temp("open.bin"));
    let file = made_font::Made::default().file();
    fs::write(&one, &file).unwrap();
    fs::write(&two, [b"OTTO", &file[4..]].concat()).unwrap();
    fs::write(&three, [0, 1, 0, 0, 0xFF, 0xFF, 0, 0]).unwrap();
    let t = inside("open-font", "/t/a.ttf\n/t/b.otf\n/t/c.bin\n", &[("/t/a.ttf", &one), ("/t/b.otf", &two), ("/t/c.bin", &three)]);
    for p in [one, two, three] { let _ = fs::remove_file(p); }
    has(&t, &["Windows programs find it once it is in the folder /home/fonts.", "Its letters are stored in a way (PostScript) that AXIOM can't show yet.", "This file isn't a program."]);
}

/// It used to wait for itself for ever, and the program with it.
#[test]
fn a_windows_dialog_closes_when_its_program_says_so() {
    if !ready() || !tools() { return; }
    let data = save_disk("wdialog", 1024);
    let mut d = desk_with("wdialog", &data, &[("/t/sizes.exe", &fs::read(sizes()).unwrap())]);
    d.terminal("slash t slash s i z e s dot e x e spc e shift+dot slash h o m e slash w");
    // Its second dialog has to be there before it gets a key.
    shows(&mut d, "The dialog", &["Wait"], &draw::UI);
    std::thread::sleep(Duration::from_millis(300));
    d.keys("ret");
    goes(&mut d, "Behind");
    d.menu(0);
    d.off("turning off after a dialog");
    has(&inside_with("wdialog2", "cat /home/w\n", &[], Some(&data)), &["dialogs: 7 41 and back true\nbeside: true true true\nchoices: [0, 1, 1, 0]\nfonts: true 0\n"]);
    let _ = fs::remove_file(data);
}
/// Wine's Notepad showed boxes for every text without a mark: what it asked for came back as if all of it were so.
#[test]
fn windows_programs_can_tell_which_text_is_utf_16() {
    if !ready() { return; }
    let t = inside("guesses", "/t/sizes.exe g\n", &[("/t/sizes.exe", &sizes())]);
    has(&t, &["plain: 0 0 and 0\nmark: 1 8 and 1\nturned: 0 80 and 0\nodd: 0 200 and 0\nutf-8: 0 0 and 0\ntwo bytes: 1 2 and 1\nnothing: 0 0 and 0\nabsurd: 0 0 0\n"]);
}
/// Who types faster than a program works has the letter where Tab went, not where it came from.
#[test]
fn keys_wait_for_a_slow_windows_program() {
    if !ready() || !tools() { return; }
    let data = save_disk("wslow", 1024);
    let mut d = desk_with("wslow", &data, &[("/t/sizes.exe", &fs::read(sizes()).unwrap())]);
    d.terminal("slash t slash s i z e s dot e x e spc k shift+dot slash h o m e slash w");
    shows(&mut d, "The program", &["Behind"], &draw::UI);
    d.keys("q tab x y esc");
    goes(&mut d, "Behind");
    d.menu(0);
    d.off("turning off after a slow program");
    has(&inside_with("wslow2", "cat /home/w\n", &[], Some(&data)), &["typed [q]\ntyped [xy]\n"]);
    let _ = fs::remove_file(data);
}
/// The box to choose a font: Enter at once changes nothing, a size that isn't allowed is told, and what is chosen can be seen and arrives.
#[test]
fn a_windows_program_asks_for_a_font() {
    if !ready() || !tools() { return; }
    let data = save_disk("wfont", 1024);
    let mut d = desk_with("wfont", &data, &[("/t/sizes.exe", &fs::read(sizes()).unwrap())]);
    let sample = "Example Äö 123";
    let of = |h, bold, slanted, fixed| draw::Face::of(h, 0, bold, slanted, fixed);
    d.terminal("slash t slash s i z e s dot e x e spc c shift+dot slash h o m e slash w");
    shows(&mut d, "The first box", &["Smaller", "Ordinary letters"], &draw::UI);
    shows(&mut d, "The first box", &[sample], &of(19, true, false, false));
    assert!(shown(&d.r.picture(), "Underlined", &draw::UI).is_none(), "effects that nobody asked for");
    keep_picture(&mut d, "font-first");
    d.keys("ret");
    // From 10 to 20 only. All of the size is selected, so typing replaces it.
    shows(&mut d, "The second box", &["Crossed out"], &draw::UI);
    d.keys("2 5 ret");
    shows(&mut d, "The message", &["The size has to be a number from 10 to 20."], &draw::UI);
    keep_picture(&mut d, "font-wrong");
    d.keys("ret");
    let click = |d: &mut Desk, t: &str| { let (x, y) = shown(&d.r.picture(), t, &draw::UI).unwrap_or_else(|| panic!("no {t}\n{}", d.log())); d.r.click(x as u32 - 5, y as u32 + 10, 1); d.r.point(1100, 700); };
    std::thread::sleep(Duration::from_millis(300));
    click(&mut d, "Larger");
    click(&mut d, "Smaller");
    click(&mut d, "Bold");
    click(&mut d, "Slanted");
    click(&mut d, "Underlined");
    // 20 is the most, 18 the next below: 24 dots, a line of 30.
    shows(&mut d, "The second box", &["18"], &draw::UI);
    let p = d.r.picture();
    keep_picture(&mut d, "font-second");
    assert!(shown(&p, sample, &of(30, false, false, false)).is_none(), "the sample has no line under it");
    d.keys("ret");
    // Only fonts whose letters are all equally wide.
    shows(&mut d, "The third box", &["Equally wide letters"], &draw::UI);
    shows(&mut d, "The third box", &[sample], &of(30, false, true, true));
    keep_picture(&mut d, "font-third");
    click(&mut d, "Ordinary letters");
    click(&mut d, "Larger");
    shows(&mut d, "The third box", &[sample], &of(34, false, true, true));
    // Enter would press the button again.
    click(&mut d, "OK");
    shows(&mut d, "The fourth box", &["20"], &draw::UI);
    d.keys("9 esc");
    // With keys alone: Bold, Slanted and Underlined on, an arrow from one kind of letters to the other, then back to take the line away.
    shows(&mut d, "The fifth box", &["Crossed out"], &draw::UI);
    shows(&mut d, "The fifth box", &[sample], &of(34, false, false, false));
    d.keys("tab tab tab spc tab spc tab spc tab tab right");
    let all = draw::Face::of(34, 0, true, true, true);
    std::thread::sleep(Duration::from_millis(400));
    keep_picture(&mut d, "font-keys");
    d.keys("shift+tab shift+tab shift+tab spc");
    shows(&mut d, "The fifth box", &[sample], &all);
    keep_picture(&mut d, "font-keys2");
    // Of two choices only one holds.
    d.keys("tab tab spc");
    shows(&mut d, "The fifth box", &[sample], &of(34, true, true, false));
    d.keys("right");
    shows(&mut d, "The fifth box", &[sample], &all);
    d.keys("ret");
    // Larger than 120 only where a program says so.
    shows(&mut d, "The sixth box", &["130"], &draw::UI);
    d.keys("ret");
    std::thread::sleep(Duration::from_millis(500));
    d.menu(0);
    d.off("turning off after a font");
    let t = inside_with("wfont2", "cat /home/w\n", &[], Some(&data));
    has(&t, &["first: 1 error 0 points 110 kind 2100 [-14, 0, 0, 0, 700] [0, 0, 0, 1, 0, 0, 0, 34] AXIOM\n",
        "second: 1 error 0 points 180 kind 2200 [-24, 0, 0, 0, 400] [1, 1, 0, 1, 0, 0, 0, 34] AXIOM\n",
        "third: 1 error 0 points 200 kind 2200 [-27, 0, 0, 0, 400] [1, 0, 0, 1, 0, 0, 0, 49] AXIOM Mono\n",
        "fourth: 0 error 0 points -1 kind 0 [-27, 0, 0, 0, 400] [1, 0, 0, 1, 0, 0, 0, 49] AXIOM Mono\n",
        "fifth: 1 error 0 points 200 kind 2300 [32, 0, 0, 0, 700] [1, 0, 0, 1, 0, 0, 0, 49] AXIOM Mono\n",
        "sixth: 1 error 0 points 1300 kind 2300 [-173, 0, 0, 0, 700] [1, 0, 0, 1, 0, 0, 0, 49] AXIOM Mono\n",
        "wrong: 0 1 0 2002\nback true\n"]);
    let _ = fs::remove_file(data);
}

/// The libraries for cryptography choose how to work by the processor. `tests/crypto.rs` checks one way; a program in AXIOM, where not all
/// of the processor is on, may use another, and the kernel, which leaves the programs' registers alone, uses a third.
#[test]
fn known_answers_inside() {
    if !ready() { return; }
    let t = inside("knows", "/programs/knows\necho all $?\n", &[("/programs/knows", Path::new(axiom_host::KNOWS))]);
    has(&t, &["sums: right\n", "chacha20: right\n", "seals_as_others_do: right\n", "signs_as_others_do: right\n", "passwords_as_others_do: right\n", "damaged_never_opens: right\n", "all 0\n"]);
    // More memory than there is: the program hears so and goes on.
    has(&inside("knows-memory", "/programs/knows memory\necho and $?\n/programs/knows passwords_as_others_do\n", &[("/programs/knows", Path::new(axiom_host::KNOWS))]), &["4 GB for a password: refused\nand 0\npasswords_as_others_do: right\n"]);
    let (disk, on, out) = (temp("known.img"), temp("known.on"), temp("known.txt"));
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&on, "1").unwrap();
    let c = axiom_host::computer(&disk).unwrap().args(["-display", "none", "-monitor", "none", "-no-reboot", "-fw_cfg"]).arg(format!("name=opt/axiom/knowntest,file={}", axiom_host::plain(&on)))
        .arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "known answers in the kernel", limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, on, out] { let _ = fs::remove_file(f); }
    has(&t, &["[axiom] known sums: right\n", "[axiom] known chacha20: right\n"]);
}

/// Runs a script on a computer that has less to make random numbers from. `more` is for the virtual computer.
fn with_less(name: &str, less: axiom_host::Less, script: &str, extra: &[(&str, &Path)], data: Option<&Path>, more: &[&str]) -> String {
    let (disk, sc, out) = (temp(&format!("{name}.img")), temp(&format!("{name}.sh")), temp(&format!("{name}.txt")));
    axiom_host::make_disk(&disk, extra).unwrap();
    fs::write(&sc, script).unwrap();
    let c = axiom_host::with_less(&axiom_host::scripted(&disk, &sc, data).unwrap(), less).args(more).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, name, limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    t
}
#[test]
fn random_numbers_have_sources() {
    if !ready() || !tools() { return; }
    let t = inside("sources", "echo on\n", &[]);
    has(&t, &["[axiom] random numbers: device 512, processor "]);
    assert!(t.split("[axiom] kernel ready").next().unwrap().contains(", ready at once\n"), "{t}");
    // Without the device it takes the ticks of some seconds, and the processor's own numbers never suffice.
    let start = |name, less| with_less(name, less, "busybox sleep 8\necho slept\n", &[], None, &[]);
    let (t, with) = std::thread::scope(|s| { let other = s.spawn(|| start("sources-processor", axiom_host::Less::Device)); (start("sources-none", axiom_host::Less::Both), other.join().unwrap()) });
    has(&t, &["[axiom] random numbers: device 0, processor 0, not ready yet\n"]);
    let ms = |t: &str| t.split_once("[axiom] random numbers: ready after ").unwrap_or_else(|| panic!("{t}")).1.split(' ').next().unwrap().parse::<u64>().unwrap();
    let alone = ms(&t);
    let t = with;
    if t.contains("processor 128, not ready yet\n") { assert!(ms(&t) < alone, "{t}"); } else { has(&t, &["processor 0, not ready yet\n"]); }
}
#[test]
fn a_silent_random_device_does_not_stop_the_start() {
    if !ready() { return; }
    has(&with_less("silent", axiom_host::Less::Silent, "echo on\n", &[], None, &[]), &["[axiom] the device for random numbers doesn't answer\n", "[axiom] random numbers: device 0, processor 0, not ready yet\n", "\non\n"]);
}
/// A secret from the last start is mixed in, and another takes its place. It never takes the last room.
#[test]
fn the_kept_secret_is_replaced() {
    if !ready() || !tools() { return; }
    let look = "busybox stat -c 'mode %a, %s bytes' /var/lib/axiom/random\nbusybox md5sum /var/lib/axiom/random\n";
    let sum = |t: &str| t.lines().find(|l| l.ends_with("  /var/lib/axiom/random")).unwrap_or_else(|| panic!("{t}")).to_string();
    let data = save_disk("secret", 1024);
    let first = inside_with("secret-1", look, &[], Some(&data));
    has(&first, &["mode 600, 32 bytes\n", "[axiom] random numbers: the last start left no secret\n"]);
    let second = inside_with("secret-2", look, &[], Some(&data));
    has(&second, &["mode 600, 32 bytes\n", "[axiom] random numbers: the last start left a secret\n"]);
    assert_ne!(sum(&first), sum(&second));
    // Someone put something else there.
    has(&inside_with("secret-odd", "busybox rm /var/lib/axiom/random\nbusybox mkdir /var/lib/axiom/random\necho made $?\n", &[], Some(&data)), &["made 0\n"]);
    has(&inside_with("secret-odd-after", "echo on\n", &[], Some(&data)), &["\non\n", "the last start left no secret\n"]);
    let _ = fs::remove_file(&data);
    let data = save_disk("secret-full", 1024);
    let fill = "busybox sh -c 'n=$(busybox df -k /home | busybox tail -1 | busybox awk \"{print \\$4}\"); busybox dd if=/dev/zero of=/home/big bs=1024 count=$((n-2))'\n";
    let before = inside_with("secret-full-1", &format!("{look}{fill}"), &[], Some(&data));
    let after = inside_with("secret-full-2", &format!("{look}echo mine > /home/small\nbusybox sync\necho gave $?\n"), &[], Some(&data));
    has(&after, &["gave 0\n"]);
    assert!(sum(&before) == sum(&after) && !after.contains("the save disk is full"), "{after}");
    let _ = fs::remove_file(&data);
    has(&inside("secret-none", "busybox test -e /var/lib/axiom/random\necho there $?\n", &[]), &["there 1\n"]);
}
/// The same picture and the same clock, and nothing made for the purpose. What shows that the kernel really uses what differs
/// is `the_same_gives_the_same` in `tests/crypto.rs`.
#[test]
fn two_starts_differ() {
    if !ready() || !tools() { return; }
    let start = |n: u32| {
        let t = with_less(&format!("start-{n}"), axiom_host::Less::Both, "busybox sh -c 'echo numbers $(busybox head -c 32 /dev/urandom | busybox od -An -v -tx1)'\ncat /etc/machine-id\n", &[], None, &["-rtc", "base=2026-12-28T12:00:00"]);
        let said = t.split_once("numbers ").unwrap_or_else(|| panic!("{t}")).1.to_string();
        assert!(said.lines().next().unwrap().split_whitespace().count() == 32 && said.lines().nth(1).unwrap().len() == 32, "{t}");
        [said.lines().next().unwrap().to_string(), said.lines().nth(1).unwrap().to_string()]
    };
    let [a, b] = std::thread::scope(|s| [1, 2].map(|n| s.spawn(move || start(n))).map(|h| h.join().unwrap()));
    assert!(a[0] != b[0] && a[1] != b[1], "{a:?} {b:?}");
}

/// Not tests of their own: `waits_for_numbers` and the two after it run these inside AXIOM.
mod numbers {
    use std::{io::Error, sync::atomic::{AtomicU32, Ordering::SeqCst}, thread::{sleep, spawn}, time::Duration};
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn signal(n: i32, f: usize) -> usize; fn siginterrupt(n: i32, on: i32) -> i32; }
    macro_rules! call { ($n:expr $(, $a:expr)*) => { unsafe { let r = syscall($n $(, $a as u64)*); if r < 0 { -(Error::last_os_error().raw_os_error().unwrap() as i64) } else { r } } } }
    fn memory(len: u64) -> i64 { let m = call!(9, 0, len, 3, 0x4022, -1i64, 0); assert!(m > 0, "{m}"); m }
    fn inside() -> bool { std::path::Path::new("/axiom/winrun").exists() }
    static CAME: AtomicU32 = AtomicU32::new(0);
    extern "C" fn came(_: i32) { CAME.fetch_add(1, SeqCst); }

    #[test]
    #[ignore = "runs inside AXIOM, started by waits_for_numbers"]
    fn waiting() {
        if !inside() { return; }
        let m = memory(4096);
        let open = |name: &std::ffi::CStr, how: u64| { let f = call!(2, name.as_ptr(), how); assert!(f >= 0); f };
        let there = || call!(318, m, 32, 1) == 32;
        assert_eq!(call!(318, m, 32, 1), -11, "there were enough numbers before this could look");
        let (random, urandom) = (c"/dev/random", c"/dev/urandom");
        for name in [random, urandom] { assert_eq!((call!(0, open(name, 0x800), m, 32), call!(0, open(name, 0x800), m, 0)), (-11, 0)); }
        // Flag 4 takes what there is, and gets something else each time.
        let mut early = [[0u8; 32]; 2];
        for b in &mut early { assert_eq!(call!(318, b.as_mut_ptr(), 32, 4), 32); }
        assert!(early[0] != early[1] && early[0] != [0; 32]);
        for wrong in [6, 8, 7, u32::MAX, 1 << 31] { assert_eq!(call!(318, m, 32, wrong), -22, "{wrong:#x}"); }
        // Nothing to read yet, for poll and for edges.
        for name in [random, urandom] { let p = [open(name, 0) as u64 | 1 << 32]; assert_eq!(call!(7, p.as_ptr(), 1, 0), 0); }
        let (ep, f, on, mut told) = (call!(291, 0), open(random, 2), [0x8000_0005u32, 0, 0], [0u32; 3]);
        assert_eq!((call!(233, ep, 1, f, on.as_ptr()), call!(232, ep, told.as_mut_ptr(), 1, 0), told[0], call!(232, ep, told.as_mut_ptr(), 1, 0)), (0, 1, 4, 0));
        // Four who wait: for the edge, for no numbers at all, and with memory that is given back meanwhile.
        let edge = spawn(move || { let mut told = [0u32; 3]; (call!(232, ep, told.as_mut_ptr(), 1, 60_000), told[0] & 1) });
        let none = spawn(move || (call!(318, m, 0, 0), call!(318, m, 1, 1)));
        let (a, b, from) = (memory(8192), memory(8192), open(urandom, 0));
        let lost = [spawn(move || call!(318, a, 4096, 0)), spawn(move || call!(0, from, b, 4096))];
        sleep(Duration::from_millis(100));
        assert_eq!((call!(11, a, 8192), call!(11, b, 8192)), (0, 0));
        // A signal ends the waiting, unless its program asked for calls to go on.
        unsafe { signal(10, came as *const () as usize) };
        let (pid, me) = (call!(39), call!(186));
        let nudge = move || spawn(move || { sleep(Duration::from_millis(100)); call!(234, pid, me, 10) });
        for file in [false, true] {
            unsafe { siginterrupt(10, 1) };
            let n = nudge();
            assert_eq!(if file { call!(0, from, m, 32) } else { call!(318, m, 32, 0) }, -4);
            assert_eq!(n.join().unwrap(), 0);
        }
        unsafe { siginterrupt(10, 0) };
        let n = nudge();
        assert!(!there(), "there were enough numbers before the last step");
        assert_eq!((call!(318, m, 32, 0), CAME.load(SeqCst), n.join().unwrap()), (32, 3, 0));
        assert!(there());
        assert_eq!((edge.join().unwrap(), none.join().unwrap()), ((1, 1), (0, 1)));
        assert_eq!(lost.map(|l| l.join().unwrap()), [-14, -14]);
        println!("every wait ended as it should");
    }

    #[test]
    #[ignore = "runs inside AXIOM, started by large_reads"]
    fn large() {
        if !inside() { return; }
        const MOST: usize = 32 << 20;
        let f = call!(2, c"/dev/urandom".as_ptr(), 0);
        let m = memory(1 << 30);
        assert_eq!(call!(0, f, m, 4 << 20), 4 << 20);
        // While one thread reads, others have their turns.
        let turns = std::sync::Arc::new(AtomicU32::new(0));
        let t = turns.clone();
        spawn(move || loop { t.fetch_add(1, SeqCst); call!(24); });
        while turns.load(SeqCst) == 0 { call!(24); }
        let before = turns.load(SeqCst);
        assert_eq!(call!(0, f, m, 1 << 30), MOST as i64);
        let during = turns.load(SeqCst) - before;
        assert!(during >= 16, "{during} turns");
        let b = unsafe { std::slice::from_raw_parts(m as *const u8, MOST + 4096) };
        assert!(b[..MOST].chunks(4096).all(|p| p.iter().any(|b| *b != 0)) && b[MOST..].iter().all(|b| *b == 0));
        assert_eq!(call!(318, m, 4 << 20, 0), 1 << 20);
        // Many parts are one read: no more than one, and with as many turns.
        for (parts, len) in [(1024u64, 1u64 << 20), (4, MOST as u64)] {
            let v: Vec<[u64; 2]> = (0..parts).map(|_| [m as u64, len]).collect();
            let before = turns.load(SeqCst);
            assert_eq!(call!(19, f, v.as_ptr(), parts), MOST as i64, "{parts} parts");
            let during = turns.load(SeqCst) - before;
            assert!(during >= 16, "{during} turns with {parts} parts");
        }
        let small: Vec<[u64; 2]> = (0..3u64).map(|i| [m as u64 + i * 100, 10]).collect();
        assert_eq!(call!(19, f, small.as_ptr(), 3), 30);
        // Into memory that another thread takes away between two pieces.
        let gone = memory(MOST as u64);
        let reader = spawn(move || call!(0, f, gone, MOST));
        sleep(Duration::from_millis(5));
        call!(11, gone, MOST);
        let r = reader.join().unwrap();
        assert!(r == -14 || r > 0 && r % (1 << 20) == 0, "{r}");
        // The kernel's own memory in between.
        let to = call!(2, c"/tmp/random".as_ptr(), 0o1102, 0o600);
        assert_eq!((call!(40, to, f, 0, 100_000), std::fs::read("/tmp/random").unwrap().iter().filter(|b| **b != 0).count() > 99_000), (100_000, true));
        println!("large reads went well");
    }

    /// The kernel doesn't save these registers when a program calls it, so nothing in it may use them.
    #[test]
    #[ignore = "runs inside AXIOM, started by registers_survive"]
    fn registers() {
        if !inside() { return; }
        let mut full = [[0u8; 16]; 16];
        for (i, b) in full.as_flattened_mut().iter_mut().enumerate() { *b = i as u8 ^ 0x5A; }
        let (mut after, mut b) = ([[0u8; 16]; 16], [0u8; 100]);
        unsafe { std::arch::asm!(
            "movdqu xmm0, [r12]", "movdqu xmm1, [r12+16]", "movdqu xmm2, [r12+32]", "movdqu xmm3, [r12+48]", "movdqu xmm4, [r12+64]", "movdqu xmm5, [r12+80]", "movdqu xmm6, [r12+96]", "movdqu xmm7, [r12+112]",
            "movdqu xmm8, [r12+128]", "movdqu xmm9, [r12+144]", "movdqu xmm10, [r12+160]", "movdqu xmm11, [r12+176]", "movdqu xmm12, [r12+192]", "movdqu xmm13, [r12+208]", "movdqu xmm14, [r12+224]", "movdqu xmm15, [r12+240]",
            "2:", "mov eax, 318", "mov rdi, r14", "mov esi, 100", "xor edx, edx", "syscall", "cmp rax, 100", "jne 3f", "dec r15", "jnz 2b", "3:",
            "movdqu [r13], xmm0", "movdqu [r13+16], xmm1", "movdqu [r13+32], xmm2", "movdqu [r13+48], xmm3", "movdqu [r13+64], xmm4", "movdqu [r13+80], xmm5", "movdqu [r13+96], xmm6", "movdqu [r13+112], xmm7",
            "movdqu [r13+128], xmm8", "movdqu [r13+144], xmm9", "movdqu [r13+160], xmm10", "movdqu [r13+176], xmm11", "movdqu [r13+192], xmm12", "movdqu [r13+208], xmm13", "movdqu [r13+224], xmm14", "movdqu [r13+240], xmm15",
            in("r12") full.as_ptr(), in("r13") after.as_mut_ptr(), in("r14") b.as_mut_ptr(), inout("r15") 1_000_000u64 => _,
            out("rax") _, out("rdi") _, out("rsi") _, out("rdx") _, out("rcx") _, out("r11") _,
            out("xmm0") _, out("xmm1") _, out("xmm2") _, out("xmm3") _, out("xmm4") _, out("xmm5") _, out("xmm6") _, out("xmm7") _,
            out("xmm8") _, out("xmm9") _, out("xmm10") _, out("xmm11") _, out("xmm12") _, out("xmm13") _, out("xmm14") _, out("xmm15") _) };
        assert_eq!(after, full);
        assert!(b != [0; 100]);
        println!("the registers are as they were");
    }
}
/// Runs one of those inside AXIOM.
fn numbers(name: &str) -> String { format!("/programs/numbers --ignored --exact numbers::{name} --nocapture\n") }
/// Nobody gets numbers for a key before there are enough of them. Here that takes some 15 seconds: 60 moments count one bit.
#[test]
fn waits_for_numbers() {
    if !ready() { return; }
    let t = with_less("waits-numbers", axiom_host::Less::Both, &numbers("waiting"), &[("/programs/numbers", &std::env::current_exe().unwrap())], None, &["-fw_cfg", "name=opt/axiom/moments,string=60"]);
    has(&t, &["every wait ended as it should", "[axiom] random numbers: ready after "]);
}
#[test]
fn large_reads() {
    if !ready() { return; }
    has(&inside("large-reads", &numbers("large"), &[("/programs/numbers", &std::env::current_exe().unwrap())]), &["large reads went well"]);
}
#[test]
fn registers_survive() {
    if !ready() { return; }
    has(&inside("registers", &numbers("registers"), &[("/programs/numbers", &std::env::current_exe().unwrap())]), &["the registers are as they were"]);
}
/// Half a letter in a name, and names that are too long, in every Windows function that takes one.
#[test]
fn windows_names_that_are_not_text_are_refused() {
    if !ready() || !tools() { return; }
    let t = inside("win-names", "mkdir /tmp/w\necho kept > /tmp/w/keep\necho x > /tmp/hosts\nbusybox cp /bin/busybox /tmp/true\nbusybox sh -c 'o=$(printf \"p\\\\377\"); mkdir /tmp/$o; ln -s $o /tmp/plain; cd /tmp; echo > alone$o; echo > twinsp; mv twinsp twins$o; echo older > $(printf \"twinsp\\357\\277\\275\"); cd /; PLACE=$o HOME=/$o PATH=/programs:/$o:/tmp /programs/names.exe'\necho code $?\necho left\nbusybox ls -A /tmp/w\ncat /tmp/w/keep\necho end\n", &[("/programs/names.exe", &Path::new(axiom_host::SOCKETS).with_file_name("names.exe"))]);
    let said: Vec<&str> = t.lines().skip_while(|l| !l.starts_with("full and create one")).take_while(|l| !l.starts_with("code ")).collect();
    let of = |from: &str, to: &str| { let at = |n: &str| said.iter().position(|l| l.starts_with(n)).unwrap_or_else(|| panic!("{n}\n{t}")); said[at(from)..at(to)].to_vec() };
    let (win, c) = (of("full and create one", "fopen:"), of("fopen:", "long CreateFileW"));
    assert!(win.len() == 41 && c.len() == 19, "{t}");
    has(&t, &["PLACE p<fffd>\nHOME /p<fffd>\nUSERPROFILE C:\\p<fffd>\nPATH C:\\programs;C:\\tmp\n", "found by PATH: yes\n", "alone: 1, the last has 1 bytes\ntwins: 1, the last has 6 bytes\n"]);
    let wrong: Vec<&&str> = win.iter().filter(|l| !l.ends_with(": no, 123")).chain(c.iter().filter(|l| !l.ends_with(": no 42"))).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(of("long CreateFileW", "good CreateFileW"), ["long CreateFileW: no, 206", "long DeleteFileW: no, 206", "long MoveFileW: no, 206", "long fopen: no 38", "long remove: no 38", "missing remove: no 2", "in a file _access: no 2", "a folder remove: no 13", "missing _findfirst64i32: no 2", "_mkdir there: no 17", "rename there: no 17"]);
    has(&t, &["good CreateFileW: yes\ngood GetFullPathNameW: yes\ngood fopen: yes 0\ngood remove: yes 0\ncode 0\nleft\nkeep\nkept\nend\n"]);
}
/// The place to write to is emptied before anything is read. Under two names for one file, that is the file itself.
#[test]
fn a_file_copied_onto_itself_stays() {
    if !ready() || !tools() { return; }
    let t = inside("copies", "mkdir /tmp/c\ncd /tmp/c\necho what a person wrote > self\necho longer than that, and of no use to anyone > other\nbusybox ln -s self soft\nbusybox ln self hard\n/programs/copies.exe\necho code $?\ncat other\necho what a person wrote > self\nexport PATH=/nowhere\ncp self self\necho same $?\ncp self soft\necho soft $?\ncp hard self\necho hard $?\ncat self\necho what a robot wrote. > other2\ncp self other2\necho other $?\ncat other2\necho end\n", &[("/programs/copies.exe", &Path::new(axiom_host::SOCKETS).with_file_name("copies.exe"))]);
    let said: Vec<&str> = t.lines().skip_while(|l| !l.starts_with("the same name")).take_while(|l| *l != "end").collect();
    let same = ["the same name", "other capitals", "another way there", "onto a link", "from a link", "a second name", "in bytes"].map(|n| format!("{n}: no 32, 20 bytes left"));
    assert_eq!(said[..same.len().min(said.len())], same, "{t}");
    assert_eq!(said[same.len()..], ["only if new: no 80, 20 bytes left", "one that is missing: no 2, 20 bytes left", "over another: yes 0, 20 bytes left", "32 means: The process cannot access the file because it is being used by another process.", "code 0", "what a person wrote",
        "self: this is the same file as self, so nothing was copied", "same 1", "self: this is the same file as soft, so nothing was copied", "soft 1", "hard: this is the same file as self, so nothing was copied", "hard 1", "what a person wrote",
        "other 0", "what a person wrote"], "{t}");
}
/// A Windows program that hears "yes" believes that its key was made.
#[test]
fn windows_programs_hear_when_there_are_no_numbers() {
    if !ready() { return; }
    let t = inside("win-random", "/programs/random.exe\n", &[("/programs/random.exe", &Path::new(axiom_host::SOCKETS).with_file_name("random.exe"))]);
    has(&t, &["random numbers: they came\n", "BCryptGenRandom said no\n", "ProcessPrng said no\n", "SystemFunction036 said no\n", "rand_s said no\n"]);
}

/// Runs a script on a changed virtual computer and gives back what was said once every one of `until` has been said as often as
/// asked, or once the computer has stopped by itself, which the second answer says. AXIOM says how it tries to turn off or
/// restart before each try.
fn power_run(name: &str, script: &str, change: &[(&str, &str)], reboot: bool, until: (&str, usize)) -> (String, bool) { changed_run(name, script, &[], change, &[], reboot, until) }
/// The same with more files on the disk, and more arguments for the virtual computer.
fn changed_run(name: &str, script: &str, extra: &[(&str, &Path)], change: &[(&str, &str)], more: &[&str], reboot: bool, until: (&str, usize)) -> (String, bool) {
    let (disk, sc, out) = (temp(&format!("{name}.img")), temp(&format!("{name}.sh")), temp(&format!("{name}.txt")));
    axiom_host::make_disk(&disk, extra).unwrap();
    fs::write(&sc, script).unwrap();
    let made = axiom_host::scripted(&disk, &sc, None).unwrap();
    let args = made.get_args().map(|a| a.to_str().unwrap().to_string()).filter(|a| !(reboot && a == "-no-reboot"))
        .map(|a| change.iter().find(|c| c.0 == a).map_or(a, |c| c.1.to_string()));
    let mut c = Command::new(made.get_program()).args(args).args(more).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    let end = Instant::now() + limit();
    let said = || String::from_utf8_lossy(&fs::read(&out).unwrap_or_default()).replace('\r', "");
    while c.try_wait().unwrap().is_none() && said().matches(until.0).count() < until.1 && Instant::now() < end { std::thread::sleep(Duration::from_millis(50)); }
    let stopped = c.try_wait().unwrap().is_some();
    let _ = c.kill();
    let _ = c.wait();
    let t = said();
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    (t, stopped)
}

/// `q35` answers on the port AXIOM once had written into it, so the other kind of computer is used: there nothing does but the tables.
#[test]
fn turning_off_goes_through_the_acpi_tables() {
    if !ready() { return; }
    // Left able to restart: a computer that was reset where it should have turned off would start again.
    let (t, stopped) = power_run("off-pc", "poweroff\n", &[("q35", "pc")], true, ("kernel ready", 2));
    assert!(stopped && t.matches("kernel ready").count() == 1, "{t}");
    has(&t, &["[axiom] ACPI tables: ", "turning off: ACPI tables, port 0xb004, value 0x2001"]);
    assert!(!t.contains("turning off: the firmware"), "{t}");
}

#[test]
fn restarting_goes_through_the_acpi_tables() {
    if !ready() { return; }
    let (t, _) = power_run("restart-q35", "restart\n", &[], true, ("kernel ready", 2));
    has(&t, &["restarting: ACPI tables, port 0xcf9, value 0xf"]);
    assert_eq!(t.matches("kernel ready").count(), 2, "{t}");
    assert!(!t.contains("restarting: port") && !t.contains("restarting: triple"), "{t}");
    on_purpose(&t);
    // This kind has no reset register.
    let (t, _) = power_run("restart-pc", "restart\n", &[("q35", "pc")], true, ("kernel ready", 2));
    has(&t, &["restarting: port 0xcf9, value 0x6"]);
    assert_eq!(t.matches("kernel ready").count(), 2, "{t}");
    assert!(!t.contains("restarting: ACPI") && !t.contains("restarting: triple"), "{t}");
    on_purpose(&t);
}
/// The second start knows that the first was ended by someone.
fn on_purpose(t: &str) {
    let (first, second) = t.split_once("restarting: ").unwrap();
    assert!(first.contains("[axiom] last start: nothing kept") && second.contains("[axiom] last start: state 3, ") && second.contains(" bytes kept, 1 early"), "{t}");
}

/// A crash, a restart without anyone's help, and the reason in a file.
#[test]
fn a_crash_leaves_its_reason() {
    if !ready() { return; }
    let today = || String::from_utf8(Command::new("date").args(["-u", "+%Y-%m-%d"]).output().unwrap().stdout).unwrap().trim().to_string();
    // `later` crashes once the desktop is there, and `twice` crashes again while it says why.
    for (name, how, change) in [("q35", "once", &[][..]), ("pc", "once", &[("q35", "pc")][..]), ("q35", "later", &[][..]), ("q35", "twice", &[][..])] {
        let before = today();
        let (t, _) = changed_run(&format!("reason-{name}-{how}"), "cat /var/log/last-start.txt\n", &[], change, &["-fw_cfg", &format!("name=opt/axiom/crash,string={how}")], true, ("script finished with 0", 1));
        // The second start prints what the first one said, so only what comes after its own line counts.
        let starts: Vec<&str> = t.splitn(3, "[axiom] kernel ready").collect();
        assert!(starts.len() == 3 && starts[1].contains("[axiom] last start: state 4, ") && starts[1].contains(" bytes kept, 2 early"), "{how}\n{t}");
        let file = starts[2];
        assert!([before, today()].iter().any(|d| file.contains(&format!("AXIOM crashed. Noted at the start after it, {d} "))), "{how}\n{t}");
        // Not the way in the tables of `q35`: it would switch the power off and on, and a real PC would keep nothing.
        has(file, &["[axiom] processor: cr0 ", "[axiom] kernel ready", "[axiom] KERNEL PANIC: ", "\ntrap 14 ", "[axiom] called from: ", "script finished with 0"]);
        assert!(!file.contains("restarting: ACPI") && file.matches("KERNEL PANIC").count() == 1, "{how}\n{t}");
        // What says these lines may be what crashed the second time.
        assert_eq!(file.contains("[axiom] restarting: port 0xcf9, value 0x6"), how != "twice", "{how}\n{t}");
        let names = axiom_host::symbol::explain(file);
        assert!(names.contains(" kernel::crash_on_purpose + ") && names.contains(" kernel::start + "), "{names}\n{t}");
    }
}
/// The reason stays until someone has seen it, and the next start says that there was one.
#[test]
fn a_crash_waits_for_a_key() {
    if !ready() { return; }
    let data = save_disk("key", 1024);
    // Where the file goes there is something else.
    inside_with("key-before", "busybox mkdir -p /var\nbusybox rm -rf /var/log\necho mine > /var/log\n", &[], Some(&data));
    // And no memory is left when it crashes.
    let mut d = desk_starting("key", Some(&data), &[], &["-fw_cfg", "name=opt/axiom/crash,string=full"]);
    d.said("[axiom] called from: ", 1);
    let crashed = Instant::now();
    // Someone was typing, and holds a key.
    let down = |d: &mut Desk| d.r.events("{\"type\":\"key\",\"data\":{\"down\":true,\"key\":{\"type\":\"qcode\",\"data\":\"b\"}}}");
    d.keys("a");
    down(&mut d);
    shows(&mut d, "The crash", &["Something went wrong inside the system itself. AXIOM starts again in 30 seconds, or when you press a key."], &draw::UI);
    shows(&mut d, "The crash", &["trap 14 err 0x0 at "], &draw::MONO);
    keep_picture(&mut d, "crash");
    std::thread::sleep(Duration::from_millis(3000).saturating_sub(crashed.elapsed()));
    d.r.click(640, 400, 1);
    down(&mut d);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!d.log().contains("restarting: "), "it didn't wait for a new key\n{}", d.log());
    d.keys("a");
    d.said("[axiom] restarting: ", 1);
    assert!(crashed.elapsed() < Duration::from_secs(20), "it didn't listen to the key");
    d.said("[axiom] last start: state 4, ", 1);
    d.appears(2);
    shows(&mut d, "The message", &["AXIOM stopped unexpectedly last time."], &draw::UI);
    let p = d.r.picture();
    assert!(shown(&p, "What it said last", &draw::UI).is_none(), "it names a file that isn't there");
    // And a restart that someone asks for is nothing to talk about.
    d.menu(1);
    d.said("[axiom] last start: state 3, ", 1);
    d.appears(3);
    std::thread::sleep(Duration::from_millis(1500));
    let p = d.r.picture();
    assert!(shown(&p, "Programs", &draw::UI).is_some() && shown(&p, "AXIOM stopped unexpectedly", &draw::UI).is_none(), "it calls a restart from the menu unexpected");
    d.menu(0);
    assert!(ended(&mut d.c, limit()), "AXIOM didn't turn off\n{}", d.log());
    assert_eq!(d.log().matches("KERNEL PANIC").count(), 1, "{}", d.log());
    let _ = fs::remove_file(data);
}
/// Nobody has to be there. And without a save disk there are two messages at the next start, one beside the other.
#[test]
fn a_crash_doesnt_wait_for_ever() {
    if !ready() { return; }
    let mut d = desk_starting("alone", None, &[], &["-fw_cfg", "name=opt/axiom/crash,string=once"]);
    d.r.end += Duration::from_secs(35);
    d.said("[axiom] called from: ", 1);
    let crashed = Instant::now();
    d.said("[axiom] restarting: ", 1);
    let waited = crashed.elapsed().as_secs_f64();
    assert!((29.0..40.0).contains(&waited), "it waited {waited} seconds");
    d.appears(2);
    shows(&mut d, "The messages", &["AXIOM stopped unexpectedly last time. What it said last", "is in /var/log/last-start.txt.", "AXIOM was started without a save disk, so new and"], &draw::UI);
    keep_picture(&mut d, "crash-two-messages");
    d.menu(0);
    assert!(ended(&mut d.c, limit()), "AXIOM didn't turn off\n{}", d.log());
}
/// What the last start said isn't worth anything that belongs to a person: not a folder with that name, and not the room for their files.
#[test]
fn the_last_start_takes_nobodys_place() {
    if !ready() || !tools() { return; }
    let again = |name: &str, data: &Path, script: &str, until: (&str, usize)| changed_run(name, script, &[], &[], &["-drive", &format!("if=virtio,format=raw,werror=report,file={}", data.display())], true, until).0;
    let data = save_disk("place", 1024);
    inside_with("place-before", "busybox mkdir -p /var/log/last-start.txt\necho mine > /var/log/last-start.txt/precious\n", &[], Some(&data));
    let t = again("place", &data, "busybox cat /var/log/last-start.txt/precious\nrestart\n", ("\nmine\n", 2));
    assert!(t.contains("[axiom] last start: state 3, ") && t.matches("\nmine\n").count() == 2, "{t}");
    let _ = fs::remove_file(data);
    // There would be room for it, but then hardly any for the next file.
    let data = save_disk("last-room", 1024);
    let fill = "busybox sh -c 'n=$(busybox df -k /home | busybox tail -1 | busybox awk \"{print \\$4}\"); busybox dd if=/dev/zero of=/home/big bs=1024 count=$((n-2))'\nbusybox df -k /home\n";
    has(&inside_with("last-room-before", fill, &[], Some(&data)), &["script finished with 0"]);
    let t = again("last-room", &data, "busybox sh -c 'test -e /var/log/last-start.txt && echo written; echo mine > /home/small; busybox sync; echo saved'\nrestart\n", ("\nsaved\n", 2));
    assert!(t.contains("[axiom] last start: state 3, ") && t.matches("\nsaved\n").count() == 2 && !t.contains("\nwritten\n") && !t.contains("the save disk is full"), "{t}");
    has(&inside_with("last-room-after", "cat /home/small\n", &[], Some(&data)), &["\nmine\n"]);
    let _ = fs::remove_file(data);
}
/// A reset from outside, such as the computer's own button, is no crash, but nobody asked AXIOM for it either.
#[test]
fn a_reset_is_noticed() {
    if !ready() || !tools() { return; }
    let data = save_disk("reset", 4096);
    let mut d = desk_starting("reset", Some(&data), &[], &[]);
    d.appears(1);
    d.menu(NOTES);
    std::thread::sleep(Duration::from_millis(500));
    d.keys("d e a r spc a n n a alt+f4");
    d.said("[axiom] question: ", 1);
    d.r.say("{\"execute\":\"system_reset\"}");
    d.said("[axiom] last start: state 2, ", 1);
    // The desktop hadn't been up for a minute.
    d.said(" bytes kept, 2 early", 1);
    d.appears(2);
    shows(&mut d, "The message", &["AXIOM stopped unexpectedly last time. What it said last", "is in /var/log/last-start.txt."], &draw::UI);
    keep_picture(&mut d, "crash-message");
    d.menu(0);
    d.off("turning off");
    // A start that never reached the kernel said nothing, and what the disk has about an earlier one stays.
    let mut d = desk_starting("reset-early", Some(&data), &[], &PATIENT);
    d.said("Hold Shift", 1);
    d.r.say("{\"execute\":\"system_reset\"}");
    d.said("[axiom] last start: state 1, 0 bytes kept, 2 early", 1);
    d.appears(1);
    shows(&mut d, "The message", &["AXIOM stopped unexpectedly last time."], &draw::UI);
    assert!(shown(&d.r.picture(), "last-start.txt", &draw::UI).is_none(), "it names a file that has nothing about that start");
    d.menu(0);
    d.off("turning off");
    // On a computer that was off nothing is kept, and the file stays as well.
    let t = inside_with("reset-after", "cat /var/log/last-start.txt\n", &[], Some(&data));
    let (start, file) = t.split_once("[axiom] kernel ready").unwrap();
    has(start, &["[axiom] last start: nothing kept"]);
    has(file, &["AXIOM was cut short while it ran. Noted at the start after it, ", "[axiom] processor: cr0 ", "[axiom] kernel ready", "script finished with 0"]);
    assert!(!file.contains("question") && !file.contains("notes") && !file.contains("anna"), "{t}");
    let _ = fs::remove_file(data);
}

/// The loader listens longer, so that a busy computer can't make a test miss the moment.
const PATIENT: [&str; 2] = ["-fw_cfg", "name=opt/axiom/patient,string=1"];
/// Whether the desktop's bar says so on its right, beside the clock. A window with that name has a place in the bar, too.
fn called_safe(p: &[u8]) -> bool {
    let corner: Vec<u8> = p.iter().enumerate().map(|(i, b)| if i / 3 / 1280 > 754 && i / 3 % 1280 > 1000 { *b } else { 0 }).collect();
    shown(&corner, "Safe start", &draw::UI).is_some()
}
#[test]
fn shift_gives_a_safe_start() {
    if !ready() || !online() { return; }
    let data = save_disk("safe", 1024);
    inside_with("safe-before", "echo kept > /home/mine\n", &[], Some(&data));
    // This one has only the second that everybody gets.
    let mut d = desk_starting("safe", Some(&data), &[], &[]);
    d.hold_shift();
    d.appears(1);
    shows(&mut d, "The desktop", &["This is a safe start. The network is off, and the size"], &draw::UI);
    assert!(called_safe(&d.r.picture()), "the bar doesn't say that this is a safe start");
    keep_picture(&mut d, "safe-start");
    assert!(!d.log().contains("[axiom] network: ") && !d.log().contains("no network card"), "it looked for the network\n{}", d.log());
    assert!(d.log().contains("[axiom] random numbers: device 0, "), "it asked the device for random numbers\n{}", d.log());
    d.menu(MONITOR);
    shows(&mut d, "Monitor", &["No network: this is a safe start"], &draw::UI);
    // Saved files are there, and what is made now is saved.
    d.keys("ctrl+alt+t");
    d.r.until_waits();
    d.keys("c p spc slash h o m e slash m i n e spc slash h o m e slash s a f e ret");
    d.r.until_waits();
    // Nothing of it is left at the next start.
    d.menu(1);
    d.said("[axiom] network: ", 1);
    d.appears(2);
    d.r.settle("a new start");
    let p = d.r.picture();
    assert!(shown(&p, "Programs", &draw::UI).is_some() && !called_safe(&p) && shown(&p, "Safe start", &draw::UI).is_none(), "it still says that this is a safe start");
    assert_eq!(d.log().matches("safe start: no network").count(), 1, "{}", d.log());
    d.menu(0);
    d.off("turning off");
    has(&inside_with("safe-after", "cat /home/safe\n", &[], Some(&data)), &["\nkept\n"]);
    let _ = fs::remove_file(data);
}
/// Whatever the screen shows when AXIOM starts can be seen, and what AXIOM would change it to perhaps can't.
#[test]
fn a_safe_start_leaves_the_screen_alone() {
    if !ready() { return; }
    let mut d = desk_starting("less", None, &[], &[&["-global", "VGA.xres=800", "-global", "VGA.yres=600"], &PATIENT[..]].concat());
    d.hold_shift();
    d.said(" free, screen 800x600", 1);
    // Pictures are read as if the screen had its usual size, so only keys are used here.
    let type_in = |d: &mut Desk, start: usize, line: &str| {
        d.said("kernel ready", start);
        std::thread::sleep(Duration::from_millis(1500));
        d.keys("ctrl+alt+t");
        std::thread::sleep(Duration::from_millis(1000));
        d.keys(line);
    };
    type_in(&mut d, 1, "r e s t a r t ret");
    d.r.ends = true;
    type_in(&mut d, 2, "p o w e r o f f ret");
    let t = d.log();
    d.off("turning off");
    assert!(t.contains(" free, screen 1280x1024"), "an ordinary start doesn't change this screen, so this shows nothing\n{t}");
}
#[test]
fn escape_shows_the_choices() {
    if !ready() { return; }
    let data = save_disk("choices", 1024);
    let mut d = desk_starting("choices", Some(&data), &[], &PATIENT);
    d.r.end += Duration::from_secs(20);
    d.choices(1);
    keep_picture(&mut d, "start-menu");
    has(&d.log(), &["  Safe start", "  Turn off", "A safe start leaves the network off and the size of the screen as it is.", "Choose with the arrow keys, then press Enter."]);
    assert!(!d.log().contains("Safe start begins in") && !d.log().contains("three times"), "{}", d.log());
    d.keys("ret");
    d.appears(1);
    assert!(!d.log().contains("safe start: no network"), "{}", d.log());
    d.menu(1);
    d.choices(2);
    d.keys("down down");
    d.said("> Turn off", 1);
    d.keys("up");
    d.said("> Safe start", 2);
    d.keys("ret");
    d.said("[axiom] safe start: no network", 1);
    d.appears(2);
    d.menu(1);
    d.choices(3);
    d.keys("down down");
    d.said("> Turn off", 2);
    d.keys("ret");
    assert!(ended(&mut d.c, limit()), "it didn't turn off\n{}", d.log());
    assert_eq!(d.log().matches("kernel ready").count(), 2, "{}", d.log());
    let _ = fs::remove_file(data);
}
/// The way out when AXIOM can't start any more. Nobody has to be there for it, but someone who is there isn't hurried.
#[test]
fn three_failed_starts_lead_to_a_safe_start() {
    if !ready() { return; }
    let data = save_disk("three", 1024);
    let mut d = desk_starting("three", Some(&data), &[], &PATIENT);
    d.r.end += Duration::from_secs(120);
    // The first one doesn't get as far as the kernel, and the computer was off before it.
    d.said("Hold Shift", 1);
    d.r.say("{\"execute\":\"system_reset\"}");
    for start in 1..=2 {
        d.said("kernel ready", start);
        assert!(!d.log().contains("> "), "{}", d.log());
        d.r.say("{\"execute\":\"system_reset\"}");
    }
    d.said("> Safe start", 1);
    d.said("Safe start begins in 25 seconds if no key is pressed.", 1);
    keep_picture(&mut d, "start-menu-by-itself");
    has(&d.log(), &["AXIOM stopped soon after it started, at least three times in a row."]);
    d.keys("up");
    d.said("> Start AXIOM", 1);
    d.keys("down");
    let pressed = Instant::now();
    d.said("[axiom] safe start: no network", 1);
    let waited = pressed.elapsed().as_secs_f64();
    // The loader counts pauses, which take longer on a busy computer.
    assert!(waited >= 29.0, "it waited {waited} seconds after the last key");
    assert_eq!(d.log().matches("Hold Shift").count(), 3, "{}", d.log());
    d.appears(3);
    shows(&mut d, "The desktop", &["This is a safe start. The network is off, and the size", "AXIOM stopped unexpectedly last time. What it said last"], &draw::UI);
    keep_picture(&mut d, "safe-start-by-itself");
    d.menu(0);
    d.off("turning off");
    let _ = fs::remove_file(data);
}
/// Nobody is there to answer, however the starts before went.
#[test]
fn a_script_is_never_asked() {
    if !ready() { return; }
    let mut d = desk_starting("asked", None, &[], &["-fw_cfg", "name=opt/axiom/script,string=busybox sleep 100"]);
    for start in 1..=3 { d.said("kernel ready", start); d.r.say("{\"execute\":\"system_reset\"}"); }
    d.said("kernel ready", 4);
    let t = d.log();
    assert!(t.contains(" bytes kept, 3 early") && !t.contains("Hold Shift") && !t.contains("> "), "{t}");
}

/// Not a test of its own: the next test runs this inside AXIOM.
#[test]
#[ignore = "runs inside AXIOM, started by names_and_traces_are_not_kept"]
fn falls() { if Path::new("/axiom/winrun").exists() { unsafe { std::ptr::null_mut::<u8>().write_volatile(1) } } }
/// Whatever starts next on the computer can read what is kept, so it holds nothing about what a person does.
#[test]
fn names_and_traces_are_not_kept() {
    if !ready() || !tools() { return; }
    let script = "busybox sh -c 'test -f /var/log/last-start.txt && echo BEGIN && cat /var/log/last-start.txt && echo END'\nexport AXIOM_TRACE=calls\n\
        /programs/letter-to-anna --ignored --exact ask\n/programs/letter-to-anna --ignored --exact falls\nexport AXIOM_TRACE=no\nrestart\n";
    let (t, _) = changed_run("names", script, &[("/programs/letter-to-anna", &std::env::current_exe().unwrap())], &[], &[], true, ("\nEND", 1));
    let (first, rest) = t.split_once("\nBEGIN\n").unwrap_or_else(|| panic!("no file about the last start\n{t}"));
    has(first, &["[trace] letter-to-anna(", "[axiom] letter-to-anna asked for unknown system call 9999", "[axiom] letter-to-anna (pid "]);
    let (head, kept) = rest.split("\nEND").next().unwrap().split_once('\n').unwrap();
    assert!(head.starts_with("AXIOM was stopped on purpose. Noted at the start after it, "), "{head}");
    has(kept, &["[axiom] processor: cr0 ", "[axiom] kernel ready: ", "[axiom] restarting: "]);
    assert!(!kept.contains("anna") && !kept.contains("[trace]") && !kept.contains("network: 1") && kept.lines().all(|l| l.starts_with("[axiom] ")), "{kept}");
}

#[test]
fn a_computer_that_lacks_something_is_refused_with_the_reason() {
    if !ready() { return; }
    for (name, change, what) in [("nx", &[("host", "host,-nx"), ("max", "max,-nx")][..], "(NX)"), ("smep", &[("host", "host,-smep"), ("max", "max,-smep")][..], "(SMEP)"), ("memory", &[("1024", "900")][..], "892 MB of memory")] {
        let (t, _) = power_run(&format!("refused-{name}"), "poweroff\n", change, false, ("It needs", 1));
        has(&t, &["AXIOM can't start on this computer: ", what, ". It needs "]);
        assert!(!t.contains("kernel ready"), "{t}");
    }
    let (t, _) = power_run("enough", "poweroff\n", &[("1024", "950")], false, ("kernel ready", 1));
    has(&t, &["kernel ready"]);
    // Bit 11 is there where the processor has it.
    assert!(["660", "e60"].iter().any(|low| t.contains(&format!("[axiom] processor: cr0 0x80010033 cr4 0x100{low}\n"))), "{t}");
}
/// The number before " kHz" after `before`.
fn khz(t: &str, before: &str) -> f64 {
    t.split(before).skip(1).find_map(|rest| rest.split_once(" kHz")?.0.parse().ok()).unwrap_or_else(|| panic!("missing: {before}\n{t}"))
}
#[test]
fn a_wrong_clock_is_put_right() {
    if !ready() || !tools() { return; }
    for (name, change, reference) in [("hpet", &[][..], "the HPET"), ("acpi", &[("q35", "q35,hpet=off")][..], "the ACPI timer")] {
        // The figure the start came with is half as large again as it should be, and later the same happens once more.
        let (t, _) = changed_run(&format!("clock-{name}"), "busybox sleep 4\n", &[], change, &["-fw_cfg", "name=opt/axiom/tsc,string=150", "-fw_cfg", "name=opt/axiom/drift,string=150"], false, ("script finished", 1));
        let (measured, said) = (khz(&t, "[axiom] clock: "), khz(&t, "the start said "));
        // The loader's own figure, made wrong here, can be some percent high besides, when this computer is busy.
        assert!(said / measured > 1.4, "{t}");
        assert!(t.contains(&format!("by {reference} (")) && t.contains("doesn't promise a steady counter"), "{t}");
        let again = khz(&t, "[axiom] clock: now ");
        assert!((again / measured - 1.0).abs() < 0.001, "{t}");
    }
}

// ---- Services ----

/// A service's file for `serves`, which does what its first word says.
fn service(name: &str, does: &str, more: &str) -> (String, Vec<u8>) { (format!("/t/{name}.service"), format!("name = \"{name}\"\nsays = \"Test {name}\"\nrun = \"/t/serves {does}\"\n{more}").into_bytes()) }
/// Words with one space between them, whatever the columns are like.
fn close(t: &str) -> String { t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ") + "\n").collect() }
fn with_services(name: &str, script: &str, services: &[(String, Vec<u8>)], data: Option<&Path>) -> String {
    let serves = fs::read(axiom_host::SERVES).unwrap();
    let files: Vec<(&str, &[u8])> = services.iter().map(|(n, b)| (&n[..], &b[..])).chain([("/t/serves", &serves[..])]).collect();
    let here: Vec<_> = files.iter().enumerate().map(|(i, f)| { let p = temp(&format!("{name}-{i}")); fs::write(&p, f.1).unwrap(); p }).collect();
    let extra: Vec<(&str, &Path)> = files.iter().zip(&here).map(|(f, p)| (f.0, p.as_path())).collect();
    // The tries of one that is given up alone take 31 seconds.
    let (t, done) = attempt(name, script, &extra, data, 2 * limit());
    for p in here { let _ = fs::remove_file(p); }
    assert!(done, "AXIOM didn't finish: {name}\n--- AXIOM printed ---\n{t}");
    t
}

#[test]
fn services_start_and_come_back() {
    if !ready() || !tools() { return; }
    let all = [
        service("fails", "fails 5 /tmp/fails", ""), service("gone", "ends 1", ""), service("silent", "stays", "ready = \"says-so\"\nagain = \"never\"\n"), service("family", "child /tmp/family", ""),
        service("slow", "slow 2500", "ready = \"says-so\"\n"), service("answers", "answers", "socket = \"/run/t/answers\"\nsocket-mode = \"640\"\nafter = [\"slow\"]\n"), service("looks", "looks", ""),
        service("fills", "fills 1100", ""), service("nightly", "stays", "at = \"03:30\"\n"), service("spare", "stays", "on = \"no\"\n"), service("nothing", "stays", "").clone(),
        ("/t/pipes.service".into(), b"name = \"pipes\"\nsays = \"Test pipes\"\nrun = [\"/bin/busybox\", \"sh\", \"-c\", \"(busybox yes; echo yes gave $? >&2) | busybox head -n 1\"]\nagain = \"never\"\n".to_vec()),
        ("/t/missing.service".into(), b"name = \"missing\"\nsays = \"Test missing\"\nrun = \"/t/nobody\"\nagain = \"never\"\n".to_vec()),
        ("/t/wrong.service".into(), b"name = \"wrong\"\nsays = \"a\"\nrun = \"/a\"\nrestart = \"always\"\n".to_vec()),
    ];
    let names = all.iter().map(|(n, _)| &n[..]).collect::<Vec<_>>().join(" ");
    let say = |n: &str, c: &str| format!("echo [{n}\n{c}\necho {n} gave $?]\n");
    let mut script = format!("services\necho before gave $?\nservices log looks\n/axiom/services watch {names} &\nbusybox sleep 1\n");
    script += &say("asked early", "/t/serves asks /run/t/answers");
    script += "busybox stat -c 'socket %a' /run/t/answers /run/axiom/services\n";
    script += &say("second", "services watch");
    script += &say("copies", "/t/serves counts 'serves child'\n/t/serves counts left-behind");
    script += "busybox sleep 34\n";
    script += &say("list", "services");
    for (n, c) in [("stop", "services stop slow"), ("stop again", "services stop slow"), ("stopped", "/t/serves asks /run/axiom/services list | busybox grep slow | busybox cut -f 2"), ("start", "services start slow"), ("again", "services again looks"), ("off", "services off looks"), ("on", "services on spare"),
        ("kept", "busybox cat /var/lib/axiom/services | busybox grep -E '^(looks|spare|gone) '"), ("nobody", "services start nobody"), ("bad name", "services log ../../etc/passwd"), ("timed", "services start nightly"), ("silly", "services dance"),
        ("log", "services log fails"), ("log of looks", "services log looks"), ("log of pipes", "services log pipes"), ("log of silent", "services log silent"), ("log of missing", "services log missing"), ("log of gone", "services log gone"), ("log of family", "services log family"),
        ("sizes", "busybox stat -c '%n %a' /var/log/services/fills.log /var/log/services/fills.log.1\nbusybox tail -c 3 /var/log/services/fills.log.1 | busybox wc -c"), ("check", "services check /t/looks.service"), ("check wrong", "services check /t/wrong.service"),
        // One that isn't polite must not keep others from being heard.
        ("flood", "/t/serves floods /run/axiom/services"), ("long", "/t/serves asks /run/axiom/services ''")] { script += &say(n, c); }
    script += "/t/serves crowds /run/axiom/services &\nbusybox sleep 1\n";
    script += &say("crowd", "services start slow");
    // Killed, it leaves its socket behind and its services running: only the kernel, which has its own, clears up after that.
    script += "/t/serves kills 'services watch'\nbusybox sleep 1\n";
    script += &say("after", "services\nls /run/axiom");
    let t = with_services("services", &script, &all, None);
    let c = close(&t);
    let part = |n: &str| { let from = c.find(&format!("[{n}\n")).unwrap_or_else(|| panic!("{n} isn't there\n{t}")); let c = &c[from + n.len() + 2..]; c[..c.find(&format!("{n} gave ")).unwrap_or_else(|| panic!("{n} never ended\n{t}")) + n.len() + 7].to_string() };
    let is = |n: &str, want: &str| assert_eq!(part(n), want, "{t}");
    has(&t, &["Services aren't running, so there is nothing to list.\nbefore gave 1", "looks has no log yet.", "socket 640\nsocket 600\n"]);
    is("asked early", "hello from answers, 1 true\nasked early gave 0");
    is("second", "Services are running already.\nsecond gave 1");
    is("copies", "1\n0\ncopies gave 0");
    let list = part("list");
    assert!(list.starts_with("Everything here runs as the administrator until AXIOM has accounts.\nname state since memory next whose what it does\n"), "{t}");
    for (n, state) in [("fails", "on"), ("gone", "given up"), ("silent", "ended"), ("family", "on"), ("slow", "on"), ("answers", "on"), ("looks", "on"), ("spare", "off"), ("pipes", "ended"), ("missing", "ended")] {
        let l = list.lines().find(|l| l.starts_with(&format!("{n} "))).unwrap_or_else(|| panic!("{n} isn't listed\n{t}"));
        assert!(l.starts_with(&format!("{n} {state} 20")) && l.ends_with(&format!("the administrator's Test {n}")) && l.contains(" MB ") == (state == "on"), "{l}");
    }
    let nightly = list.lines().find(|l| l.starts_with("nightly waiting 20")).unwrap_or_else(|| panic!("{t}"));
    assert!(nightly.contains(" - 20") && nightly.ends_with(" 03:30 the administrator's Test nightly"), "{nightly}");
    has(&list, &["wrong.service line 4: AXIOM doesn't know \"restart\". Did you mean \"again\"?\n", "list gave 0"]);
    is("stop", "slow has ended.\nstop gave 0");
    is("stop again", "slow isn't running.\nstop again gave 0");
    is("stopped", "ended\nstopped gave 0");
    is("start", "slow runs.\nstart gave 0");
    is("again", "looks runs.\nagain gave 0");
    is("off", "looks has ended.\noff gave 0");
    is("on", "spare runs.\non gave 0");
    let kept: Vec<String> = part("kept").lines().map(|l| { let w: Vec<&str> = l.split(' ').collect(); if w.len() == 7 { format!("{} {} {} {}", w[0], w[1], w[5], w[6]) } else { l.into() } }).collect();
    assert_eq!(kept, ["gone - 1 -", "looks off signal-15 -", "spare on - -", "kept gave 0"], "{t}");
    is("nobody", "There is no service called \"nobody\".\nnobody gave 1");
    is("bad name", "\"../../etc/passwd\" can't be a service's name.\nbad name gave 1");
    is("timed", "nightly runs.\ntimed gave 0");
    assert!(part("silly").starts_with("Use:\n") && part("silly").ends_with("silly gave 1"), "{t}");
    // A line without its time.
    let log = |n: &str| part(n).lines().map(|l| if l.starts_with("20") && l.len() > 19 { l[20..].to_string() } else { l.into() }).collect::<Vec<_>>();
    let said = log("log");
    assert_eq!(said[..4], ["started", "try 0", "ended with 1", "starts again in 1 second"], "{t}");
    assert_eq!(said.iter().filter(|l| *l == "started").count(), 6, "{t}");
    assert!(said.contains(&"starts again in 16 seconds".to_string()) && said.contains(&"it stays now".to_string()), "{t}");
    let looks = log("log of looks");
    // "terminal -6": there is none to open. Files 3 and 4 aren't open.
    assert_eq!(looks[..7], ["started", "terminal -6, mask 0, signal 15: 0, files -9 -9", "session true, group true", "in /", "knows AXIOM_SERVICE=looks HOME=/home PATH=/bin:/usr/bin:/usr/local/bin USER=root", "[31mred[0m", "ended by signal 15"], "{t}");
    has(&log("log of pipes").join("\n"), &["yes gave 141", "ended with 0"]);
    has(&log("log of silent").join("\n"), &["It didn't say within 30 seconds that it is ready.\nended by signal 15"]);
    has(&log("log of missing").join("\n"), &["couldn't start: "]);
    has(&log("log of gone").join("\n"), &["given up: it ended 6 times in a row within a minute"]);
    is("sizes", "/var/log/services/fills.log 600\n/var/log/services/fills.log.1 600\n3\nsizes gave 0");
    has(&part("check"), &["looks.service is right.\nIts program has to stay in the foreground", "check gave 0"]);
    is("check wrong", "wrong.service line 4: AXIOM doesn't know \"restart\". Did you mean \"again\"?\ncheck wrong gave 1");
    has(&part("flood"), &["That request is too long."]);
    is("long", "no\n\"\" isn't something services can do.\n.\nlong gave 0");
    has(&t, &["101 came, most were let go: true"]);
    is("crowd", "slow runs already.\ncrowd gave 0");
    is("after", "Services aren't running, so there is nothing to list.\nservices\nafter gave 0");
}

/// Two services and one path. Whoever gets it later must not lose it when the one before lets go, and a name that is gone comes back.
#[test]
fn a_socket_changes_hands() {
    if !ready() || !tools() { return; }
    let socket = |n: &str, at: &str| service(n, "answers", &format!("socket = \"/run/t/{at}\"\n"));
    let (a, a2, b) = (socket("a", "x"), socket("a", "y"), socket("b", "x"));
    let script = "/axiom/services watch /t/a.service /t/b.service &\nbusybox sleep 1\n/t/serves asks /run/t/x\ncp /t/a2 /t/a.service\ncp /t/b2 /t/b.service\nservices again b\nservices again a\nbusybox sleep 3\necho moved\n/t/serves asks /run/t/x\n/t/serves asks /run/t/y\nrm /run/t/y\nservices again a\n/t/serves asks /run/t/y\necho done\n";
    let t = with_services("hands", script, &[a, ("/t/a2".into(), a2.1), ("/t/b2".into(), b.1)], None);
    has(&t, &["Its socket /run/t/x belongs to a."]);
    let (before, after) = t.split_once("moved\n").unwrap();
    assert!(before.contains("hello from a,") && !before.contains("hello from b,"), "{t}");
    let who: Vec<&str> = after.split("done").next().unwrap().lines().filter_map(|l| l.strip_prefix("hello from ")?.split(',').next()).collect();
    assert_eq!(who, ["b", "a", "a"], "{t}");
}
/// A pipe in the place of one of the watcher's own files: opening one waits for somebody at the other end, and there is nobody.
/// The same program with this much more memory that is empty at first and can be written.
fn with_much(program: &str, more: u64) -> Vec<u8> {
    let mut b = fs::read(program).unwrap();
    let n = |b: &[u8], at: usize, k: usize| b[at..at + k].iter().rev().fold(0u64, |v, x| v << 8 | *x as u64);
    let (at, count) = (n(&b, 32, 8) as usize, n(&b, 56, 2) as usize);
    let last = (0..count).map(|i| at + i * 56).filter(|p| n(&b, *p, 4) == 1).max_by_key(|p| n(&b, p + 16, 8)).unwrap();
    assert!(n(&b, last + 4, 4) & 2 != 0, "its last part can be written");
    let size = n(&b, last + 40, 8) + more;
    b[last + 40..last + 48].copy_from_slice(&size.to_le_bytes());
    b
}
/// Linux begins such a program and ends it with signal 11, because the old one is gone by then. Here the old one hears of it.
#[test]
fn a_program_larger_than_its_limit_doesnt_start() {
    if !ready() { return; }
    let (p, facts) = (temp("much"), Path::new(axiom_host::LIMITS));
    fs::write(&p, with_much(axiom_host::LIMITS, 100 << 20)).unwrap();
    let t = inside("much", "echo without\n/programs/much size\necho with\n/programs/facts with 2 67108864 /programs/much size\necho enough\n/programs/facts with 2 134217728 /programs/much size\necho end\n", &[("/programs/much", &p), ("/programs/facts", facts)]);
    let _ = fs::remove_file(p);
    let between = |a: &str, b: &str| t.split_once(&format!("\n{a}\n")).and_then(|(_, r)| r.split_once(&format!("\n{b}\n"))).unwrap_or_else(|| panic!("{t}")).0.to_string();
    assert!(between("without", "with").contains("== size") && between("enough", "end").contains("== size"), "{t}");
    assert_eq!(between("with", "enough"), "-12", "{t}");
}
/// An address that can't be written, instead of the answer that there is no memory, is worse than none.
#[test]
fn a_windows_program_hears_that_memory_is_short() {
    if !ready() { return; }
    let t = inside("win-memory", "/programs/facts with 2 67108864 /axiom/winrun /programs/memory.exe\necho code $?\n", &[("/programs/memory.exe", &Path::new(axiom_host::SOCKETS).with_file_name("memory.exe")), ("/programs/facts", Path::new(axiom_host::LIMITS))]);
    has(&t, &["300 MB set aside: yes\n4 MB of it: yes, and it can be written\n200 MB of it: no, not enough memory\n200 MB at once: no, not enough memory\nmore than there can be: no, not enough memory\na little less: no, not enough memory\n8 MB at once: yes, and it can be written\ngiven back\ncode 0\n"]);
}
/// What a service may have. The watcher itself has more.
#[test]
fn a_service_is_held_to_its_limits() {
    if !ready() || !tools() { return; }
    let own = |name: &str, does: &str, more: &str| (format!("/t/{name}.service"), format!("name = \"{name}\"\nsays = \"Test {name}\"\nrun = [\"/bin/busybox\", \"sh\", \"-c\", \"{does}\"]\nagain = \"never\"\n{more}").into_bytes());
    let tells = "echo $(ulimit -d) $(ulimit -Hd) $(ulimit -n) $(ulimit -Hn), of all $(ulimit -v)";
    let all = [
        own("plain", tells, ""), own("small", &format!("{tells}; ulimit -n 21; ulimit -d unlimited; busybox sh -c 'x=$(busybox cat /t/much)'; echo it gave $?"), "memory = \"20 MB\"\nfiles = 20\n"),
        own("large", tells, "memory = \"2 GB\"\nfiles = 4096\n"), own("many", "echo runs", "files = 4097\n"),
        ("/t/heavy.service".into(), b"name = \"heavy\"\nsays = \"Test heavy\"\nrun = \"/t/much-more size\"\nagain = \"never\"\nmemory = \"20 MB\"\n".to_vec()), ("/t/much-more".into(), with_much(axiom_host::LIMITS, 100 << 20)), ("/t/much".into(), vec![b'x'; 60_000_000]),
    ];
    let t = with_services("service-limits", "/axiom/services watch /t/plain.service /t/small.service /t/large.service /t/many.service /t/heavy.service &\nbusybox sleep 3\nservices log plain\nservices log small\nservices log large\nservices log heavy\nservices\nservices check /t/small.service\nservices check /t/large.service\n", &all, None);
    has(&t, &[" 524288 524288 1024 1024, of all unlimited\n", " 20480 20480 20 20, of all unlimited\n", " it gave 1\n", "out of memory", " 2097152 2097152 4096 4096, of all unlimited\n",
        "many.service line 5: \"files\" can't be more than 4096 yet.\n", "\nEach of its programs may use 20 MB of memory and have 20 files open.\n", "\nEach of its programs may use 2 GB of memory and have 4096 files open.\n"]);
    has(&t, &[" couldn't start: It needs more memory than the 20 MB that \"memory\" in its file allows, or the computer has too little left.\n"]);
    assert_eq!(t.matches("error setting limit").count(), 2, "{t}");
    assert!(!t.contains("was told yes to system call 160"), "{t}");
}
#[test]
fn a_pipe_doesnt_stop_the_watcher() {
    if !ready() || !tools() { return; }
    let odd = b"name = \"odd\"\nsays = \"Test odd\"\nrun = [\"/bin/busybox\", \"sh\", \"-c\", \"echo here; exec /t/serves stays\"]\n".to_vec();
    let script = "mkdir -p /var/log/services /var/lib/axiom /run/axiom\nfor f in /var/log/services/odd.log /var/lib/axiom/services /var/lib/axiom/services.new /run/axiom/ran /var/log/services.log; do busybox mkfifo $f; done\n/axiom/services watch /t/odd.service /t/once.service &\nbusybox sleep 1\nservices log odd\nservices off once\nservices stop odd\nservices\necho still here\n";
    // AXIOM's shell has no loops.
    let script = format!("busybox sh -c '{}'\n{}", script.split("/axiom/services watch").next().unwrap().trim_end().replace('\n', "; "), script.split_once("done\n").unwrap().1);
    let t = with_services("pipes", &script, &[("/t/odd.service".into(), odd), service("once", "ends 0", "at = \"start\"\n")], None);
    let c = close(&t);
    has(&c, &["odd has ended.", "\nodd ended 20", "\nonce off 20", "still here"]);
}

/// The person's own folder: used as the administrator's is, after it, and with what is remembered and said in their own folder too.
#[test]
fn a_person_has_services_too() {
    if !ready() || !tools() { return; }
    let state = "/home/.local/state/axiom/services";
    let say = |n: &str, c: &str| format!("echo [{n}\n{c}\necho {n} gave $?]\n");
    let mut script = format!("busybox ln -s /t/link.service {MINE}/link.service\nbusybox mkfifo {MINE}/pipe.service\n/axiom/services watch &\nbusybox sleep 1\n");
    script += &say("list", "services");
    script += &say("off", "services off mine");
    script += &say("modes", &format!("busybox stat -c '%n %a' {state} {state}/state"));
    script += &say("theirs", &format!("busybox cut -d ' ' -f 1,2 {state}/state"));
    script += &say("others", "busybox cut -d ' ' -f 1,2 /var/lib/axiom/services");
    script += &say("log", "services log mine");
    script += &say("logs", &format!("busybox stat -c '%n %a' {state}/mine.log\nls /var/log/services"));
    script += &say("link", &format!("services check {MINE}/link.service"));
    // What isn't theirs changes nothing in their file: it isn't even written again.
    script += &say("same", &format!("busybox stat -c %i {state}/state > /tmp/a\nservices off ours\nbusybox stat -c %i {state}/state > /tmp/b\nbusybox cmp /tmp/a /tmp/b"));
    script += "/t/serves stops 'services watch'\nbusybox sleep 1\n/axiom/services watch --own &\nbusybox sleep 1\n";
    script += &say("own", "services\nservices again mine");
    script += &format!("/t/serves stops 'services watch'\nbusybox sleep 1\nbusybox stat -c %i {state}/state > /tmp/c\n");
    script += &say("untouched", "busybox cmp /tmp/a /tmp/c");
    script += "/axiom/services watch &\nbusybox sleep 1\n";
    script += &say("back", "services");
    let t = with_services("person", &script, &[placed("ours", "stays", ""), placed("both", "stays", ""), theirs("mine", "looks", ""), theirs("both", "stays", ""), service("link", "stays", "")], None);
    let c = close(&t);
    let part = |n: &str| { let from = c.find(&format!("[{n}\n")).unwrap_or_else(|| panic!("{n} isn't there\n{t}")); let c = &c[from + n.len() + 2..]; c[..c.find(&format!("{n} gave ")).unwrap_or_else(|| panic!("{n} never ended\n{t}")) + n.len() + 7].to_string() };
    let is = |n: &str, want: &str| assert_eq!(part(n), want, "{t}");
    let list = part("list");
    for (n, whose) in [("mine", "yours"), ("ours", "the administrator's"), ("both", "the administrator's")] { assert!(list.lines().any(|l| l.starts_with(&format!("{n} on 20")) && l.ends_with(&format!(" {whose} Test {n}"))), "{n}\n{t}"); }
    has(&list, &[&format!("both.service in {MINE} isn't used: there is already a service called \"both\"."), &format!("link.service in {MINE} isn't used: it isn't an ordinary file."), &format!("pipe.service in {MINE} isn't used: it isn't an ordinary file.")]);
    is("off", "mine has ended.\noff gave 0");
    is("modes", &format!("{state} 700\n{state}/state 600\nmodes gave 0"));
    is("theirs", "mine off\ntheirs gave 0");
    is("others", "both -\nours -\nothers gave 0");
    has(&part("log"), &["started", "knows AXIOM_SERVICE=mine HOME=/home PATH=/bin:/usr/bin:/usr/local/bin USER=root XDG_RUNTIME_DIR=/run/user/0"]);
    is("logs", &format!("{state}/mine.log 600\nboth.log ours.log\nlogs gave 0"));
    is("link", "link.service can't be used: it isn't an ordinary file.\nlink gave 1");
    is("same", "ours has ended.\nsame gave 0");
    is("own", "Everything here runs as the administrator until AXIOM has accounts.\nThere are no services yet. To add one, type a line like this: services add \"at 03:30\" /home/backup.sh\nThis is a safe start: only AXIOM's own services run.\nThere is no service called \"mine\".\nown gave 1");
    is("untouched", "untouched gave 0");
    assert!(part("back").lines().any(|l| l.starts_with("mine off 20")), "{t}");
}

/// 256 for everybody together, those before first: a person's folder can't push out the administrator's.
#[test]
fn all_folders_share_the_256() {
    if !ready() || !tools() { return; }
    let script = "busybox sh -c 'cd /etc/axiom/services; for i in $(busybox seq 1 253); do echo x > a$i.service; done'\n/axiom/services watch &\nbusybox sleep 1\nservices | busybox grep -v 'is missing\\|a line like'\nservices add 'every 1h' busybox date\nls /home/.config/axiom/services\n";
    let t = with_services("many", script, &[placed("ours", "stays", ""), theirs("mine", "stays", ""), theirs("other", "stays", ""), theirs("third", "stays", ""), theirs("zz", "stays", "")], None);
    let c = close(&t);
    has(&c, &[&format!("2 files in {MINE} aren't used: AXIOM takes 256 services at most.\n"), "AXIOM takes 256 services at most, and there are that many. Remove one first.\n", "mine.service other.service third.service zz.service\n"]);
    assert!(["ours on 20", "mine on 20", "other on 20"].iter().all(|l| c.contains(&format!("\n{l}"))) && !c.contains("\nzz ") && !c.contains("\nthird "), "{t}");
}
/// A folder that can't be read isn't an empty one: what runs goes on. The other folders count as always, whoever they belong to.
#[test]
fn a_folder_that_cannot_be_read_stops_nobody() {
    if !ready() || !tools() { return; }
    let script = "/axiom/services watch &\nbusybox sleep 1\nbusybox mv /etc/axiom/services /etc/axiom/aside\nbusybox ln -s services /etc/axiom/services\nservices again mine\nservices add 'every 7d' busybox date\nservices\nbusybox rm /etc/axiom/services\nbusybox mv /etc/axiom/aside /etc/axiom/services\nservices again mine\necho [whole\nservices\necho ]\nbusybox mv /home/.config/axiom/services /home/.config/axiom/aside\nbusybox ln -s services /home/.config/axiom/services\nbusybox rm /etc/axiom/services/ours.service\nservices again mine\nbusybox sleep 1\necho [other\nservices\necho ]\n";
    let t = with_services("folder", script, &[placed("ours", "stays", ""), theirs("mine", "stays", "")], None);
    let c = close(&t);
    has(&c, &["mine runs.\n", "\nours on 20", "/etc/axiom/services can't be read ("]);
    has(&c, &["\nbusybox runs now.\n"]);
    let (whole, other) = c[c.find("[whole").unwrap()..].split_once("[other").unwrap();
    assert!(other.contains("\nmine on 20") && !other.contains("\nours ") && other.contains(&format!("{MINE} can't be read (")), "{t}");
    assert!(whole.contains("\nours on 20") && whole.contains("\nmine on 20") && !whole.contains("can't be read"), "{t}");
}
/// One line in Terminal puts in a job, and says what will happen.
#[test]
fn a_command_becomes_a_job() {
    if !ready() || !tools() { return; }
    let say = |n: &str, c: &str| format!("echo [{n}\n{c}\necho {n} gave $?]\n");
    let mut script = "cd /home\necho in the list > list.txt\n".to_string();
    script += &say("alone", "services add 'every 1h' busybox echo it ran");
    script += "/axiom/services watch &\nbusybox sleep 1\n";
    script += &say("log", "services log busybox");
    script += &say("add", "services add 'at 03:30' busybox cat 'a \"b\\' /home/list.txt");
    // It would run in another folder, where the same words mean something else.
    script += &say("here", "services add 'every 7d' busybox rm -r list.txt");
    script += &say("letters", "busybox sh -c '/axiom/services add \"every 7d\" busybox rm \"/home/caf$(printf \"\\351\")\"'");
    script += &say("dot", "services add 'every 7d' busybox cp -r . /tmp/x");
    script += &say("file", &format!("cat {MINE}/busybox-2.service\nbusybox stat -c %a {MINE}/busybox-2.service"));
    script += &say("list", "services");
    // A name that something is remembered of isn't given again: this one would begin turned off.
    script += &say("next", &format!("services off busybox-2\nrm {MINE}/busybox-2.service\nservices add 'at sun 03:30' ../bin/busybox true"));
    script += &say("check", &format!("services check {MINE}/busybox-3.service"));
    script += &say("nobody", "services add 'at 03:30' nobody-here");
    script += &say("no path", "services add 'at 03:30' ./nobody-here");
    script += &say("no program", "services add 'at 03:30' ./list.txt");
    script += &say("quotes", "services add 'at 03:30' 'busybox date'");
    script += &say("cron", "services add '*/15 * * * *' busybox date");
    script += &say("words", "services add at 03:30 busybox");
    script += &say("nothing", "services add 'at 03:30'");
    script += &say("left", &format!("ls {MINE}"));
    let t = with_services("add", &script, &[], None);
    let c = close(&t);
    let part = |n: &str| { let from = c.find(&format!("[{n}\n")).unwrap_or_else(|| panic!("{n} isn't there\n{t}")); let c = &c[from + n.len() + 2..]; c[..c.find(&format!("{n} gave ")).unwrap_or_else(|| panic!("{n} never ended\n{t}")) + n.len() + 7].to_string() };
    let is = |n: &str, want: &str| assert_eq!(part(n), want, "{t}");
    is("alone", &format!("busybox is in {MINE}/busybox.service.\nServices aren't running. It counts from their next start.\nTo turn it off, type \"services off busybox\". To remove it, delete that file.\nalone gave 0"));
    has(&part("log"), &["started\n", "it ran\n", "ended with 0\n"]);
    let add = part("add");
    assert!(add.starts_with(&format!("busybox-2 is in {MINE}/busybox-2.service.\nbusybox-2 runs next at 20")) && add.ends_with(" 03:30.\nTo turn it off, type \"services off busybox-2\". To remove it, delete that file.\nadd gave 0"), "{t}");
    is("here", "\"list.txt\" would be looked for in /, not in this folder. Write its whole path: /home/list.txt\nhere gave 1");
    is("letters", "The command has a letter in it that AXIOM can't read. Give the file another name first.\nletters gave 1");
    is("dot", "\".\" would be looked for in /, not in this folder. Write its whole path: /home\ndot gave 1");
    is("file", "name = \"busybox-2\"\nsays = \"/bin/busybox cat a \\\"b\\\\ /home/list.txt\"\nat = \"03:30\"\nagain = \"never\"\nrun = [\"/bin/busybox\", \"cat\", \"a \\\"b\\\\\", \"/home/list.txt\"]\n600\nfile gave 0");
    let list = part("list");
    for (n, end) in [("busybox", "yours /bin/busybox echo it ran"), ("busybox-2", " 03:30 yours /bin/busybox cat a \"b\\ /home/list.txt")] { assert!(list.lines().any(|l| l.starts_with(&format!("{n} waiting 20")) && l.contains(" - 20") && l.ends_with(end)), "{n}\n{t}"); }
    let next = part("next");
    assert!(next.contains(&format!("busybox-3 is in {MINE}/busybox-3.service.\nbusybox-3 runs next at 20")) && next.ends_with("next gave 0"), "{t}");
    assert!(part("check").starts_with("busybox-3.service is right.\nIt runs next at 20"), "{t}");
    is("nobody", "There is no program called \"nobody-here\".\nnobody gave 1");
    is("no path", "/home/nobody-here can't be started: There is no file with that name.\nno path gave 1");
    assert!(part("no program").starts_with("/home/list.txt can't be started: ") && part("no program").ends_with(" gave 1"), "{t}");
    is("quotes", "There is no program called \"busybox date\". Put quotes only around the time, not around the command.\nquotes gave 1");
    is("cron", "AXIOM doesn't take cron's fields. The nearest is \"every 15m\", counted from each start.\ncron gave 1");
    assert!(part("words").starts_with("\"at\" can't be used. It takes \"at 03:30\"") && part("nothing").starts_with("Use:\n"), "{t}");
    is("left", "busybox-3.service busybox.service\nleft gave 0");
}

/// A service that never stops printing must not take the room that a person's files need.
#[test]
fn logs_leave_room_for_files() {
    if !ready() || !tools() { return; }
    let data = save_disk("logs", 2048);
    // The administrator's and the person's share the eighth. When there is room again, the log says that something is missing.
    let script = "/axiom/services watch &\nbusybox sleep 5\nseq 1 20000 > /home/mine\nsync\necho synced $?\nbusybox du -k /var/log/services /home/.local/state/axiom/services\nservices stop loud\nservices stop mine\nservices log loud > /tmp/l\nrm /var/log/services/loud.log\nservices start loud\nservices log loud >> /tmp/l\nbusybox grep left /tmp/l | busybox cut -c 21-\nservices stop loud\nrm /var/log/services/loud.log /home/.local/state/axiom/services/mine.log\nservices start mine\nbusybox sleep 2\nservices start loud\nbusybox sleep 2\necho the other way round\nbusybox du -k /var/log/services /home/.local/state/axiom/services\n";
    let t = with_services("logs1", script, &[placed("loud", "chatters", ""), theirs("mine", "chatters", "")], Some(&data));
    has(&t, &["synced 0", "script finished with 0"]);
    assert!(!t.contains("save disk is full"), "{t}");
    // One piece of 64 KB fits, and not one of each, whoever comes first.
    for t in t.split_once("the other way round").map(|(a, b)| [a, b]).unwrap() {
        let kb = |f: &str| t.lines().find_map(|l| l.strip_suffix(f)?.trim().parse::<u64>().ok()).unwrap_or_else(|| panic!("{t}"));
        let both = kb("/var/log/services") + kb("/home/.local/state/axiom/services");
        assert!((60..=100).contains(&both), "{both}\n{t}");
    }
    assert!(t.lines().any(|l| l.strip_suffix(" lines were left out: there was no room for them.").is_some_and(|n| n.parse::<u64>().is_ok_and(|n| n > 100))), "{t}");
    let t = inside_with("logs2", "busybox tail -n 1 /home/mine\nls /home/.local/state/axiom/services\n", &[], Some(&data));
    has(&t, &["20000\n", "mine.log"]);
    let _ = fs::remove_file(data);
}
/// Every start of the desktop has a watcher now. Without a service it must leave nothing behind.
#[test]
fn without_services_nothing_is_written() {
    if !ready() || !tools() { return; }
    let t = with_services("none", "busybox find /var | busybox sort > /tmp/before\n/axiom/services watch --own &\nbusybox sleep 1\nservices\n/t/serves stops 'services watch'\nbusybox sleep 1\nservices\nbusybox find /var | busybox sort > /tmp/after\nbusybox cmp /tmp/before /tmp/after\necho the same $?\nbusybox find /run\n", &[], None);
    has(&t, &["There are no services yet.", "Services aren't running", "the same 0\n"]);
    assert!(!t.contains("/run/axiom/"), "{t}");
}

/// The folder for the person's own.
const MINE: &str = "/home/.config/axiom/services";
fn theirs(name: &str, does: &str, more: &str) -> (String, Vec<u8>) { (format!("{MINE}/{name}.service"), service(name, does, more).1) }
/// A service's file as the administrator puts it on the disk, for the tests with a desktop, where the kernel starts the watcher.
fn placed(name: &str, does: &str, more: &str) -> (String, Vec<u8>) { let (_, b) = service(name, does, more); (format!("/etc/axiom/services/{name}.service"), b) }
fn desk_serving(name: &str, data: &Path, more: &[(String, Vec<u8>)]) -> Desk {
    let serves = fs::read(axiom_host::SERVES).unwrap();
    let all: Vec<(&str, &[u8])> = more.iter().map(|(n, b)| (&n[..], &b[..])).chain([("/t/serves", &serves[..])]).collect();
    desk_with(name, data, &all)
}
/// With AXIOM's own shell: BusyBox's doesn't know how to turn AXIOM off.
const RUN_S: &str = "slash a x i o m slash s h e l l spc slash t slash s";

/// Killed from Terminal, the watcher is there again, with one copy of each service. What a person started goes on.
#[test]
fn the_watcher_comes_back() {
    if !ready() || !tools() { return; }
    let data = save_disk("back", 4096);
    let look = "/t/serves counts 'serves stays'\n/t/serves counts 'services watch'\n/t/serves counts 'busybox sleep 99'\n";
    let script = format!("busybox sleep 99 &\n(\necho before\n{look}/t/serves kills 'services watch'\nbusybox sleep 2\necho after\n{look}services\n) > /home/out\npoweroff\n").replace("(\n", "").replace(") > /home/out\n", "");
    // AXIOM's shell has no groups, so each line writes for itself.
    let script: String = script.lines().map(|l| if l.contains('&') || l == "poweroff" || l.starts_with("busybox sleep") { format!("{l}\n") } else { format!("{l} >> /home/out\n") }).collect();
    let mut d = desk_serving("back", &data, &[("/t/s".into(), script.into_bytes()), placed("one", "stays", ""), placed("two", "stays", "socket = \"/run/t/two\"\n"), placed("once", "ends 0", "at = \"start\"\n")]);
    d.r.ends = true;
    d.terminal(RUN_S);
    let log = d.log();
    assert!(!log.contains("services: given up"), "{log}");
    d.off("poweroff in Terminal");
    let t = inside_with("back2", "cat /home/out\necho one:\ncat /var/log/services/one.log\necho once:\ncat /var/log/services/once.log\n", &[], Some(&data));
    has(&t, &["before\n2\n1\n1\n", "after\n2\n1\n1\n"]);
    let c = close(&t);
    for l in ["one on 20", "two on 20", "once ended 20"] { assert!(c.contains(&format!("\n{l}")), "{l}\n{t}"); }
    // Turning off reached it, and it had time to end. What runs once at the start ran once.
    let (one, once) = t.split_once("one:\n").unwrap().1.split_once("once:\n").unwrap();
    // What the first watcher had collected in its last seconds went with it.
    assert!(one.trim_end().ends_with("ended by signal 15") && one.contains("started") && once.matches("started").count() == 1, "{t}");
    let _ = fs::remove_file(data);
}

/// Gate 1: put in with one command, AXIOM off at its time, on again: it has run, once, and its log says when.
#[test]
fn a_job_runs_after_a_night_off() {
    if !ready() || !tools() { return; }
    let (data, serves) = (save_disk("night", 1024), fs::read(axiom_host::SERVES).unwrap());
    let day = |name: &str, clock: &str| { let mut d = desk_starting(name, Some(&data), &[("/t/serves", &serves)], &["-rtc", &format!("base={clock}")]); d.appears(1); d };
    let ran = "[axiom] serves asked for unknown system call 998";
    let mut d = day("evening", "2026-12-28T22:00:00");
    d.terminal("s e r v i c e s spc a d d spc shift+apostrophe a t spc 0 3 shift+semicolon 3 0 shift+apostrophe spc slash t slash s e r v e s spc c a l l s spc 9 9 8");
    std::thread::sleep(Duration::from_millis(1500));
    d.menu(0);
    d.off("Off in the evening");
    let mut d = day("morning", "2026-12-29T09:00:00");
    d.said(ran, 1);
    d.menu(0);
    d.off("Off in the morning");
    let mut d = day("noon", "2026-12-29T12:00:00");
    std::thread::sleep(Duration::from_secs(3));
    assert!(!d.log().contains(ran), "it ran again\n{}", d.log());
    d.menu(0);
    d.off("Off at noon");
    let t = inside_with("night2", &format!("cat {MINE}/serves.service\ncat /home/.local/state/axiom/services/serves.log\n"), &[], Some(&data));
    has(&t, &["at = \"03:30\"\n"]);
    let log: Vec<&str> = t.lines().filter(|l| l.starts_with("2026-")).collect();
    assert!(log.len() == 2 && log.iter().all(|l| l.starts_with("2026-12-29 09:0")) && log[0].ends_with(" started") && log[1].ends_with(" ended with 0"), "{t}");
    let _ = fs::remove_file(data);
}
/// Nobody does anything: at half past three it runs.
/// The zone changes while AXIOM is on: a job runs when clocks there show its time, once, and its log stays in UTC.
#[test]
fn a_job_runs_by_the_clocks_here() {
    if !ready() || !tools() { return; }
    let (serves, job, p) = (fs::read(axiom_host::SERVES).unwrap(), service("tick", "calls 998", "at = \"17:31\"\n"), place("Europe/Athens", "2026-12-28T12:00:35"));
    let here: Vec<_> = [&serves, &job.1].iter().enumerate().map(|(i, b)| { let p = temp(&format!("here-{i}")); fs::write(&p, b).unwrap(); p }).collect();
    let script = format!("/axiom/services watch {0} &\nbusybox sleep 1\nservices\nbusybox ln -sf /usr/share/zoneinfo/Asia/Kolkata /etc/localtime\nservices check {0}\nservices\necho waits\nbusybox sleep 24\nservices log tick\nservices\n", job.0);
    let t = attempt_with(axiom_host::Net::Closed, "job-here", &script, &[("/t/serves", &here[0]), (&job.0, &here[1])], None, limit(), &p.each_ref().map(|s| s.as_str())).0;
    for p in here { let _ = fs::remove_file(p); }
    let (before, after) = t.split_once("\nwaits\n").unwrap();
    has(&close(before), &["\ntick waiting 2026-12-28 14:00 - 2026-12-28 17:31 the administrator's", "It runs next at 2026-12-28 17:31.\n", "\ntick waiting 2026-12-28 17:30 - 2026-12-28 17:31 the administrator's"]);
    has(&close(after), &["The times in this log are in UTC.\n2026-12-28 12:01:0", "\ntick waiting 2026-12-28 17:31 - 2026-12-29 17:31 the administrator's"]);
    assert_eq!(t.matches("asked for unknown system call 998").count(), 1, "{t}");
}
#[test]
fn a_job_runs_while_axiom_is_on() {
    if !ready() { return; }
    let (data, serves, job) = (save_disk("on", 1024), fs::read(axiom_host::SERVES).unwrap(), theirs("nightly", "calls 998", "at = \"03:30\"\n"));
    // Time enough to start before that, also without KVM.
    let before = if limit() > Duration::from_secs(120) { "03:25:00" } else { "03:29:20" };
    let mut d = desk_starting("on", Some(&data), &[("/t/serves", &serves), (&job.0, &job.1)], &["-rtc", &format!("base=2026-12-28T{before}")]);
    d.appears(1);
    d.r.end += Duration::from_secs(if before == "03:25:00" { 330 } else { 60 });
    std::thread::sleep(Duration::from_secs(3));
    let ran = "[axiom] serves asked for unknown system call 998";
    assert!(!d.log().contains(ran), "too early\n{}", d.log());
    d.said(ran, 1);
    d.menu(0);
    d.off("turning off");
    let t = inside_with("on2", "cat /home/.local/state/axiom/services/nightly.log\n", &[], Some(&data));
    assert!(t.contains("2026-12-28 03:30:0") && t.matches(" started").count() == 1, "{t}");
    let _ = fs::remove_file(data);
}
/// The power goes while a job runs, which may be the job's own doing. It had its turn: that is on the disk before it begins.
#[test]
fn a_job_that_takes_axiom_along_runs_once() {
    if !ready() { return; }
    let data = save_disk("along", 1024);
    let job = [placed("bad", "calls 999", "every = \"1h\"\n")];
    let calls = "[axiom] serves asked for unknown system call 999";
    let mut d = desk_serving("along", &data, &job);
    d.said(calls, 1);
    drop(d);
    let mut d = desk_serving("along", &data, &job);
    d.appears(1);
    std::thread::sleep(Duration::from_secs(3));
    assert!(!d.log().contains(calls), "{}", d.log());
    drop(d);
    let _ = fs::remove_file(data);
}

/// Nobody would ever let the watcher go on, and a stopped service hears nothing: either would keep AXIOM from turning off as it should.
#[test]
fn the_watcher_cannot_be_stopped() {
    if !ready() || !tools() { return; }
    let data = save_disk("held", 4096);
    let script = "busybox sh -c 'kill -STOP $(pidof serves); kill -STOP $(pidof services); kill -TSTP $(pidof services)'\nbusybox sleep 1\nbusybox sh -c '/t/limits limit $(pidof services) 7 0; /t/limits limit $(pidof serves) 7 1024' > /home/out\nservices >> /home/out\nbusybox sh -c 'grep State /proc/[0-9]*/status' >> /home/out\npoweroff\n";
    let mut d = desk_serving("held", &data, &[("/t/s".into(), script.into()), ("/t/limits".into(), fs::read(axiom_host::LIMITS).unwrap()), placed("one", "stays", "")]);
    d.r.ends = true;
    d.terminal(RUN_S);
    d.off("turning off with a stopped service");
    let t = inside_with("held2", "cat /home/out\necho one:\ncat /var/log/services/one.log\n", &[], Some(&data));
    // Nor can anybody take its files away.
    has(&t, &["limit: -1\nlimit: 0\n"]);
    let (list, one) = t.split_once("one:\n").unwrap();
    assert!(close(list).contains("\none on 20") && list.matches("T (stopped)").count() == 1, "{t}");
    assert!(one.contains("ended by signal 15") && !one.contains("signal 9"), "{t}");
    let _ = fs::remove_file(data);
}

/// A service that doesn't listen gets 10 seconds, and what is typed meanwhile does nothing.
#[test]
fn turning_off_waits_for_services() {
    if !ready() || !tools() { return; }
    let data = save_disk("wait", 4096);
    let mut d = desk_serving("wait", &data, &[placed("deaf", "deaf", ""), placed("polite", "stays", "")]);
    d.terminal("e c h o spc a shift+dot slash h o m e slash a");
    std::thread::sleep(Duration::from_millis(1500));
    d.menu(0);
    let start = Instant::now();
    d.keys("e c h o spc b shift+dot slash h o m e slash b ret");
    shows(&mut d, "The desktop", &["AXIOM is turning off. It waits for its services to finish."], &draw::UI);
    // Nor does a click: the menu stays closed.
    d.r.click(58, 776, 1);
    std::thread::sleep(Duration::from_millis(300));
    let p = d.r.picture();
    assert!(shown(&p, "Terminal", &draw::UI).is_some() && shown(&p, "Restart", &draw::UI).is_none(), "the menu opened");
    d.off("turning off with a service that doesn't end");
    let took = start.elapsed();
    // 14 seconds with KVM. Whoever starts the services again on the way out gets the full 15.
    assert!(took.as_secs_f32() > 9.5 && took < limit() * 28 / 100, "{took:?}");
    let t = inside_with("wait2", "ls /home\ncat /var/log/services/deaf.log\necho polite:\ncat /var/log/services/polite.log\n", &[], Some(&data));
    let words: Vec<&str> = t.split_whitespace().collect();
    assert!(words.contains(&"a") && !words.contains(&"b"), "{t}");
    let (deaf, polite) = t.split_once("polite:\n").unwrap();
    assert!(deaf.trim_end().ends_with("ended by signal 9") && deaf.matches("started").count() == 1 && polite.contains("ended by signal 15"), "{t}");
    let _ = fs::remove_file(data);
}

/// The watcher shares its memory with every service it starts until that is a program of its own, so it needs new pages just then. It gets them
/// when no other program does: all services would end with it, and turning off waits for it.
#[test]
fn services_outlast_a_program_that_takes_all_memory() {
    if !ready() { return; }
    let data = save_disk("hogs", 4096);
    let all: Vec<_> = std::iter::once(placed("hogs", "hogs", "memory = \"8 GB\"\nready = \"says-so\"\n")).chain((0..20).map(|n| placed(&format!("gone{n}"), "ends 1", "after = [\"hogs\"]\n"))).collect();
    let mut d = desk_serving("hogs", &data, &all);
    d.said("[axiom] serves asked for unknown system call 998", 1);
    std::thread::sleep(Duration::from_secs(6));
    d.menu(0);
    let t = d.off("turning off while all memory is in use");
    assert!(!t.contains("services: ended") && !t.contains("services: can't"), "{t}");
    let _ = fs::remove_file(data);
}
/// With 20 MB left the kernel can begin a program and not finish it. That is no program then, for whoever asked: neither the person at the menu nor the
/// kernel itself, which tries to bring the watcher back until there is memory again.
#[test]
fn a_program_that_finds_no_room_never_starts() {
    if !ready() { return; }
    let data = save_disk("starves", 4096);
    let mut d = desk_serving("starves", &data, &[("/t/s".into(), b"/t/serves starves 28\n".to_vec()), placed("one", "stays", "")]);
    d.r.end += Duration::from_secs(60);
    d.terminal(RUN_S);
    d.said("[axiom] serves asked for unknown system call 997", 1);
    d.menu(TERMINAL);
    shows(&mut d, "The desktop", &["There isn't enough free memory."], &draw::UI);
    d.said("[axiom] serves asked for unknown system call 996", 1);
    std::thread::sleep(Duration::from_secs(8));
    d.menu(0);
    let t = d.off("turning off after memory was short");
    assert!(t.contains("services: can't be started") && !t.contains("given up"), "{t}");
    let t = inside_with("starves2", "cat /var/log/services/one.log\n", &[], Some(&data));
    assert!(t.contains(" started\n") && t.contains(" ended by signal 15\n"), "{t}");
    let _ = fs::remove_file(data);
}
/// The watcher may use some of the kernel's own memory, so nobody may make it use much: here with as many files as count, each as long as one may be.
#[test]
fn the_watcher_stays_small() {
    if !ready() || !tools() { return; }
    let data = save_disk("small", 4096);
    let all: Vec<_> = (0..256).map(|n| { let (at, mut b) = placed(&format!("n{n:03}"), "stays", "on = \"no\"\n"); b.resize(65535, b'#'); b.push(b'\n'); (at, b) }).collect();
    let script = "services again > /home/again\nservices > /home/out\nbusybox sh -c 'grep VmRSS /proc/$(pidof services)/status' >> /home/out\npoweroff\n";
    let mut d = desk_serving("small", &data, &[all, vec![("/t/s".into(), script.into())]].concat());
    d.r.ends = true;
    d.terminal(RUN_S);
    d.off("turning off with many services");
    let t = inside_with("small2", "cat /home/out\n", &[], Some(&data));
    has(&close(&t), &["\nn000 off 20", "n255.service in /etc/axiom/services isn't used: the files of all services may have 1 MB together, and this one doesn't fit."]);
    let most: u64 = t.split("VmRSS:").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert!(most < 10 << 10, "{most} KB");
    let _ = fs::remove_file(data);
}
/// What services print is collected for 30 seconds, or until one of them printed 64 KB. All together may have 1 MB: here none has enough by itself.
#[test]
fn much_from_many_services_is_written_down_early() {
    if !ready() || !tools() { return; }
    let data = save_disk("many", 16384);
    let all: Vec<_> = (0..30).map(|n| placed(&format!("n{n:02}"), "fills 40", "")).collect();
    let script = "busybox sleep 6\nls /var/log/services > /home/out\npoweroff\n";
    let mut d = desk_serving("many", &data, &[all, vec![("/t/s".into(), script.into())]].concat());
    d.r.ends = true;
    d.terminal(RUN_S);
    d.off("turning off with much that was printed");
    let t = inside_with("many2", "cat /home/out\n", &[], Some(&data));
    assert!(t.matches(".log").count() >= 20, "{t}");
    let _ = fs::remove_file(data);
}
/// A watcher that can't run, and one that never ends: neither takes the desktop along, nor keeps AXIOM on.
#[test]
fn axiom_works_without_services() {
    if !ready() || !tools() { return; }
    let serves = fs::read(axiom_host::SERVES).unwrap();
    std::thread::scope(|s| for how in ["ends", "deaf", "can't"] { let serves = &serves; s.spawn(move || {
        let data = save_disk(how, 1024);
        // A program for another processor can't even be started. That is tried again too: memory may only have been short.
        let mut other = serves[..4096].to_vec();
        other[18] = 0xB7;
        let mut d = desk_with(how, &data, &[("/axiom/services", if how == "can't" { &other } else { serves }), ("/t/watch", how.as_bytes())]);
        if how != "deaf" { d.said("[axiom] services: given up after six ends in a minute", 1); }
        if how == "can't" { d.said("[axiom] services: can't be started", 6); }
        d.terminal("e c h o spc a shift+dot slash h o m e slash a");
        std::thread::sleep(Duration::from_millis(1500));
        d.menu(0);
        let start = Instant::now();
        d.off("turning off");
        let took = start.elapsed().as_secs_f32();
        // 5 and 20 seconds with KVM.
        let most = limit().as_secs_f32() * if how == "deaf" { 0.4 } else { 0.1 };
        assert!(took < most && (how != "deaf" || took > 14.0), "{how}: {took}");
        has(&inside_with(&format!("{how}2"), "cat /home/a\n", &[], Some(&data)), &["\na\n"]);
        let _ = fs::remove_file(data);
    }); });
}

#[test]
fn one_given_up_is_told() {
    if !ready() { return; }
    let data = save_disk("told", 1024);
    let mut d = desk_serving("told", &data, &[("/axiom/services.d/sample.service".into(), b"name = \"sample\"\nsays = \"a\"\nrun = \"/t/serves ends 1\"\nif-off = \"No samples are taken.\"\n".to_vec())]);
    // It is tried for 31 seconds.
    d.r.end += Duration::from_secs(60);
    std::thread::sleep(Duration::from_secs(30));
    shows(&mut d, "The desktop", &["Sample stopped working and couldn't be started again.", "No samples are taken."], &draw::UI);
    shows(&mut d, "The desktop", &["Sample stopped working"], &draw::UI);
    let _ = fs::remove_file(data);
}

#[test]
fn a_safe_start_has_only_axioms_own_services() {
    if !ready() || !tools() { return; }
    let data = save_disk("own", 1024);
    let serves = fs::read(axiom_host::SERVES).unwrap();
    let (own, mine) = (b"name = \"own\"\nsays = \"a\"\nrun = \"/t/serves stays\"\nif-off = \"a\"\n", placed("mine", "stays", ""));
    let mut d = desk_starting("own", Some(&data), &[("/axiom/services.d/own.service", own), (&mine.0, &mine.1), ("/t/serves", &serves), ("/t/s", b"services > /home/out\nservices add 'at 03:30' busybox date >> /home/out\npoweroff\n")], &["-no-reboot", "-rtc", "base=2020-01-01T00:00:00"]);
    d.hold_shift();
    d.appears(1);
    d.r.ends = true;
    d.terminal(RUN_S);
    d.off("poweroff in Terminal");
    let t = close(&inside_with("own2", "cat /home/out\n", &[], Some(&data)));
    assert!(t.contains("\nown on 20") && t.contains(" AXIOM's a\n") && t.contains("\nThis is a safe start: only AXIOM's own services run.\n") && t.contains("\nThe clock isn't set, so nothing runs at a time of the day yet.\n") && t.contains("busybox.service.\nThis is a safe start. It counts from the next ordinary start.\n") && !t.contains("mine"), "{t}");
    let _ = fs::remove_file(data);
}

/// What a service writes on its way out may be too much for the save disk. AXIOM then stays on and says so, with its services, as it does before.
#[test]
fn the_last_save_is_not_lost_in_silence() {
    if !ready() || !tools() { return; }
    let data = save_disk("last", 1024);
    let mut d = desk_serving("last", &data, &[placed("writer", "lastword /home/large 3000", "")]);
    std::thread::sleep(Duration::from_millis(1000));
    d.menu(0);
    d.said("the save disk is full", 1);
    std::thread::sleep(Duration::from_millis(2000));
    assert!(d.c.try_wait().unwrap().is_none(), "it turned off without a word\n{}", d.log());
    // It can be used again: Terminal opens and takes keys.
    d.r.stays();
    d.terminal("r m spc slash h o m e slash l a r g e");
    std::thread::sleep(Duration::from_millis(500));
    d.r.ends = true;
    d.terminal("p o w e r o f f");
    d.off("turning off the second time");
    let _ = fs::remove_file(data);
}

/// The first service nobody wrote for AXIOM: this computer's own message bus, unchanged. AXIOM holds its socket.
#[test]
fn dbus_runs_as_a_service() {
    if !ready() || !tools() { return; }
    let [bus, send, conf] = ["/usr/bin/dbus-daemon", "/usr/bin/dbus-send", "/usr/share/dbus-1/session.conf"].map(Path::new);
    if ![bus, send, conf].iter().all(|p| p.exists()) { return skip("This computer has no dbus-daemon and dbus-send"); }
    let file = temp("bus.service");
    fs::write(&file, "name = \"bus\"\nsays = \"Lets programs talk to each other\"\nrun = [\"/usr/bin/dbus-daemon\", \"--session\", \"--address=systemd:\", \"--nofork\", \"--nopidfile\"]\nsocket = \"/run/t/bus\"\n").unwrap();
    let ask = "dbus-send --bus=unix:path=/run/t/bus --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus";
    let script = format!("/axiom/services watch /t/bus.service &\nbusybox sleep 1\n{ask}.ListNames\necho first gave $?\nservices again bus\n{ask}.GetConnectionUnixProcessID string:org.freedesktop.DBus\necho second gave $?\nservices\nservices stop bus\nservices log bus\n");
    let t = inside("dbus", &script, &[("/usr/bin/dbus-daemon", bus), ("/usr/bin/dbus-send", send), ("/usr/share/dbus-1/session.conf", conf), ("/t/bus.service", &file)]);
    let _ = fs::remove_file(file);
    has(&t, &["string \"org.freedesktop.DBus\"", "string \":1.0\"", "first gave 0", "bus runs.", "uint32 ", "second gave 0", "bus has ended.", "ended with 0"]);
    assert!(close(&t).contains("\nbus on 20") && !t.contains("starts again"), "{t}");
}

/// What was sent to the sound card, as QEMU wrote it down: frames of two, 48,000 in a second. Times when nothing was sent aren't in there.
fn heard(wav: &Path) -> Vec<[i16; 2]> {
    let b = fs::read(wav).unwrap();
    let _ = fs::remove_file(wav);
    assert!(b.len() >= 44 && &b[..4] == b"RIFF" && b[22] == 2 && b[24..28] == 48000u32.to_le_bytes() && b[34] == 16, "not the file QEMU was asked for: {} bytes", b.len());
    b[44..].chunks_exact(4).map(|f| [i16::from_le_bytes([f[0], f[1]]), i16::from_le_bytes([f[2], f[3]])]).collect()
}
fn wav(name: &str) -> (PathBuf, [String; 4]) { let p = temp(&format!("{name}.wav")); let to = axiom_host::sound(&format!("wav,path={},out.frequency=48000", axiom_host::plain(&p))); (p, to) }
fn loud() -> bool { let ok = axiom_host::has_sound(); if !ok { skip("This QEMU has no sound card that AXIOM knows"); } ok }
/// Without the silence before and after.
fn sounding(s: &[[i16; 2]]) -> &[[i16; 2]] { let on = |f: &[i16; 2]| f[0].unsigned_abs() > 50; match (s.iter().position(on), s.iter().rposition(on)) { (Some(a), Some(b)) => &s[a..=b], _ => &[] } }
/// The sounds with at least 5 ms of silence between them.
fn stretches(s: &[[i16; 2]]) -> Vec<&[[i16; 2]]> {
    let (mut all, mut from, mut quiet) = (Vec::new(), None, 0);
    for (i, f) in s.iter().enumerate() {
        if f[0] != 0 { from.get_or_insert(i); quiet = 0; } else { quiet += 1; if quiet == 240 && let Some(a) = from.take() { all.push(&s[a..i + 1 - 240]); } }
    }
    if let Some(a) = from { all.push(&s[a..s.len() - quiet]); }
    all
}
/// How often it goes from below to above in a second.
fn hertz(s: &[[i16; 2]]) -> f64 { s.windows(2).filter(|w| w[0][0] < 0 && w[1][0] >= 0).count() as f64 * 48000.0 / s.len().max(1) as f64 }

/// The kernel by itself plays one tone, by the way that everything else takes later, on this card.
fn tone(name: &str, card: &[String]) -> (String, u64) {
    let (disk, out) = (temp(&format!("{name}.img")), temp(&format!("{name}.txt")));
    axiom_host::make_disk(&disk, &[]).unwrap();
    let c = axiom_host::computer(&disk).unwrap().args(["-display", "none", "-monitor", "none", "-no-reboot", "-fw_cfg", "name=opt/axiom/tone,string=1"]).args(card)
        .arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    finish(c, "a tone", limit(), &out);
    let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
    for f in [disk, out] { let _ = fs::remove_file(f); }
    let took = t.split("[axiom] tone: played in ").nth(1).and_then(|r| r.split(' ').next()?.parse().ok()).unwrap_or_else(|| panic!("{t}"));
    (t, took)
}
#[test]
fn a_tone_reaches_the_speaker() {
    if !ready() || !loud() { return; }
    let (file, card) = wav("tone");
    let (t, took) = tone("tone", &card);
    assert!((950..1300).contains(&took), "{t}");
    let all = heard(&file);
    let s = sounding(&all);
    assert!((47000..=48100).contains(&s.len()), "{} frames of sound among {}\n{t}", s.len(), all.len());
    assert!((hertz(s) - 440.0).abs() < 9.0, "{} Hz\n{t}", hertz(s));
    assert!(s.iter().all(|f| f[0] == f[1]) && (7000..=9000).contains(&s.iter().map(|f| f[0]).max().unwrap()), "{t}");
}
/// No card, one that takes everything and never plays it, and one that plays: a program's sound takes a second with each.
#[test]
fn without_a_card_sound_takes_as_long() {
    if !ready() || !loud() { return; }
    let (none, took) = tone("mute", &[]);
    has(&none, &["[axiom] no sound card\n", "[axiom] sound: 100 pieces"]);
    assert!((900..1300).contains(&took), "{none}");
    // It looks after its sound once in 30 seconds.
    let (deaf, took) = tone("deaf", &axiom_host::sound("none,timer-period=30000000"));
    has(&deaf, &["[axiom] the sound card stopped playing: sound goes on without it, unheard, until it plays again\n"]);
    assert!((900..2000).contains(&took), "{deaf}");
}
/// One that stands still for a second and a half every time is used again when it goes on. And when all of AXIOM stands still, as when a laptop sleeps, the card isn't to blame.
#[test]
fn sound_comes_back() {
    if !ready() || !loud() { return; }
    on_time(|| {
    let t = with_card("slow-card", "beep 440 4000\necho done $?\n", &axiom_host::sound("none,timer-period=1500000"), &[]);
    has(&t, &["[axiom] the sound card stopped playing", "[axiom] the sound card plays again\n", "done 0\n"]);
    let (disk, sc, out, (file, card)) = (temp("asleep.img"), temp("asleep.sh"), temp("asleep.txt"), wav("asleep"));
    axiom_host::make_disk(&disk, &[]).unwrap();
    fs::write(&sc, "echo it begins\nbeep 440 1000\nbeep 880 500\necho done $?\n").unwrap();
    let mut c = axiom_host::scripted(&disk, &sc, None).unwrap();
    let c = c.args(card).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
    let said = || String::from_utf8_lossy(&fs::read(&out).unwrap_or_default()).replace('\r', "");
    let t = Instant::now();
    while !said().contains("\nit begins\n") { assert!(t.elapsed() < limit(), "{}", said()); std::thread::sleep(Duration::from_millis(5)); }
    std::thread::sleep(Duration::from_millis(300));
    for (what, ms) in [("-STOP", 1500), ("-CONT", 0)] { assert!(Command::new("kill").arg(what).arg(c.id().to_string()).status().unwrap().success()); std::thread::sleep(Duration::from_millis(ms)); }
    finish(c, "asleep", limit(), &out);
    let t = said();
    for f in [disk, sc, out] { let _ = fs::remove_file(f); }
    has(&t, &["\ndone 0\n"]);
    assert!(!t.contains("stopped playing"), "{t}");
    let s = heard(&file);
    let s = sounding(&s);
    assert!(s.len() > 60_000 && (hertz(&s[s.len() - 16_000..]) - 880.0).abs() < 20.0, "{} heard\n{t}", s.len());
    });
}
/// For tests of exact times. When this computer is busy itself, AXIOM comes late, but not every time: what is wrong is wrong three times.
fn on_time(test: impl Fn()) {
    use std::io::Write;
    for n in 2..4 {
        let Err(why) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&test)) else { return };
        if SURE.get() { std::panic::resume_unwind(why); }
        // Not with `eprintln`, which only shows when a test fails in the end.
        let text = why.downcast_ref::<String>().map(|s| s.lines().next().unwrap_or("")).unwrap_or("?");
        let _ = writeln!(std::io::stderr(), "TRY {n}: {}: {text}", std::thread::current().name().unwrap_or("?"));
    }
    test();
}
thread_local! { static SURE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// What isn't a matter of time gets no second try, or something that goes wrong only now and then would pass.
fn surely(check: impl FnOnce()) { SURE.set(true); check(); SURE.set(false); }
/// How much of one tone is in there: about its height when it is there alone.
fn level(s: &[[i16; 2]], hz: f64) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for (i, f) in s.iter().enumerate() { let (y, x) = (i as f64 * hz * std::f64::consts::TAU / 48000.0).sin_cos(); a += f[0] as f64 * x; b += f[0] as f64 * y; }
    (a * a + b * b).sqrt() * 2.0 / s.len().max(1) as f64
}
fn with_card(name: &str, script: &str, card: &[String], extra: &[(&str, &Path)]) -> String {
    let more: Vec<&str> = card.iter().map(|s| &s[..]).collect();
    let (t, done) = attempt_with(axiom_host::Net::Closed, name, script, extra, None, limit(), &more);
    assert!(done, "AXIOM didn't finish: {name}\n{t}");
    t
}
#[test]
fn two_beeps_one_after_the_other() {
    if !ready() || !loud() { return; }
    on_time(|| {
    let (file, card) = wav("beeps");
    let t = with_card("beeps", "beep 440 500\necho first $?\nbeep 880 500\necho second $?\n", &card, &[]);
    has(&t, &["first 0\n", "second 0\n"]);
    let all = heard(&file);
    let s = sounding(&all);
    assert!((47000..=60000).contains(&s.len()), "{} frames\n{t}", s.len());
    let (a, b) = (hertz(&s[2000..22000]), hertz(&s[s.len() - 22000..s.len() - 2000]));
    assert!((a - 440.0).abs() < 9.0 && (b - 880.0).abs() < 18.0, "{a} Hz, then {b}\n{t}");
    // Whole to the end, and without a crack at either end.
    assert!(s.windows(2).all(|w| w[0][0].abs_diff(w[1][0]) < 1200), "{t}");
    });
}
#[test]
fn two_programs_are_heard_at_once() {
    if !ready() || !loud() { return; }
    let (file, card) = wav("both");
    let t = with_card("both", "beep 1000 1500 &\nbeep 440 700\necho done $?\nbusybox sleep 1\n", &card, &[]);
    has(&t, &["done 0\n"]);
    let all = heard(&file);
    let s = sounding(&all);
    // 440 is there for less than half of it, somewhere in the first part.
    let best = s.chunks_exact(9600).map(|c| (level(c, 440.0).min(level(c, 1000.0)), level(c, 700.0))).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    assert!(best.0 > 5000.0 && best.1 < best.0 / 20.0, "both at {}, 700 Hz at {}\n{t}", best.0, best.1);
    assert!(level(&s[s.len() - 9600..], 440.0) < 100.0, "{t}");
}
/// The numbers in the kernel's last words about sound: pieces, how often it ran dry, and the longest time between two looks in ms.
fn sound_words(t: &str) -> [u64; 3] {
    let l = t.lines().find_map(|l| l.strip_prefix("[axiom] sound: ").filter(|l| l.contains(" pieces"))).unwrap_or_else(|| panic!("nothing about sound\n{t}"));
    let n: Vec<u64> = l.split(|c: char| !c.is_ascii_digit()).filter_map(|w| w.parse().ok()).collect();
    n.try_into().unwrap()
}
/// Twenty programs that never rest: a round of them takes longer than what the card has.
#[test]
fn sound_goes_on_beside_busy_programs() {
    if !ready() || !loud() { return; }
    let busy = "busybox yes > /dev/null &\n".repeat(20);
    let t = with_card("busy-sound", &format!("{busy}beep 440 3000\necho done $?\n"), &axiom_host::sound("none"), &[]);
    has(&t, &["done 0\n"]);
    let [pieces, dry, _] = sound_words(&t);
    // Three seconds, and silence before the program came back. This computer may be busy as well.
    assert!((295..=400).contains(&pieces) && dry <= 10, "{t}");
}
/// Saving is one long piece of work, in which no program gets a turn: a large file, and a disk that takes 5 MB in a second.
#[test]
fn sound_goes_on_while_saving() {
    if !ready() || !loud() { return; }
    for (name, mb, slow) in [("large", 200, ""), ("slow", 8, ",throttling.bps-write=5000000")] {
        let (data, disk, sc, out) = (save_disk(&format!("sound-{name}"), 600 << 10), temp(&format!("{name}.img")), temp(&format!("{name}.sh")), temp(&format!("{name}.txt")));
        axiom_host::make_disk(&disk, &[]).unwrap();
        // It grows where nothing is saved, before there is sound: that takes long by itself.
        fs::write(&sc, format!("busybox dd if=/dev/zero of=/tmp/big bs=1M count={mb}\nbeep 440 4000 &\nbusybox sleep 0.3\nbusybox mv /tmp/big /home/big\nbusybox sync\necho kept $?\n")).unwrap();
        let plain = axiom_host::scripted(&disk, &sc, Some(&data)).unwrap();
        let args = plain.get_args().map(|a| { let a = a.to_str().unwrap(); if a.contains("werror=report") { format!("{a}{slow}") } else { a.into() } });
        let c = Command::new(plain.get_program()).args(args).args(axiom_host::sound("none")).arg("-serial").arg(format!("file:{}", out.display())).stdin(Stdio::null()).spawn().unwrap();
        finish(c, name, limit(), &out);
        let t = String::from_utf8_lossy(&fs::read(&out).unwrap()).replace('\r', "");
        for f in [data, disk, sc, out] { let _ = fs::remove_file(f); }
        has(&t, &["\nkept 0\n"]);
        let [_, dry, longest] = sound_words(&t);
        println!("{name}: {longest} ms, dry {dry}");
        // While this computer writes much itself, QEMU may stand still with everything in it. Then the card doesn't run dry either.
        assert!(longest < 60 || dry == 0, "{name}: {t}");
    }
}
/// The whole of `/dev/dsp`, as programs use it. Runs inside AXIOM.
#[test]
#[ignore = "runs inside AXIOM"]
fn the_sound_device() {
    if !Path::new("/axiom/winrun").exists() { return; }
    unsafe extern "C" { fn syscall(n: i64, ...) -> i64; }
    macro_rules! ask { ($($a:expr),*) => {{ let r = unsafe { syscall($($a as u64 as i64),*) }; if r < 0 { -(std::io::Error::last_os_error().raw_os_error().unwrap() as i64) } else { r } }} }
    const KERNEL: u64 = 0xFFFF_FFFF_8000_0000;
    let open = |flags: u64| ask!(2, c"/dev/dsp".as_ptr(), flags);
    let set = |fd: i64, req: u64, v: i32| { let mut v = v; let r = ask!(16, fd, req, &mut v as *mut i32); if r < 0 { r } else { v as i64 } };
    let space = |fd: i64| { let mut v = [0i32; 4]; assert_eq!(ask!(16, fd, 0x8010500Cu64, v.as_mut_ptr()), 0); v };
    // Without waiting, so that it fills up.
    let fd = open(0o4001);
    assert!(fd >= 0, "{fd}");
    let meta = fs::metadata("/dev/dsp").unwrap();
    use std::os::unix::fs::MetadataExt;
    assert_eq!((meta.mode(), meta.rdev()), (0o020666, 0xE03));
    // As it starts: 8000 bytes a second.
    assert_eq!(space(fd), [15, 15, 256, 3840]);
    assert_eq!((set(fd, 0xC0045004, 0), set(fd, 0x8004500B, 0), set(fd, 0x80045017, 7)), (256, 0x18, 0));
    assert_eq!([(0xC0045002u64, 1), (0xC0045002, 1_000_000), (0xC0045002, 44100), (0xC0045005, 0), (0xC0045005, 99), (0xC0045005, 8), (0xC0045005, 16), (0xC0045006, 9), (0xC0045006, 1), (0xC0045003, 1), (0xC004500A, 0x7FFF_0008)].map(|(r, v)| set(fd, r, v)),
        [4000, 192_000, 44100, 8, 16, 8, 16, 2, 1, 1, 0x7FFF_0008]);
    let b = vec![0u8; 1 << 20];
    let whole = ask!(1, fd, b.as_ptr(), b.len());
    // Half a second, and what was played meanwhile.
    assert!((88200..120_000).contains(&whole), "{whole}");
    assert_eq!(ask!(1, fd, b.as_ptr(), 4096), -11);
    let left = set(fd, 0x80045017, 0);
    assert!((70_000..=100_000).contains(&left), "{left} not heard yet");
    // poll: nothing now, and soon room.
    let mut p = [fd as u64 & 0xFFFF_FFFF | 5 << 32];
    assert_eq!((ask!(7, p.as_mut_ptr(), 1, 0), ask!(7, p.as_mut_ptr(), 1, 2000), p[0] >> 48), (0, 1, 4));
    // epoll by edges: each time there is room again it says so once.
    let (e, ev) = (ask!(291, 0), [0x8000_0004u32, 7, 0]);
    assert_eq!(ask!(233, e, 1, fd, ev.as_ptr()), 0);
    for _ in 0..3 {
        while ask!(1, fd, b.as_ptr(), 65536) > 0 {}
        let mut got = [0u32; 3];
        assert_eq!((ask!(232, e, got.as_mut_ptr(), 1, 2000), got[0]), (1, 4));
    }
    assert_eq!((ask!(16, fd, 0x5000, 0), set(fd, 0x80045017, 0) < 15_000), (0, true));
    // Emptying it makes room, which nobody who waits for a change would hear of otherwise.
    for _ in 0..5 {
        while ask!(1, fd, b.as_ptr(), 65536) > 0 {}
        let mut got = [0u32; 3];
        while ask!(232, e, got.as_mut_ptr(), 1, 0) == 1 {}
        while ask!(1, fd, b.as_ptr(), 65536) > 0 {}
        assert_eq!((ask!(16, fd, 0x5000, 0), ask!(232, e, got.as_mut_ptr(), 1, 1000), got[0]), (0, 1, 4));
    }
    // Waiting: a second and a half of sound takes its time to be taken, and `sync` the rest.
    assert_eq!(ask!(72, fd, 4, 1), 0);
    let t = Instant::now();
    assert_eq!(ask!(1, fd, b.as_ptr(), 264_600), 264_600);
    let written = t.elapsed().as_millis();
    assert_eq!(ask!(16, fd, 0x5001, 0), 0);
    let all = t.elapsed().as_millis();
    assert!((800..1400).contains(&written) && (1450..2000).contains(&all), "{written} ms, {all} ms");
    assert_eq!((set(fd, 0x80045017, 9), ask!(16, fd, 0x5001, 0), t.elapsed().as_millis() - all < 200), (0, 0, true));
    // What ALSA asks: four blocks of 1024 bytes and no more, how far the card has got, and that it plays by itself.
    let small = open(0o4001);
    for (r, v) in [(0xC0045002u64, 48000), (0xC0045005, 16), (0xC0045006, 2), (0xC004500A, 4 << 16 | 10)] { assert_eq!(set(small, r, v), v as i64); }
    let place = || { let mut v = [0i32, 0, 0, 77]; assert_eq!((ask!(16, small, 0x800C5012u64, v.as_mut_ptr()), v[3]), (0, 77)); [v[0], v[1], v[2]] };
    assert_eq!((space(small), place()), ([4, 4, 1024, 4096], [0; 3]));
    assert_eq!((ask!(1, small, b.as_ptr(), 4096), space(small)[0] < 4), (4096, true));
    assert_eq!(ask!(16, small, 0x5001, 0), 0);
    // Never all blocks at once: that would look as if nothing had moved.
    assert_eq!((place(), place(), place(), space(small)), ([3072, 3, 3072], [4096, 1, 0], [4096, 0, 0], [4, 4, 1024, 4096]));
    assert_eq!((ask!(1, small, b.as_ptr(), 1 << 20) <= 4100, ask!(16, small, 0x5000, 0), place()), (true, 0, [0; 3]));
    // With this ALSA starts, and stops: what waits is dropped then.
    for (n, left) in [(2, true), (0, false)] { ask!(1, small, b.as_ptr(), 1 << 20); assert_eq!((set(small, 0x40045010, n), space(small)[0] < 4), (n as i64, left)); }
    assert_eq!((set(small, 0x40045010, 0), set(small, 0x80045010, 0), set(small, 0x8004500F, 0), ask!(3, small)), (0, 2, 0x1001, 0));
    // Two that change nothing here, or only that it doesn't wait any more.
    let quick = open(1);
    assert_eq!((ask!(16, quick, 0x5008, 0), ask!(16, quick, 0x500E, 0)), (0, 0));
    while ask!(1, quick, b.as_ptr(), 4096) > 0 {}
    assert_eq!((ask!(1, quick, b.as_ptr(), 4096), ask!(16, quick, 0x5000, 0), ask!(3, quick)), (-11, 0, 0));
    // It can't be read, and has no recording.
    let mut one = [0u8; 4];
    assert_eq!((ask!(0, fd, one.as_mut_ptr(), 4), open(0)), (-9, -19));
    let both = open(2);
    assert_eq!((ask!(0, both, one.as_mut_ptr(), 4), ask!(3, both)), (-22, 0));
    // Nothing of the kernel's, and no more than there is.
    for r in [0xC0045002u64, 0xC0045003, 0xC0045004, 0xC0045005, 0xC0045006, 0xC004500A, 0x8010500C, 0x80045017, 0x8004500B, 0x800C5012, 0x80045010, 0x40045010, 0x8004500F] { assert_eq!((ask!(16, fd, r, KERNEL), ask!(16, fd, r, 1u64 << 60)), (-14, -14), "{r:x}"); }
    assert_eq!((ask!(1, fd, KERNEL, 4096), ask!(1, fd, b.as_ptr(), 1u64 << 40), ask!(16, fd, 0x5099, 0)), (-14, -14, -22));
    // What couldn't be answered didn't change anything, also where the question can be read.
    let only_read = ask!(9, 0, 4096, 1, 0x22, -1i64, 0);
    assert_eq!((ask!(16, fd, 0xC0045002u64, only_read), set(fd, 0xC0045005, 0)), (-14, 16));
    assert_eq!(ask!(16, fd, 0x5000, 0), 0);
    assert!(space(fd)[1] * space(fd)[2] > 80_000, "{:?}", space(fd));
    // Another thread takes the memory away while this one waits for room.
    let at = ask!(9, 0, 4 << 20, 3, 0x22, -1i64, 0);
    std::thread::scope(|s| {
        s.spawn(|| { std::thread::sleep(Duration::from_millis(200)); assert_eq!(ask!(11, at, 4 << 20), 0); });
        let n = ask!(1, fd, at, 4 << 20);
        assert!((80_000..300_000).contains(&n), "{n}");
    });
    assert_eq!(ask!(16, fd, 0x5000, 0), 0);
    // Eight at once, also when some were closed but are still heard. Then all of them again.
    let mut more: Vec<i64> = (0..8).map(|_| open(1)).collect();
    assert_eq!(more.pop(), Some(-16));
    assert!(more.iter().all(|f| *f >= 0), "{more:?}");
    for f in &more { ask!(1, *f, b.as_ptr(), 2000); assert_eq!(ask!(3, *f), 0); }
    // A quarter of a second each. Some of it was played by now.
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(open(1), -16);
    std::thread::sleep(Duration::from_millis(600));
    let f = open(1);
    assert!(f >= 0, "{f}");
    // All programs together have 32. Each of these has 8 and waits to be ended.
    let kids: Vec<i64> = (0..5).map(|_| { let p = ask!(57); if p == 0 { for _ in 0..8 { open(1); } loop { ask!(35, [5u64, 0].as_ptr(), 0); } } p }).collect();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(open(1), -16);
    for k in kids { assert_eq!((ask!(62, k, 9), ask!(61, k, 0, 0, 0)), (0, k)); }
    std::thread::sleep(Duration::from_millis(100));
    let f = open(1);
    assert!(f >= 0, "{f}");
    // A child writes to the same voice, and is stopped, goes on and is ended while it waits.
    let p = ask!(57);
    if p == 0 { loop { ask!(1, f, b.as_ptr(), 1 << 20); } }
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(ask!(62, p, 19), 0);
    std::thread::sleep(Duration::from_millis(900));
    // Stopped, it wrote nothing more.
    assert_eq!(set(f, 0x80045017, 0), 0);
    assert_eq!(ask!(62, p, 18), 0);
    std::thread::sleep(Duration::from_millis(200));
    assert!(set(f, 0x80045017, 0) > 3000);
    assert_eq!((ask!(62, p, 9), ask!(61, p, 0, 0, 0)), (0, p));
    println!("the sound device is as it should be");
}
#[test]
fn programs_use_the_sound_device() {
    if !ready() || !loud() { return; }
    let me = std::env::current_exe().unwrap();
    let script = "/programs/me --ignored --exact the_sound_device --nocapture\necho gave $?\n";
    // On a card, without one, and with one that stops at once.
    std::thread::scope(|s| { for (name, card) in [("dsp", axiom_host::sound("none").to_vec()), ("dsp-none", vec![]), ("dsp-deaf", axiom_host::sound("none,timer-period=30000000").to_vec())] {
        let me = &me;
        s.spawn(move || has(&with_card(name, script, &card, &[("/programs/me", me)]), &["the sound device is as it should be\n", "gave 0\n"]));
    } });
}
#[test]
fn beep_says_what_is_wrong() {
    if !ready() { return; }
    let t = inside("beep", "beep 5\necho a $?\nbeep 440 0\necho b $?\nbeep la\necho c $?\nbeep 1 2 3\necho d $?\nbeep 440 300\necho e $?\n", &[]);
    has(&t, &["beep plays tones from 20 to 20000 hertz, for 1 to 60000 milliseconds. Example: beep 440 500\na 2\n", "\nb 2\n", "\nc 2\n", "\nd 2\n", "\ne 0\n"]);
}
/// A way to be heard whose server isn't there may not keep AXIOM from starting.
#[test]
fn only_a_way_that_works_is_used() {
    if !ready() || !loud() { return; }
    assert!(axiom_host::starts_with("none"));
    assert!(!axiom_host::starts_with("pa,server=/nowhere/at/all") && !axiom_host::starts_with("telegraph"));
}
/// What one program copies, another can paste, and what is refused leaves the clipboard as it was.
#[test]
fn one_clipboard_for_all_programs() {
    if !ready() || !tools() { return; }
    let much = |n: usize| format!("busybox head -c {n} /dev/zero | busybox tr '\\000' x | clip\n");
    let t = inside("clip", &format!("clip --paste | busybox wc -c\necho grüße, 世界 | clip\necho a $?\nclip --paste\n{}echo b $?\nclip --paste | busybox wc -c\n{}echo c $?\nclip --paste | busybox wc -c\nbusybox printf 'ab\\377' | clip\necho d $?\nclip --paste | busybox md5sum\n\
        busybox printf 'two\\nlines' | clip\nclip --paste\necho .\nbusybox printf '' | clip\necho e $?\nclip --paste | busybox wc -c\nclip what\necho f $?\ncopy a b\necho g $?\n", much(1 << 20), much((1 << 20) + 1)), &[]);
    has(&t, &["0\na 0\ngrüße, 世界\nb 0\n1048576\nThis is too much to copy at once: the clipboard holds 1 MB of text.\nc 1\n1048576\nThis isn't text, so it can't be copied.\nd 1\n",
        &format!("{}  -\n", XS), "two\nlines.\ne 0\n0\n", "\nf 2\n", "To copy files, type cp. To copy text, send it to clip: echo hello | clip\ng 1\n"]);
}
/// The first thread of a Windows program ends, and the program goes on until the others have. The one that plays its sound for ever is AXIOM's own and doesn't count.
#[test]
fn a_programs_first_thread_ends_before_the_others() {
    if !ready() { return; }
    let t = inside("firstends", "/programs/sounds.exe l\necho l ended $?\nbusybox timeout 10 /programs/sounds.exe o\necho o ended $?\n", &[("/programs/sounds.exe", &Path::new(axiom_host::SOCKETS).with_file_name("sounds.exe"))]);
    has(&t, &["the first thread ends\nthe other one is done\nl ended 7\nthe first thread ends\nthe other one is done\no ended 7\n"]);
}
/// The MD5 sum of 1,048,576 times the letter x.
const XS: &str = "b561f87202d04959e37588ee05cf5b10";
/// What `sounds.exe` says with each of these letters, and what was heard of it all.
/// The pause at the end is for QEMU: on a busy computer it is a little behind with the file when AXIOM turns off.
fn sounds(name: &str, what: &str, more: &str, card: &[String]) -> String {
    let script: String = what.chars().map(|c| format!("/programs/sounds.exe {c}\necho {c} ended $?\n")).collect();
    let t = with_card(name, &format!("{more}{script}busybox sleep 0.3\n"), card, &[("/programs/sounds.exe", &Path::new(axiom_host::SOCKETS).with_file_name("sounds.exe"))]);
    for c in what.chars() { assert!(t.contains(&format!("\n{c} ended 0\n")), "{t}"); }
    t
}
/// The numbers in the line that begins like this.
fn said(t: &str, line: &str) -> Vec<i64> {
    let l = t.lines().find_map(|l| l.strip_prefix(line)).unwrap_or_else(|| panic!("nothing says {line:?}\n{t}"));
    l.split(|c: char| !c.is_ascii_digit()).filter_map(|w| w.parse().ok()).collect()
}
/// The largest step between two samples: a click is a large one.
fn step(s: &[[i16; 2]]) -> i32 { s.windows(2).map(|w| (w[1][0] as i32 - w[0][0] as i32).abs()).max().unwrap_or(0) }

#[test]
fn windows_programs_beep_and_play_files() {
    if !ready() || !loud() { return; }
    on_time(|| {
    let check = |t: &str| {
        let b = said(t, "beeps: ");
        assert!(b[..2] == [1, 1] && (300..345).contains(&b[2]) && (300..345).contains(&b[3]), "{b:?}\n{t}");
        has(t, &["beep of 36: 0 87, of 32768: 0 87\n"]);
        let s = said(t, "12 short ones in ");
        assert!(s[0] < 120, "{s:?}\n{t}");
        assert!((300..400).contains(&said(t, "a tune: ")[0]), "{t}");
        // What plays, whether it says yes, and how long it takes.
        for (what, yes, ms) in [("a file", 1, 500), ("memory", 1, 500), ("a resource", 1, 250), ("a resource by number", 1, 250), ("no such resource", 0, 0), ("cut short", 1, 125), ("no length", 1, 250), ("packed", 0, 0), ("no format", 0, 0), ("no channels", 0, 0),
            ("one of Windows' own", 1, 120), ("one by number", 1, 120), ("not there", 1, 120), ("not there, and quiet", 0, 0), ("round and round", 1, 0), ("while that plays", 0, 0), ("ended", 1, 0), ("free again", 1, 10)] {
            let n = said(t, &format!("{what}: "));
            assert!(n[0] == yes && (ms - 15..ms + 130).contains(&n[1]), "{what}: {n:?}\n{t}");
        }
    };
    let (file, card) = wav("wbeep");
    check(&(sounds("wbeep", "b", "", &card) + SILENT_PLAYS));
    let s = heard(&file);
    let s = sounding(&s);
    // Two tones of 300 ms, right behind each other, then the tone of the short ones.
    for (from, hz) in [(1000, 440.0), (16000, 880.0)] { let p = &s[from..from + 12000]; assert!((hertz(p) - hz).abs() < hz / 50.0, "{} instead of {hz}", hertz(p)); }
    // Twelve notes of 25 ms are one sound without a hole.
    let tune = *stretches(s).last().unwrap();
    assert!((14300..14500).contains(&tune.len()) && (hertz(tune) - 1000.0).abs() < 10.0, "{} heard, at the end {} at {}", s.len(), tune.len(), hertz(tune));
    let (file, card) = wav("wplay");
    let t = sounds("wplay", "p", "", &card);
    check(&(BEEPS.to_string() + &t));
    let s = heard(&file);
    // In the order in which they were played, each as long as it is.
    let all = stretches(&s);
    let want = [(300.0, 500), (500.0, 500), (400.0, 250), (500.0, 250), (700.0, 125), (700.0, 250), (880.0, 120), (880.0, 120), (880.0, 120), (900.0, 700), (900.0, 10)];
    assert!(all.len() == want.len(), "{} sounds\n{t}", all.len());
    for (p, (hz, ms)) in all.iter().zip(want) {
        // The one that goes round is ended by the program after 700 ms or a little more.
        let long = if ms == 700 { 680..900 } else { ms - 3..ms + 3 };
        assert!(long.contains(&(p.len() / 48)) && (ms < 100 || (hertz(p) - hz).abs() < hz / 25.0), "{} for {} ms instead of {hz} for {ms}\n{t}", hertz(p), p.len() / 48);
    }
    // The same without a card.
    check(&sounds("wbeep-none", "bp", "", &[]));
    });
}
/// Stand-ins for the half that the other run says.
const BEEPS: &str = "beeps: 1 1, 300 and 300 ms\nbeep of 36: 0 87, of 32768: 0 87\n12 short ones in 0 ms\na tune: 300 ms\n";
const SILENT_PLAYS: &str = "a file: 1, 500 ms\nmemory: 1, 500 ms\na resource: 1, 250 ms\na resource by number: 1, 250 ms\nno such resource: 0, 0 ms\ncut short: 1, 125 ms\nno length: 1, 250 ms\npacked: 0, 0 ms\nno format: 0, 0 ms\nno channels: 0, 0 ms\none of Windows' own: 1, 120 ms\none by number: 1, 120 ms\nnot there: 1, 120 ms\nnot there, and quiet: 0, 0 ms\nround and round: 1, 0 ms\nwhile that plays: 0, 0 ms\nended: 1, 0 ms\nfree again: 1, 10 ms\n";

#[test]
fn windows_programs_play_piece_by_piece() {
    if !ready() || !loud() { return; }
    on_time(|| {
    let check = |t: &str| {
        surely(|| has(t, &["devices: 1, 0 2, others 0 0 0\n", "asked: 0 0 32 32 32 2\n", "not prepared: 34\n", "closed: 0 117, no more: 5, taken back: 7\n", "wrong: 0\n"]));
        has(t, &["waiting: 0x12, closed while playing: 33, taken back: 33\n"]);
        let m = said(t, "in the middle: ");
        // Asked as milliseconds, frames, bytes and something it doesn't have, which it answers in bytes.
        assert!(m[0] == 1 && m[2] == 2 && m[4] == 4 && m[6] == 4 && (333..667).contains(&m[1]) && (7350..14700).contains(&m[3]) && (14700..29400).contains(&m[5]), "{m:?}\n{t}");
        let d = said(t, "all done after ");
        assert!((980..1300).contains(&d[0]) && d[1..] == [2, 22050], "{d:?}\n{t}");
    };
    let (file, card) = wav("wwave");
    let t = sounds("wwave", "w", "", &card);
    check(&t);
    let s = heard(&file);
    let s = sounding(&s);
    assert!((47500..48500).contains(&s.len()) && (hertz(s) - 441.0).abs() < 5.0, "{} at {}\n{t}", s.len(), hertz(s));
    // 16384 up and down, 441 times a second.
    assert!(step(s) < 400, "a click of {}\n{t}", step(s));
    check(&sounds("wwave-none", "w", "", &[]));
    });
}
/// What games do: little ahead, a function of their own, and a short sound beside the music.
#[test]
fn windows_games_are_heard() {
    if !ready() || !loud() { return; }
    on_time(|| {
    let (file, card) = wav("wround");
    let t = sounds("wround", "r", "", &card);
    let r = said(&t, "round of 3: ");
    assert!((960..1150).contains(&r[0]) && r[1..] == [21504, 0], "{r:?}\n{t}");
    let s = heard(&file);
    let s = sounding(&s);
    // 21504 frames at 22050, without a hole.
    assert!((46500..47300).contains(&s.len()) && step(s) < 400, "{} with a step of {}\n{t}", s.len(), step(s));
    // The same beside another program, which has more than enough waiting.
    let t = sounds("wround2", "rd", "beep 300 4000 &\n", &axiom_host::sound("none"));
    for of in ["round of 3: ", "round of 2: "] { let r = said(&t, of); assert!((940..1300).contains(&r[0]), "{r:?}\n{t}"); }
    // Without a card it takes as long.
    let t = sounds("wround-none", "rd", "", &[]);
    for of in ["round of 3: ", "round of 2: "] { let r = said(&t, of); assert!((940..1140).contains(&r[0]), "{r:?}\n{t}"); }
    let (file, card) = wav("wchime");
    let t = sounds("wchime", "cn", "", &card);
    surely(|| has(&t, &["still running after closing: 0\n", "music still plays: true\n"]));
    let s = heard(&file);
    let last = *stretches(&s).last().unwrap();
    assert!((117..124).contains(&(last.len() / 48)) && (hertz(last) - 880.0).abs() < 25.0, "{} at {}\n{t}", last.len(), hertz(last));
    });
}
#[test]
fn windows_programs_stop_and_go_on() {
    if !ready() || !loud() { return; }
    on_time(|| {
    let check = |t: &str| {
        surely(|| has(t, &["opened: 0\n", "\nreset: 0, 3 done, at [2, 0], ", "\ntold: 0\n", "volume 0x0000ffff\nvolume 0x40000000\nclosed: 0\n", "a window: open\n", "devices at once: [8, 4]\n", "and again: 30\n"]));
        has(t, &["held: 0, moved by 0, done 0\n"]);
        let r = said(t, "reset: 0, 3 done, at [2, 0], ");
        assert!(r[0] < 50 && r[1] == 0, "{r:?}\n{t}");
        let on = said(t, "on again: ");
        // Two thirds of a second and 300 ms of waiting. What was on its way when it was held was heard already.
        assert!((940..1250).contains(&on[0]) && on[1] == 14700, "{on:?}\n{t}");
        let (five, off) = (said(t, "five rounds: ")[0], said(t, "broken off: ")[0]);
        assert!((490..750).contains(&five) && (200..550).contains(&off), "{five} {off}\n{t}");
        let w = said(t, "a window: done after ");
        assert!((195..400).contains(&w[0]) && t.contains(" ms, true\n"), "{w:?}\n{t}");
    };
    let (file, card) = wav("wstop");
    let t = sounds("wstop", "sv", "", &card);
    let s = heard(&file);
    check(&(t.clone() + "a window: open\na window: done after 200 ms, true\ndevices at once: [8, 4]\nand again: 30\n"));
    // Left only, then right only, at a quarter.
    let end = &s[..s.iter().rposition(|f| f[1].unsigned_abs() > 50).unwrap()];
    let (right, left) = (&end[end.len() - 20000..], &end[end.len() - 46000..end.len() - 28000]);
    let most = |s: &[[i16; 2]], side: usize| s.iter().map(|f| f[side].unsigned_abs()).max().unwrap();
    assert!(most(left, 1) == 0 && (7800..8300).contains(&most(left, 0)) && most(right, 0) == 0 && (1900..2100).contains(&most(right, 1)), "{} {} {} {}\n{t}", most(left, 0), most(left, 1), most(right, 0), most(right, 1));
    check(&sounds("wstop-none", "svgm", "", &[]));
    });
}
/// The thread that waits for the window's messages sleeps, and the one that knows that the sound has ended is another. In a script no window
/// is there to wait for.
#[test]
fn a_window_hears_at_once_that_a_sound_ended() {
    if !ready() { return; }
    let data = save_disk("wtold", 1024);
    let mut d = desk_with("wtold", &data, &[("/axiom/s.exe", &fs::read(Path::new(axiom_host::SOCKETS).with_file_name("sounds.exe")).unwrap())]);
    d.terminal("slash a x i o m slash s dot e x e spc g spc shift+dot spc slash h o m e slash w");
    std::thread::sleep(Duration::from_secs(3));
    d.menu(0);
    d.off("turning off after a sound");
    let t = inside_with("wtold2", "cat /home/w\n", &[], Some(&data));
    let w = said(&t, "a window: done after ");
    assert!((195..400).contains(&w[0]), "{w:?}\n{t}");
}
/// Coming too late with the next piece shows in no file: everything only takes longer.
#[test]
fn a_windows_program_is_heard_beside_busy_ones() {
    if !ready() || !loud() || !tools() { return; }
    on_time(|| {
    let (file, card) = wav("wbusy");
    let t = sounds("wbusy", "x", &"busybox sh -c 'while :; do :; done' &\n".repeat(20), &card);
    let ms = said(&t, "a second took ")[0];
    assert!((980..1300).contains(&ms), "{ms}\n{t}");
    let s = heard(&file);
    assert!((hertz(sounding(&s)) - 441.0).abs() < 5.0 && step(sounding(&s)) < 400, "{} {}", hertz(sounding(&s)), step(sounding(&s)));
    // So is a tune of short notes, one written when the one before is over.
    let (file, card) = wav("wtune");
    let t = sounds("wtune", "b", &"busybox sh -c 'while :; do :; done' &\n".repeat(3), &card);
    let s = heard(&file);
    // When it does come too late it breaks off there, and goes on after a little silence. Without that silence every note stands alone.
    let tune: Vec<usize> = stretches(&s).into_iter().filter(|s| (hertz(s) - 1000.0).abs() < 60.0).map(|s| s.len()).collect();
    assert!(tune.len() <= 6 && (14200..14600).contains(&tune.iter().sum::<usize>()), "{tune:?}\n{t}");
    });
}
/// What `tones.com` played for each letter, and how long it ran by AXIOM's clock.
fn tones(name: &str, what: char, card: bool, before: &str) -> (Vec<[i16; 2]>, String, i64) {
    let (file, with) = wav(name);
    let script = format!("{before}cat /proc/uptime\n/programs/tones.com {what}\necho {what} ended $?\ncat /proc/uptime\n");
    let t = with_card(name, &script, if card { &with } else { &[] }, &[("/programs/tones.com", Path::new(axiom_host::TONES))]);
    assert!(t.contains(&format!("{what} ended 0\n")), "{t}");
    let up: Vec<f64> = t.lines().filter_map(|l| { let w: Vec<f64> = l.split(' ').map_while(|w| w.parse().ok()).collect(); (w.len() == 2 && l.matches('.').count() == 2).then(|| w[0]) }).collect();
    assert!(up.len() == 2, "{t}");
    (if card { heard(&file) } else { vec![] }, t, ((up[1] - up[0]) * 1000.0) as i64)
}
#[test]
fn dos_programs_use_the_speaker() {
    if !ready() || !loud() { return; }
    on_time(|| {
    // Eight notes of a tenth of a second, while the program sleeps in the BIOS.
    let (s, t, ms) = tones("dscale", 's', true, "");
    let s = sounding(&s);
    assert!((37000..41500).contains(&s.len()) && (780..1300).contains(&ms), "{} heard, {ms} ms\n{t}", s.len());
    for (i, d) in [2280.0, 2032.0, 1810.0, 1708.0, 1522.0, 1356.0, 1208.0, 1140.0].into_iter().enumerate() {
        let (at, hz) = (i * s.len() / 8, 1193182.0 / d);
        let p = &s[at + 900..at + 4000];
        assert!((hertz(p) - hz).abs() < 25.0, "note {i}: {} instead of {hz}\n{t}", hertz(p));
    }
    assert!((7500..9000).contains(&s.iter().map(|f| f[0]).max().unwrap()));
    });
    // Nine ticks of the clock with a tone, nine without, nine with: 494 ms each, or a tick more or less.
    on_time(|| {
        let (s, t, ms) = tones("dclock", 'c', true, "");
        let all = stretches(&s);
        let pause = if all.len() == 2 { (all[1].as_ptr() as usize - all[0].as_ptr_range().end as usize) / 4 } else { 0 };
        let ok = (21100..26400).contains(&pause) && (1480..2400).contains(&ms) && all.iter().all(|one| (21100..26400).contains(&one.len()) && (hertz(one) - 600.0).abs() < 8.0);
        assert!(ok, "{:?}, {pause} between, {ms} ms\n{t}", all.iter().map(|s| (s.len(), hertz(s))).collect::<Vec<_>>());
    });
    // The divisor 0 is the lowest tone there is. The speaker was left on: the end of the program ends it.
    on_time(|| {
    let (s, t, _) = tones("dzero", 'z', true, "");
    let s = sounding(&s);
    assert!((22300..29000).contains(&s.len()) && (15.0..21.0).contains(&hertz(s)), "{} at {}\n{t}", s.len(), hertz(s));
    });
    // Something short right before the end is heard.
    on_time(|| {
        let (s, t, _) = tones("dquick", 'q', true, "");
        let s = sounding(&s);
        assert!((850..1500).contains(&s.len()) && (hertz(s) - 1000.0).abs() < 60.0, "{} at {}\n{t}", s.len(), hertz(s));
    });
}
#[test]
fn dos_programs_can_do_what_they_like_to_the_speaker() {
    if !ready() || !loud() { return; }
    // A million new divisors, as fast as it goes, and then a tone.
    let (s, t, ms) = tones("dmany", 'm', true, "");
    assert!(ms < 30_000, "{ms} ms\n{t}");
    let s = sounding(&s);
    let end = &s[s.len() - 8000..s.len() - 400];
    assert!((hertz(end) - 1000.0).abs() < 25.0, "{}\n{t}", hertz(end));
    // Without a card it takes as long, and the ports answer all the same.
    let (_, _, ms) = tones("dscale-none", 's', false, "");
    assert!((780..1300).contains(&ms), "{ms} ms");
    let (_, t, _) = tones("dports", 'p', false, "");
    has(&t, &["\nthe ports answer\n"]);
}
#[test]
fn a_dos_program_is_heard_beside_busy_ones() {
    if !ready() || !loud() || !tools() { return; }
    on_time(|| {
    let (s, t, ms) = tones("dbusy", 'z', true, &"busybox sh -c 'while :; do :; done' &\n".repeat(6));
    let s = sounding(&s);
    assert!((22300..34000).contains(&s.len()), "{} heard, {ms} ms\n{t}", s.len());
    });
}

/// Programs from this computer that play sound, as they are, each with what it needs to be there.
fn players(names: &[&str]) -> bool {
    names.iter().all(|n| { let ok = Path::new("/usr/bin").join(n).exists(); if !ok { skip(&format!("{n} isn't on this computer")); } ok })
        && { let ok = Path::new("/usr/lib/x86_64-linux-gnu/alsa-lib/libasound_module_pcm_oss.so").exists(); if !ok { skip("ALSA's plugin for /dev/dsp isn't on this computer (libasound2-plugins)"); } ok }
}
/// A file with one second of a tone for each channel; 0 is silence.
fn song(name: &str, rate: u32, tones: &[f64]) -> PathBuf {
    let sound: Vec<u8> = (0..rate).flat_map(|i| tones.iter().map(move |hz| ((i as f64 * hz * std::f64::consts::TAU / rate as f64).sin() * 8000.0) as i16)).flat_map(i16::to_le_bytes).collect();
    let (n, frame) = (tones.len() as u16, tones.len() as u32 * 2);
    let mut b = b"RIFF".to_vec();
    b.extend((36 + sound.len() as u32).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(n.to_le_bytes());
    b.extend(rate.to_le_bytes()); b.extend((rate * frame).to_le_bytes()); b.extend((frame as u16).to_le_bytes()); b.extend(16u16.to_le_bytes());
    b.extend(b"data"); b.extend((sound.len() as u32).to_le_bytes()); b.extend(sound);
    let p = temp(&format!("{name}.song.wav"));
    fs::write(&p, b).unwrap();
    p
}
#[test]
fn linux_programs_play_with_alsa() {
    if !ready() || !loud() || !players(&["aplay", "speaker-test"]) { return; }
    on_time(|| {
    let (file, card) = wav("alsa");
    let (one, two) = (song("alsa-one", 48000, &[440.0, 440.0]), song("alsa-two", 44100, &[880.0]));
    // The second one with four blocks of 256 frames, as a program does that wants to be heard at once.
    let t = with_card("alsa", "/programs/aplay -q /programs/one.wav\necho one $?\n/programs/aplay -q --period-size=256 --buffer-size=1024 /programs/two.wav\necho two $?\n\
        /programs/speaker-test -t sine -f 600 -c 2 -s 1 -b 200000 -p 50000\necho test $?\n", &card,
        &[("/programs/aplay", Path::new("/usr/bin/aplay")), ("/programs/speaker-test", Path::new("/usr/bin/speaker-test")), ("/programs/one.wav", &one), ("/programs/two.wav", &two)]);
    for f in [one, two] { let _ = fs::remove_file(f); }
    has(&t, &["\none 0\n", "\ntwo 0\n", "\ntest 0\n"]);
    let all = heard(&file);
    let s = stretches(&all);
    let is: Vec<(f64, usize)> = s.iter().map(|s| (hertz(s).round(), s.len())).collect();
    println!("{is:?}");
    assert_eq!(s.len(), 3, "{is:?}\n{t}");
    for (i, hz) in [(0, 440.0), (1, 880.0)] { assert!((is[i].0 - hz).abs() < 4.0 && (47500..48600).contains(&is[i].1), "{is:?}\n{t}"); }
    // Only the left loudspeaker.
    assert!((is[2].0 - 600.0).abs() < 4.0 && is[2].1 > 24000 && s[2].iter().all(|f| f[1] == 0), "{is:?}\n{t}");
    });
}
#[test]
fn linux_programs_play_side_by_side_and_through_sdl() {
    if !ready() || !loud() || !tools() || !players(&["aplay", "ffplay"]) { return; }
    on_time(|| {
    let (file, card) = wav("sdl");
    let (left, right) = (song("sdl-left", 48000, &[440.0, 0.0]), song("sdl-right", 48000, &[0.0, 660.0]));
    let play = "/programs/ffplay -nodisp -autoexit -loglevel error /programs/left.wav";
    let t = with_card("sdl", &format!("/programs/aplay -q /programs/left.wav &\n/programs/aplay -q /programs/right.wav\necho both $?\nbusybox sleep 1\nexport SDL_AUDIODRIVER=alsa\n{play}\necho alsa $?\nexport SDL_AUDIODRIVER=dsp\n{play}\necho dsp $?\nbusybox sleep 1\n"),
        &card, &[("/programs/aplay", Path::new("/usr/bin/aplay")), ("/programs/ffplay", Path::new("/usr/bin/ffplay")), ("/programs/left.wav", &left), ("/programs/right.wav", &right)]);
    for f in [left, right] { let _ = fs::remove_file(f); }
    has(&t, &["\nboth 0\n", "\nalsa 0\n", "\ndsp 0\n"]);
    let all = heard(&file);
    let other: Vec<[i16; 2]> = all.iter().map(|f| [f[1], f[0]]).collect();
    let (l, r) = (stretches(&all), stretches(&other));
    let is = |s: &[&[[i16; 2]]]| s.iter().map(|s| (hertz(s).round(), s.len())).collect::<Vec<_>>();
    println!("left {:?}, right {:?}", is(&l), is(&r));
    assert!(l.len() == 3 && r.len() == 1, "left {:?}, right {:?}\n{t}", is(&l), is(&r));
    for (s, hz) in [(l[0], 440.0), (l[1], 440.0), (l[2], 440.0), (r[0], 660.0)] { assert!((hertz(s) - hz).abs() < 4.0 && (47500..48600).contains(&s.len()), "left {:?}, right {:?}\n{t}", is(&l), is(&r)); }
    // At the same time, not one after the other.
    let at = |all: &[[i16; 2]]| all.iter().position(|f| f[0] != 0).unwrap();
    assert!(at(&all).abs_diff(at(&other)) < 24000, "{} and {}\n{t}", at(&all), at(&other));
    });
}
/// The launcher's cards that show an app's picture, of the six that fit: what a picture has in it is lighter than anything else there.
fn cards(d: &mut Desk) -> Vec<usize> {
    let p = d.r.picture();
    let light = |x: usize, y: usize| p[(y * 1280 + x) * 3..][..3].iter().all(|c| *c > 90);
    (0..6).filter(|i| (0..76 * 76).filter(|n| light(64 + i % 2 * 610 + n % 76, 214 + i / 2 * 184 + n / 76)).count() > 1500).collect()
}
/// The launcher with AniCraft, neither by this project, in the folder where the launcher itself puts what it installs. None: one of them isn't here. Nobody has the second unless it was
/// fetched by hand (`docs/BUILD_AND_TEST.md`), so it may be missing even with `AXIOM_NO_SKIP`. Nothing stands in for anything AXIOM should have itself.
fn craft_app(name: &str, data: &Path, more: &[(&str, &[u8])]) -> Option<Desk> {
    const APP: (&str, &str) = ("anicraft-0.4.0-linux-x86_64.AppImage", "5e0699ae4c7a91ecea39c05091e8d77cb02d5640f7cd7b5c817b916354f9cb88");
    let at = Path::new(axiom_host::ROOT).join("programs/outside/linux").join(APP.0);
    let (Ok(launcher), Ok(app)) = (fs::read("/usr/bin/artcraft-launcher"), fs::read(&at)) else { println!("SKIPPED: artcraft-launcher or {} is missing", APP.0); return None };
    // It draws about once a second then, and what lies between a press and its end counts as more than the 0.8 seconds that a click may last there. Neither would a person get anywhere.
    if !fast() { println!("SKIPPED: without KVM the launcher is too slow for a click"); return None; }
    let sum = String::from_utf8(Command::new("sha256sum").arg(&at).output().unwrap().stdout).unwrap();
    assert!(sum.starts_with(APP.1), "{} isn't the file this test was written for: {sum}", at.display());
    let place = format!("/home/Applications/{}", APP.0);
    let all: Vec<(&str, &[u8])> = [("/axiom/launcher", &launcher[..]), (&place, &app), ("/axiom/a", b"/axiom/launcher 2> /home/said\necho gave $? >> /home/said\n")].into_iter().chain(more.iter().copied()).collect();
    // Read whole at the start, the disk takes a third of the usual 1 GB, and the app is unpacked into memory.
    let mut d = desk_on(axiom_host::Net::Closed, name, Some(data), &all, if std::env::var_os("AXIOM_READ_ALL").is_some() { &["-no-reboot", "-m", "2048"] } else { &["-no-reboot"] });
    d.appears(1);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    while cards(&mut d).first() != Some(&0) { d.r.wait("the launcher's list of apps"); }
    Some(d)
}
/// Whether the dot has this colour, more or less.
fn dot(d: &mut Desk, x: usize, y: usize, c: [u8; 3]) -> bool { let p = d.r.picture(); (0..3).all(|i| p[(y * 1280 + x) * 3 + i].abs_diff(c[i]) < 4) }
fn until_dot(d: &mut Desk, x: usize, y: usize, c: [u8; 3], what: &str) { while !dot(d, x, y, c) { d.r.wait(what); } }
/// Clicks until something comes of it. Such an app draws several times a second, but on a busy computer it can take longer than the 0.8 seconds that a click may last there. Then a person
/// clicks again, and so does this, after a long while in which nothing happened. That AXIOM took the click, `tap` looks after.
fn taps(d: &mut Desk, x: u32, y: u32, what: &str, done: impl Fn(&mut Desk) -> bool) {
    loop {
        d.r.tap(x, y);
        let again = Instant::now() + limit() / 4;
        while Instant::now() < again { if done(d) { return; } d.r.wait(what); }
        println!("clicked again: {what}");
    }
}
/// The first card is AniCraft's. `n`: how many windows of it there are then.
fn opens_craft_app(d: &mut Desk, n: usize) {
    taps(d, 335, 324, "the app's window", |d| d.r.windows().unwrap().iter().filter(|w| w.contains("\"AniCraft")).count() >= n);
    // Its picture of a rabbit.
    until_dot(d, 84, 110, [218, 198, 4], "the app's first page");
}
const MENU: [u8; 3] = [34, 34, 39];
/// From its first page to a picture on its stage: `Back to the document`, `File`, `Import`, `Import to Stage…`. The box begins where the app is, and the picture is in `/home`.
fn loads_a_picture(d: &mut Desk) {
    taps(d, 1049, 121, "the app's stage", |d| dot(d, 470, 425, [47, 98, 71]));
    taps(d, 20, 55, "the menu File", |d| dot(d, 245, 90, MENU));
    taps(d, 60, 598, "the menu Import", |d| dot(d, 380, 703, MENU));
    taps(d, 313, 599, "the box to open", |d| d.r.windows().unwrap().iter().any(|w| w.contains("\"Open\"")));
    d.said("] anicraft asks for a file to open.", 1);
    d.r.until_window("Open");
    d.r.settle("a box that has just come");
    assert!(d.r.windows().unwrap().last().unwrap().ends_with("files \"Open\""), "the box is behind the app: {:?}", d.r.windows());
    keep_picture(d, "app-open");
    // `Up one folder`, and then the picture's name.
    d.keys("ret");
    d.keys("i n dot");
    d.keys("ret");
}
/// `File`, `Export`, `Export Frame as PNG…`, and a name without an ending. `there`: such a file is there already, and the box asks whether to replace it.
fn saves_a_picture(d: &mut Desk, there: bool) {
    taps(d, 20, 55, "the menu File", |d| dot(d, 245, 90, MENU));
    taps(d, 60, 565, "the menu Export", |d| dot(d, 470, 190, MENU));
    taps(d, 322, 191, "the box to save", |d| d.r.windows().unwrap().iter().any(|w| w.contains("\"Save as\"")));
    d.said("] anicraft asks for a place to save.", 1);
    d.r.until_window("Save as");
    d.r.settle("a box that has just come");
    d.keys(&format!("{}o u t", "backspace ".repeat("frame_0001.png".len())));
    keep_picture(d, "app-save");
    d.keys("ret");
    if there { d.said("question: out.png is already here. Saving will replace it.", 1); d.r.settle("a question"); keep_picture(d, "app-replace"); d.keys("left ret");
        // This app then asks the same itself, whatever the box said.
        until_dot(d, 808, 443, [216, 52, 42], "the app's own question"); taps(d, 808, 443, "an end of its question", |d| !dot(d, 808, 443, [216, 52, 42]));
    }
}
/// What a file on the save disk has in it, byte for byte.
fn kept(name: &str, at: &str, data: &Path) -> Vec<u8> {
    let t = inside_with(name, &format!("echo BEGIN\nbusybox base64 {at}\necho END\n"), &[], Some(data));
    let mut c = Command::new("base64").arg("-d").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    use std::io::Write;
    let (mut to, text) = (c.stdin.take().unwrap(), part(&t, "BEGIN", "END").to_string());
    let w = std::thread::spawn(move || to.write_all(text.as_bytes()));
    let o = c.wait_with_output().unwrap();
    w.join().unwrap().unwrap();
    assert!(o.status.success(), "{t}");
    o.stdout
}
/// The size of a PNG that is there to its end.
fn whole_png(b: &[u8]) -> (u32, u32) {
    let n = |at: usize| u32::from_be_bytes(b[at..at + 4].try_into().unwrap());
    assert!(b.starts_with(b"\x89PNG\r\n\x1a\n") && b.ends_with(b"IEND\xaeB`\x82"), "{} bytes", b.len());
    (n(16), n(20))
}
/// Red above and blue below, as AXIOM's own PNG reader and the app both have to see it.
fn picture_to_load(w: usize, h: usize, colour: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
    let (mut c, all) = (Command::new("magick").args(["-size", &format!("{w}x{h}"), "-depth", "8", "rgb:-", "png24:-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(), (0..w * h).flat_map(|i| colour(i % w, i / w)).collect::<Vec<u8>>());
    use std::io::Write;
    let mut to = c.stdin.take().unwrap();
    let t = std::thread::spawn(move || to.write_all(&all));
    let o = c.wait_with_output().unwrap();
    t.join().unwrap().unwrap();
    o.stdout
}
/// The way of a person: `Open` in the launcher, a picture loaded into the app, another one saved, and after a restart it is there and reads as a picture on this computer.
#[test]
fn a_craft_app_saves_a_picture() {
    if !ready() || !tools() { return; }
    if Command::new("magick").arg("-version").output().is_err() { println!("SKIPPED: ImageMagick is missing"); return; }
    let data = save_disk("craft", 4096 * 4);
    let red = picture_to_load(320, 200, |_, y| if y < 100 { [250, 10, 20] } else { [10, 20, 250] });
    let Some(mut d) = craft_app("craft", &data, &[("/home/in.png", &red)]) else { return };
    opens_craft_app(&mut d, 1);
    keep_picture(&mut d, "app-first");
    loads_a_picture(&mut d);
    until_dot(&mut d, 526, 300, [250, 10, 20], "the picture on the stage");
    keep_picture(&mut d, "app-loaded");
    saves_a_picture(&mut d, false);
    // Its work isn't saved, only a picture of it. It asks about that itself.
    until_dot(&mut d, 526, 300, [250, 10, 20], "the app after the box");
    d.keys("alt+f4");
    until_dot(&mut d, 480, 417, [216, 52, 42], "its question about unsaved work");
    taps(&mut d, 480, 417, "the app to end", |d| !d.r.windows().unwrap().iter().any(|w| w.contains("\"AniCraft")));
    // Twice at once: two windows, and the end of one leaves the other what it runs from.
    d.r.end = Instant::now() + limit();
    opens_craft_app(&mut d, 1);
    // The launcher's place in the bar, after Programs and Terminal.
    d.r.tap(116 + 170 * 2 + 40, 776);
    while cards(&mut d).first() != Some(&0) { d.r.wait("the launcher in front"); }
    opens_craft_app(&mut d, 2);
    d.keys("alt+f4");
    while d.r.windows().unwrap().iter().filter(|w| w.contains("\"AniCraft")).count() > 1 { d.r.wait("one of them to end"); }
    d.r.tap(116 + 170 * 3 + 40, 776);
    until_dot(&mut d, 84, 110, [218, 198, 4], "the other one in front");
    taps(&mut d, 1049, 121, "the other one's stage", |d| dot(d, 470, 425, [47, 98, 71]));
    d.menu(0);
    d.off("turning off after the app");
    let b = kept("craft2", "/home/Applications/out.png", &data);
    assert_eq!(whole_png(&b), (1280, 720));
    let at = temp("craft-out.png");
    fs::write(&at, &b).unwrap();
    // The picture lies in the middle: 480 to 800, 260 to 460.
    let o = Command::new("magick").arg(&at).args(["-format", "%[fx:int(255*p{640,300}.r)] %[fx:int(255*p{640,300}.b)] %[fx:int(255*p{640,420}.r)] %[fx:int(255*p{640,420}.b)]", "info:"]).output().unwrap();
    let c: Vec<i32> = String::from_utf8(o.stdout).unwrap().split_whitespace().map(|n| n.parse().unwrap()).collect();
    assert!(c.len() == 4 && c[0] > 240 && c[1] < 30 && c[2] < 20 && c[3] > 240, "{c:?}");
    for f in [at, data] { let _ = fs::remove_file(f); }
}
/// No room for the new picture: a window says so, and after a restart the old one is there to the last byte, and no half one.
#[test]
fn a_full_disk_saves_no_half_picture() {
    if !ready() || !tools() { return; }
    if Command::new("magick").arg("-version").output().is_err() { println!("SKIPPED: ImageMagick is missing"); return; }
    let data = save_disk("craftfull", 2048);
    // Half of the disk can be used, 1,020 KB, and 900 are taken. Noise gets no smaller, so that the new picture needs more than 190.
    let mut n = 1u32;
    let bytes: Vec<u8> = (0..900 << 10).map(|_| { n ^= n << 13; n ^= n >> 17; n ^= n << 5; n as u8 }).collect();
    let noise = picture_to_load(320, 200, |x, y| std::array::from_fn(|i| bytes[(y * 320 + x) * 3 + i]));
    let old = picture_to_load(16, 16, |_, _| [1, 2, 3]);
    inside_with("craftfull1", "mkdir /home/Applications\ncp /t/old /home/Applications/out.png\ncp /t/big /home/big\n", &[("/t/old", &{ let p = temp("craft-old"); fs::write(&p, &old).unwrap(); p }), ("/t/big", &{ let p = temp("craft-big"); fs::write(&p, &bytes).unwrap(); p })], Some(&data));
    let Some(mut d) = craft_app("craftfull", &data, &[("/home/in.png", &noise)]) else { return };
    opens_craft_app(&mut d, 1);
    loads_a_picture(&mut d);
    while !d.r.windows().unwrap().iter().any(|w| w.contains("\"AniCraft") && w.contains('•')) { d.r.wait("the picture on the stage"); }
    saves_a_picture(&mut d, true);
    d.said("] the save disk is full", 1);
    d.r.until_window("The save disk is full");
    d.r.settle("a message");
    keep_picture(&mut d, "app-full");
    d.menu(0);
    d.off("turning off with a full disk");
    assert!(kept("craftfull2", "/home/Applications/out.png", &data) == old, "the old picture isn't what it was");
    let t = inside_with("craftfull3", "busybox ls -A /home/Applications\necho .\n", &[], Some(&data));
    has(&t, &["\nout.png\n.\n"]);
    for f in [data, temp("craft-old"), temp("craft-big")] { let _ = fs::remove_file(f); }
}
/// From an empty `/home` to the app's first page, on the real Internet, by clicks on `Install` and `Open`. With `AXIOM_CUT` the network goes away in the middle of the download: the app must
/// not count as installed then, and no file may lie there that looks like one.
#[test]
#[ignore = "by hand: fetches 37 MB from the Internet; AXIOM_PICTURES=folder, and AXIOM_CUT=1 to cut the network"]
fn the_launcher_installs() {
    if !ready() || !tools() { return; }
    let Ok(launcher) = fs::read("/usr/bin/artcraft-launcher") else { println!("SKIPPED: artcraft-launcher is missing"); return };
    let (data, cut) = (save_disk("installs", 256 << 10), std::env::var_os("AXIOM_CUT").is_some());
    let mut d = desk_on(axiom_host::Net::Open, "installs", Some(&data), &[("/axiom/launcher", &launcher), ("/axiom/a", b"/axiom/launcher 2> /home/said\n")], &["-no-reboot"]);
    d.appears(1);
    d.r.end = Instant::now() + Duration::from_secs(300);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    while cards(&mut d).first() != Some(&0) { d.r.wait("the launcher's list of apps"); }
    d.r.pass(4000, "it fetches the catalog first, and shows the same buttons meanwhile");
    keep_picture(&mut d, "installs-list");
    const YELLOW: [u8; 3] = [218, 198, 4];
    d.r.tap(365, 324);
    until_dot(&mut d, 425, 345, YELLOW, "the question where to put it");
    d.r.tap(809, 539);
    // The line that grows from the left.
    until_dot(&mut d, 80, 338, YELLOW, "the download to begin");
    if cut {
        d.r.say("{\"execute\":\"set_link\",\"arguments\":{\"name\":\"n0\",\"up\":false}}");
        for n in 0..6 { d.r.pass(8000, "a launcher that gives up says so at some time, and nobody knows when"); keep_picture(&mut d, &format!("installs-cut-{n}")); assert!(!dot(&mut d, 75, 225, YELLOW), "it counts as installed"); }
    } else {
        until_dot(&mut d, 75, 225, YELLOW, "the app to be installed");
        keep_picture(&mut d, "installs-done");
        opens_craft_app(&mut d, 1);
        keep_picture(&mut d, "installs-open");
    }
    d.menu(0);
    d.off("turning off after the installation");
    let t = inside_with("installs2", "echo A\nbusybox find /home /var/tmp -type f\necho B\nbusybox sha256sum /home/Applications/*\n", &[], Some(&data));
    println!("{t}");
    let there = part(&t, "A", "B").contains(".AppImage\n");
    assert!(there != cut && (cut || t.contains("5e0699ae4c7a91ecea39c05091e8d77cb02d5640f7cd7b5c817b916354f9cb88")), "{t}");
    let _ = fs::remove_file(data);
}
/// Brave as `apps/brave` builds it from its source, with its sandbox on, and what it is to open. None: it isn't here. Building it takes hours, and GitHub's computers
/// don't have it, so it may be missing even with `AXIOM_NO_SKIP`; a file that isn't the recipe's is a failure. `more` goes on the disk too, and `first` runs before it.
fn brave(name: &str, net: axiom_host::Net, first: &str, opens: &str, more: &[(&str, &str)]) -> Option<(Desk, PathBuf)> {
    if !ready() { return None; }
    let (recipe, mut all) = match axiom_host::apps::find(&Path::new(axiom_host::ROOT).join("apps"), "brave") {
        Ok(a) => a,
        Err(axiom_host::apps::Lack::Missing(why)) => { println!("SKIPPED: Brave is missing. {why}"); return None; }
        Err(axiom_host::apps::Lack::Wrong(why)) => panic!("{why}"),
    };
    println!("Brave {}, built from its source, {}", recipe.version, recipe.sum);
    // On the web it fetches lists of what to block, tens of megabytes.
    let data = save_disk(name, 4096 * 128);
    for (at, text) in more { all.insert(at.to_string(), text.as_bytes().to_vec()); }
    // What it says goes into a file of its own: its crash reporter goes on for a moment after it, and would write over the last line.
    all.insert("/axiom/b".into(), format!("{first}/axiom/as-person {} --no-first-run --user-data-dir=/home/brave {opens} 2> /home/said\necho gave $? > /home/gave\n", recipe.start).into_bytes());
    let extra: Vec<(&str, &[u8])> = all.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
    // Read whole at the start, it alone takes half of the usual 1 GB, and what is left isn't enough for a page.
    let mut d = desk_on(net, name, Some(&data), &extra, if std::env::var_os("AXIOM_READ_ALL").is_some() { &["-no-reboot", "-m", "2048"] } else { &["-no-reboot"] });
    d.appears(1);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash b");
    Some((d, data))
}
/// From the page that all of these start with to one of Brave's own, whose text goes on the clipboard until what waits for it there turns AXIOM off.
/// Brave opens those only for a person: on its command line they do nothing.
fn copies_brave_page(d: &mut Desk, name: &str, title: &str) {
    while d.r.colour(640, 400) != [0x14, 0xA0, 0x3C] { d.r.wait("the page"); }
    d.keys("ctrl+l");
    d.r.pass(500, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
    d.keys(&format!("b r a v e shift+semicolon slash slash {name} ret"));
    d.r.until_window(title);
    d.r.pass(500, "a script of the page writes its text");
    keep_picture(d, &format!("brave-{}", name.replace(' ', "")));
    d.r.click(900, 600, 1);
    // Nothing says when that script is done, and without KVM it takes seconds.
    d.r.ends = true;
    while d.c.try_wait().unwrap().is_none() && Instant::now() < d.r.end { d.keys("ctrl+a ctrl+c"); d.r.pass(500, "what waits for the text looks at it"); }
}
/// A browser, not by this project: a page from the disk whose script runs, a click and a word typed into it, a link to a page from a server, and closing it.
#[test]
fn brave_shows_a_page() {
    const PAGE: &str = r##"<!doctype html><title>A page</title>
<style>* { margin: 0 } body { background: #14a03c } div, a, input { position: absolute; left: 100px; top: 100px; width: 200px; height: 100px } div { background: #a01478 } a { left: 500px; background: #5014a0 } input { top: 300px; height: 20px }</style>
<div id=a></div><input id=i><a href="http://127.0.0.1:8000/next.html"></a><script>
a.onclick = () => a.style.background = "#1450a0"
i.oninput = () => { if (i.value == "any") document.body.style.background = "#a0a014" }
</script>"##;
    let next = "<!doctype html><title>Another page</title><body style='background: #7814a0'>";
    let Some((mut d, data)) = brave("brave", axiom_host::Net::Closed, "busybox httpd -f -p 8000 -h /axiom/www &\n", "file:///axiom/page.html", &[("/axiom/page.html", PAGE), ("/axiom/www/next.html", next)]) else { return };
    let begun = Instant::now();
    let shows = |d: &mut Desk, c: [u8; 3]| d.r.picture().chunks_exact(3).filter(|p| (0..3).all(|i| p[i].abs_diff(c[i]) < 3)).count() > 10_000;
    while !shows(&mut d, [0x14, 0xA0, 0x3C]) { d.r.wait("the page"); }
    println!("the page is there after {:?}", begun.elapsed());
    // Brave's own build has a bar here at its first start, about the use that it reports. Ours reports nothing, so the page begins where the bar would be.
    assert_eq!(d.r.colour(640, 140), [0x14, 0xA0, 0x3C], "there is something between the address and the page");
    // Browsers pass over what is clicked in the first moments of a page, so nobody hits what has only just come. The pointer covers the very place.
    while d.r.colour(260, 244) != [0x14, 0x50, 0xA0] { d.r.click(333, 269, 1); std::thread::sleep(Duration::from_millis(300)); d.r.wait("what the page does at a click"); }
    d.r.click(300, 432, 1);
    d.keys("a n y");
    while !shows(&mut d, [0xA0, 0xA0, 0x14]) { d.r.wait("what the page does at a word"); }
    keep_picture(&mut d, "brave");
    d.r.click(733, 269, 1);
    while !shows(&mut d, [0x78, 0x14, 0xA0]) { d.r.wait("the page from the server"); }
    println!("all of it after {:?}", begun.elapsed());
    d.keys("alt+f4");
    while shows(&mut d, [0x78, 0x14, 0xA0]) { d.r.wait("the window to go"); }
    // It writes down what it knows before it ends.
    std::thread::sleep(Duration::from_millis(2500));
    d.menu(0);
    d.off("turning off after Brave");
    has(&inside_with("brave2", "cat /home/gave\n", &[], Some(&data)), &["gave 0\n"]);
    let _ = fs::remove_file(data);
}
/// What Brave itself says of its sandbox, and what `/proc` says of its programs: the first is only what the browser believes. Then number 1 of its zygote's room is ended, and
/// nobody of that room may be left.
#[test]
fn brave_is_in_its_rooms() {
    const LOOK: &str = r#"
rooms() { echo $(busybox readlink /proc/$1/ns/user || echo none) $(busybox readlink /proc/$1/ns/pid || echo none) $(busybox readlink /proc/$1/ns/net || echo none); }
up() { busybox sed -n 's/^PPid:.//p' /proc/$1/status; }
look() { for p in /proc/[0-9]*; do busybox grep -q brave $p/cmdline 2> /dev/null || continue; n=${p#/proc/}
    echo $1 $n $(up $n) $(busybox sed -n 's/^State:.\(.\).*/\1/p;s/^CapEff:.//p;s/^Seccomp:.//p' $p/status) $(rooms $n) $(busybox tr '\0' '\n' < $p/cmdline | busybox grep -m 1 -e --type= || echo browser); done; }
until clip --paste 2> /dev/null | busybox grep -q adequately; do busybox sleep 0.2; done
clip --paste > /home/text
own=$(busybox readlink /proc/self/ns/pid)
echo own 0 0 S 0 0 $(rooms self) terminal > /home/rooms
look before >> /home/rooms
for p in /proc/[0-9]*; do n=${p#/proc/}
    [ "$(busybox readlink $p/ns/pid)" != "$own" ] && [ "$(busybox readlink /proc/$(up $n)/ns/pid)" = "$own" ] && echo first $n 0 S 0 0 0 0 0 - >> /home/rooms && busybox kill -9 $n; done
busybox sleep 1
look after >> /home/rooms
/axiom/shell /axiom/end
"#;
    let more = [("/axiom/look", LOOK), ("/axiom/end", "poweroff\n"), ("/axiom/page.html", "<!doctype html><body style='background: #14a03c'>")];
    let Some((mut d, data)) = brave("rooms", axiom_host::Net::Closed, "busybox sh /axiom/look 2> /home/looked &\n", "file:///axiom/page.html", &more) else { return };
    copies_brave_page(&mut d, "s a n d b o x", "Sandbox Status");
    d.off("what looks at Brave's programs turns off");
    let t = inside_with("rooms2", "cat /home/text /home/rooms\n", &[], Some(&data));
    has(&t, &["Layer 1 Sandbox\tNamespace", "PID namespaces\tYes", "Network namespaces\tYes", "Seccomp-BPF sandbox\tYes", "Seccomp-BPF sandbox supports TSYNC\tYes", "You are adequately sandboxed."]);
    // When, number, parent, state, rights, filter, the rooms for users, numbers and networks, and what it is.
    let t = t.replace('\r', "").replace("You are adequately sandboxed.", "");
    let all: Vec<Vec<&str>> = t.lines().map(|l| l.split(' ').collect::<Vec<_>>()).filter(|l| l.len() == 10 && ["own", "before", "first", "after"].contains(&l[0])).collect();
    let of = |when: &str| all.iter().filter(|l| l[0] == when).cloned().collect::<Vec<_>>();
    let (own, first, before, after) = (&of("own")[0], of("first"), of("before"), of("after"));
    let away: Vec<_> = before.iter().filter(|l| l[7] != own[7]).collect();
    assert!(away.iter().all(|l| l[6] != own[6] && l[8] != own[8]), "one is in a process room and yet outside\n{t}");
    // A page's process is alone in a room inside the zygote's.
    let pages: Vec<_> = away.iter().filter(|l| l[3] != "Z" && away.iter().any(|up| up[1] == l[2] && up[7] != l[7])).collect();
    assert!(!pages.is_empty() && pages.iter().all(|l| l[4] == "0000000000000000" && l[5] == "2"), "a page's process isn't behind all of it\n{t}");
    assert!(first.len() == 1 && away.len() > 2 && !after.is_empty() && after.iter().all(|l| away.iter().all(|a| a[1] != l[1])), "somebody of the room is left\n{t}");
    let _ = fs::remove_file(data);
}
/// Nobody may take it for Brave's own build: its page about itself says whose it is, and that it is the version of the recipe.
#[test]
fn brave_says_whose_build_it_is() {
    let first = "busybox sh -c 'until clip --paste 2> /dev/null | busybox grep -q Chromium; do busybox sleep 0.2; done; clip --paste > /home/text; /axiom/shell /axiom/end' &\n";
    let more = [("/axiom/end", "poweroff\n"), ("/axiom/page.html", "<!doctype html><body style='background: #14a03c'>")];
    let Some((mut d, data)) = brave("whose", axiom_host::Net::Closed, first, "file:///axiom/page.html", &more) else { return };
    copies_brave_page(&mut d, "v e r s i o n", "About Version");
    d.off("what reads the page turns off");
    let recipe = axiom_host::apps::find(&Path::new(axiom_host::ROOT).join("apps"), "brave").unwrap().0;
    has(&inside_with("whose2", "cat /home/text\n", &[], Some(&data)), &["unofficial build for AXIOM", &recipe.version]);
    let _ = fs::remove_file(data);
}
/// Any website, to look at: a picture every three seconds goes where `AXIOM_PICTURES` says. `AXIOM_CLICKS="640,572 …"` clicks there, one place after each picture.
/// With `AXIOM_WEB=--force-first-run` it is what Brave shows somebody who starts it for the first time.
#[test]
#[ignore = "by hand: AXIOM_WEB=https://… AXIOM_PICTURES=folder"]
fn brave_by_hand() {
    let Some((mut d, data)) = brave("web", axiom_host::Net::Open, "", &std::env::var("AXIOM_WEB").unwrap(), &[]) else { return };
    let clicks = std::env::var("AXIOM_CLICKS").unwrap_or_default();
    let mut clicks = clicks.split_whitespace().map(|c| { let (x, y) = c.split_once(',').unwrap(); (x.parse().unwrap(), y.parse().unwrap()) });
    for n in 0..8 { std::thread::sleep(Duration::from_secs(3)); keep_picture(&mut d, &format!("web-{n}")); if let Some((x, y)) = clicks.next() { d.r.click(x, y, 1); } }
    d.keys("alt+f4");
    std::thread::sleep(Duration::from_secs(3));
    d.menu(0);
    println!("{}\n{}", d.off("turning off after the web"), inside_with("web2", "cat /home/said /home/gave\n", &[], Some(&data)));
    let _ = fs::remove_file(data);
}
/// A program made with winit and Vulkan, not by this project: its list of apps, a click, a word typed on a German keyboard, and closing it.
#[test]
fn the_launcher_opens() {
    if !ready() { return; }
    // Few have it, GitHub's computers neither, so this one may be missing even with `AXIOM_NO_SKIP`.
    let Ok(program) = fs::read("/usr/bin/artcraft-launcher") else { println!("SKIPPED: artcraft-launcher is missing"); return };
    let data = save_disk("launcher", 4096 * 4);
    let mut d = desk_with("launcher", &data, &[("/etc/axiom/settings", b"keys de\n"), ("/axiom/launcher", &program), ("/axiom/a", b"/axiom/launcher 2> /home/said\necho gave $? >> /home/said\n")]);
    // On that keyboard, `/` is Shift and 7.
    d.terminal("shift+7 a x i o m shift+7 s h e l l spc shift+7 a x i o m shift+7 a");
    let begun = Instant::now();
    while cards(&mut d) != [0, 1, 2, 3, 4, 5] { d.r.wait("the launcher's list of apps"); }
    println!("its list is there after {:?}", begun.elapsed());
    keep_picture(&mut d, "launcher-list");
    // What is found comes below the box to search in, and the first of it has its picture in blue.
    let found = |d: &mut Desk| { let p = d.r.picture(); (537..569).flat_map(|x| (211..243).map(move |y| (y * 1280 + x) * 3)).filter(|i| p[i + 2] > 200 && p[*i] < 110).count() > 200 };
    assert!(!found(&mut d));
    d.r.click(740, 69, 1);
    // The key that says Z on an American keyboard is a Y here: `any`, as in Craft Anything.
    d.keys("a n z");
    let begun = Instant::now();
    while !found(&mut d) { d.r.wait("the app that was searched for"); }
    println!("found after {:?}", begun.elapsed());
    keep_picture(&mut d, "launcher-typed");
    d.keys("backspace backspace backspace");
    while found(&mut d) || cards(&mut d) != [0, 1, 2, 3, 4, 5] { d.r.wait("all apps again"); }
    d.keys("alt+f4");
    while !cards(&mut d).is_empty() { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after the launcher");
    has(&inside_with("launcher2", "cat /home/said\n", &[], Some(&data)), &["gave 0\n"]);
    let _ = fs::remove_file(data);
}

/// Types the address of `/axiom/page.html`, which is green, into Brave. Brave asks the page before it obeys Ctrl+L, and until a busy page has answered, the page gets what is typed: on Linux too, where a page that takes 0.7 seconds loses the same letters. Without its first letters an address is something to search for, so it is typed again then.
fn to_the_page(d: &mut Desk) {
    for _ in 0..4 {
        d.keys("ctrl+l");
        d.r.pass(500, "Brave never says when its address bar is ready");
        d.keys("f i l e shift+semicolon slash slash slash a x i o m slash p a g e dot h t m l ret");
        let typed = Instant::now();
        while typed.elapsed() < Duration::from_secs(15) {
            if mostly(d, [0x14, 0xA0, 0x3C]) { return; }
            d.r.wait("the page");
        }
        println!("typed, and no page: {:?}", d.r.windows());
    }
    panic!("Brave never showed the page: {:?}", d.r.windows());
}
/// The two apps that come with AXIOM's full image, from their recipes, as `--apps` puts them on a disk. None: one of the packed files isn't here.
fn our_apps(more: &[(&str, &str)]) -> Option<Vec<(String, Vec<u8>)>> {
    let mut all: Vec<(String, Vec<u8>)> = more.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect();
    for id in ["artcraft-launcher", "brave"] {
        match axiom_host::apps::find(&Path::new(axiom_host::ROOT).join("apps"), id) {
            Ok((_, files)) => all.extend(files),
            Err(axiom_host::apps::Lack::Missing(why)) => { println!("SKIPPED: {why}"); return None; }
            Err(axiom_host::apps::Lack::Wrong(why)) => panic!("{why}"),
        }
    }
    Some(all)
}
const LAUNCHER: u32 = TERMINAL + 2;
const BRAVE: u32 = TERMINAL + 1;
/// The desktop with both, on a network that leads nowhere.
fn desk_with_apps(name: &str, data: &Path, more: &[(&str, &str)]) -> Option<Desk> {
    if !ready() { return None; }
    let all = our_apps(more)?;
    let mut d = desk_on(axiom_host::Net::Closed, name, Some(data), &lent(&all), if std::env::var_os("AXIOM_READ_ALL").is_some() { &["-no-reboot", "-m", "2048"] } else { &["-no-reboot"] });
    d.appears(1);
    Some(d)
}
fn mostly(d: &mut Desk, c: [u8; 3]) -> bool { d.r.picture().chunks_exact(3).filter(|p| (0..3).all(|i| p[i].abs_diff(c[i]) < 3)).count() > 10_000 }
/// As a person opens it for the first time: with nothing typed, and in the folder in which it keeps what it knows by itself.
#[test]
fn brave_opens_from_the_menu() {
    let data = save_disk("bravemenu", 4096 * 128);
    let Some(mut d) = desk_with_apps("bravemenu", &data, &[("/axiom/page.html", "<!doctype html><title>A page</title><body style='background: #14a03c'>")]) else { return };
    assert_eq!(d.lines(), TERMINAL + 1 + 2);
    keep_picture(&mut d, "apps-menu");
    d.r.click(1200, 300, 1);
    let begun = Instant::now();
    d.menu(BRAVE);
    while !d.r.windows().unwrap().iter().any(|w| w.contains(" program ")) { d.r.wait("Brave's window"); }
    println!("its window is there after {:?}", begun.elapsed());
    d.r.pass(3000, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
    keep_picture(&mut d, "brave-first");
    println!("{:?}", d.r.windows());
    to_the_page(&mut d);
    keep_picture(&mut d, "brave-menu");
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains(" term ") || w.contains(" message ")));
    // Once more while it is open: another window of the same program, and nobody says that Brave stopped.
    d.menu(BRAVE);
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" program ")).count() != 2 { d.r.wait("Brave's second window"); }
    d.r.pass(2000, "the second start ends by itself, and only a message would tell");
    keep_picture(&mut d, "brave-twice");
    println!("{:?}", d.r.windows());
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains(" message ")), "{:?}", d.r.windows());
    d.keys("alt+f4");
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" program ")).count() != 1 { d.r.wait("the second window to go"); }
    d.keys("alt+f4");
    while d.r.windows().unwrap().iter().any(|w| w.contains(" program ")) { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after Brave");
    let _ = fs::remove_file(data);
}
#[test]
fn the_launcher_opens_from_the_menu() {
    let data = save_disk("launchmenu", 4096 * 4);
    let Some(mut d) = desk_with_apps("launchmenu", &data, &[]) else { return };
    d.menu(LAUNCHER);
    while cards(&mut d) != [0, 1, 2, 3, 4, 5] { d.r.wait("the launcher's list of apps"); }
    keep_picture(&mut d, "launcher-menu");
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains(" term ") || w.contains(" message ")));
    d.keys("alt+f4");
    while !cards(&mut d).is_empty() { d.r.wait("the window to go"); }
    d.menu(0);
    d.off("turning off after the launcher");
    let _ = fs::remove_file(data);
}

/// What a link opens in these tests: it writes down everything it was given, and then shows a window.
const HEARS: &[u8] = b"#!/bin/busybox sh\n{ echo got $# \"$1\"; echo lent \"$LD_LIBRARY_PATH\" \"$DISPLAY\"; echo in $(busybox pwd); for i in 0 1 2; do busybox readlink /proc/self/fd/$i; done; busybox readlink /proc/$$/fd/7 || echo no seven; } >> /home/heard\nexec /axiom/hello-x\n";
fn hearing(more: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
    let mut all = stand_in("first", "Reads pages", "person yes\nopens http https html\n", None, HEARS);
    all.push(("/axiom/hello-x".into(), fs::read(axiom_host::HELLO_X).unwrap()));
    all.extend(more.iter().map(|(n, b)| (n.to_string(), b.to_vec())));
    all
}
impl Desk {
    fn has_windows(&mut self, title: &str, n: usize) { let t = format!("\"{title}"); while self.r.windows().unwrap().iter().filter(|w| w.contains(&t)).count() != n { self.r.wait(&format!("{n} windows {title}")); } }
}
/// A link from a program, and a page that is double-clicked in Files. What isn't a link starts nothing.
#[test]
fn a_link_opens_in_an_app() {
    if !ready() || !tools() { return; }
    let data = save_disk("links", 4096);
    const ASKS: &[u8] = b"cd /home\nexport LD_LIBRARY_PATH=/nowhere\nexec 7< /axiom/b\nxdg-open 'HTTPS://example.com/a?b=c#d' < /axiom/b\necho gave $?\nfor w in --no-sandbox 'javascript:alert(1)' file:///home/b.html /programs/hello-linux /home gone.html 'https://a b' x.html; do /axiom/open \"$w\" 2>> /home/said; echo \"$w\" gave $?; done >> /home/said\nxdg-open https://a https://b 2>> /home/said; echo two gave $? >> /home/said\nxdg-open a.pdf 2>> /home/said; echo pdf gave $? >> /home/said\n[ $(busybox readlink /usr/local/bin/x-www-browser) = /axiom/open ] && echo both names >> /home/said\n";
    let mut d = desk_with("links", &data, &lent(&hearing(&[("/axiom/b", ASKS), ("/home/b.html", b"<p>"), ("/home/a.pdf", b"%PDF-"), ("/home/x.html/in", b"")])));
    d.terminal("b u s y b o x spc s h spc slash a x i o m slash b");
    d.has_windows("Hello", 1);
    // Where its words go to no terminal, they come in a message: eight that were refused one after the other, and then two.
    d.has_windows("This wasn't opened", 10);
    d.r.until_line(|w| w.contains(" term ") && w.ends_with("\" waits"), "the Terminal to be through");
    d.menu(FILES);
    shows(&mut d, "Files", &["b.html"], &draw::UI);
    let (x, y) = shown(&d.r.picture(), "b.html", &draw::UI).unwrap();
    d.r.click(x as u32 - 6, y as u32 + 10, 2);
    d.has_windows("Hello", 2);
    d.has_windows("This wasn't opened", 10);
    assert!(!d.r.windows().unwrap().iter().any(|w| w.contains(" notes ")));
    d.menu(0);
    d.off("turning off after the links");
    let t = inside_with("links2", "cat /home/heard\necho .\ncat /home/said\n", &[], Some(&data));
    let heard = |what: &str| format!("got 1 {what}\nlent  :0\nin /home\n/dev/null\n/home/heard\n/dev/null\nno seven\n");
    has(&t, &[&heard("https://example.com/a?b=c#d"), &heard("/home/b.html"), "--no-sandbox gave 1\n", "javascript:alert(1) gave 1\n", "file:///home/b.html gave 1\n", "/programs/hello-linux gave 1\n", "/home gave 1\n", "gone.html gave 2\n", "https://a b gave 1\n", "x.html gave 1\n", "two gave 1\n", "pdf gave 3\n", "both names\n",
        "open knows no options.", "There is no file called gone.html.", "x.html isn't a file", "Nothing here opens PDF files yet."]);
    assert!(t.matches("got 1 ").count() == 2 && t.matches("no seven").count() == 2, "{t}");
    let _ = fs::remove_file(data);
}
/// Without an app for it everything is as it was before there was one.
#[test]
fn without_an_app_notes_opens_pages() {
    if !ready() || !tools() { return; }
    let data = save_disk("nolinks", 1024);
    let mut d = desk_with("nolinks", &data, &[("/home/b.html", b"<p>words"), ("/axiom/b", b"xdg-open https://example.com/\necho gave $?\n")]);
    d.terminal("b u s y b o x spc s h spc slash a x i o m slash b");
    shows(&mut d, "Terminal", &["Nothing here opens web pages. Brave comes with AXIOM's full image.", "gave 3"], &draw::MONO);
    d.keys("alt+f4");
    d.menu(FILES);
    shows(&mut d, "Files", &["b.html"], &draw::UI);
    let (x, y) = shown(&d.r.picture(), "b.html", &draw::UI).unwrap();
    d.r.click(x as u32 - 6, y as u32 + 10, 2);
    while !d.r.windows().unwrap().iter().any(|w| w.contains(" front ") && w.contains(" notes ")) { d.r.wait("Notes"); }
    d.menu(0);
    d.off("turning off after Notes");
    let _ = fs::remove_file(data);
}
/// A browser that was opened by a link isn't ended by what ends the program that had the link: Control and C, its Terminal, or a terminal that another program made for it.
#[test]
fn what_a_link_opened_stays() {
    if !ready() || !tools() { return; }
    let data = save_disk("stays", 4096);
    let script = fs::read("/usr/bin/script").ok();
    if script.is_none() { println!("SKIPPED: script is missing, so only Terminal is tried"); }
    let mut more: Vec<(&str, &[u8])> = vec![("/axiom/b", b"xdg-open https://one\n[ -e /axiom/script ] && /axiom/script -qec 'xdg-open https://two' /dev/null\nbusybox sleep 1000\n")];
    if let Some(s) = &script { more.push(("/axiom/script", s)); }
    let mut d = desk_with("stays", &data, &lent(&hearing(&more)));
    let n = 1 + script.is_some() as usize;
    d.terminal("b u s y b o x spc s h spc slash a x i o m slash b");
    d.has_windows("Hello", n);
    // The Terminal is behind them, and larger.
    d.r.click(300, 400, 1);
    d.r.until_line(|w| w.contains(" front ") && w.contains(" term "), "the Terminal in front");
    d.keys("ctrl+c");
    d.r.until_waits();
    d.has_windows("Hello", n);
    d.keys("alt+f4");
    d.has_windows("Terminal", 0);
    d.r.pass(500, "a program that is told to end needs a moment for it, and nothing says that none was told");
    d.has_windows("Hello", n);
    d.menu(0);
    d.off("turning off after all that");
    let _ = fs::remove_file(data);
}

const COLOURS: [(&str, &str); 3] = [("/axiom/page.html", "<!doctype html><title>A page</title><body style='background: #14a03c'>"), ("/axiom/www/one.html", "<!doctype html><title>One</title><body style='background: #a01478'>"), ("/axiom/www/two.html", "<!doctype html><title>Two</title><body style='background: #7814a0'>")];
/// With Brave closed a link opens it, and with Brave open it comes as another page in the same window, from the same program.
#[test]
fn a_link_opens_in_brave() {
    let data = save_disk("bravelink", 4096 * 128);
    const COUNT: &str = "n=0; for p in /proc/[0-9]*; do busybox tr '\\0' ' ' < $p/cmdline 2> /dev/null | busybox grep '^/apps/brave/[^ ]*/brave ' | busybox grep -qv -e --type= && n=$((n + 1)); done; echo $n programs >> /home/many\n";
    let first = "busybox httpd -p 8000 -h /axiom/www\nx-www-browser http://127.0.0.1:8000/one.html\necho first gave $? >> /home/many\n";
    let second = format!("{COUNT}xdg-open http://127.0.0.1:8000/two.html\necho second gave $? >> /home/many\nbusybox sleep 4\n{COUNT}echo done >> /home/many\n");
    let more = [&COLOURS[..], &[("/axiom/b", first), ("/axiom/c", &second), ("/axiom/e", "xdg-open http://127.0.0.1:8000/one.html\n")]].concat();
    let Some(mut d) = desk_with_apps("bravelink", &data, &more) else { return };
    let run = |d: &mut Desk, what: &str| { d.keys("ctrl+alt+t"); d.r.until_waits(); d.keys(&format!("b u s y b o x spc s h spc slash a x i o m slash {what} ret")); };
    let begun = Instant::now();
    run(&mut d, "b");
    while !mostly(&mut d, [0xA0, 0x14, 0x78]) { d.r.wait("the first page"); }
    println!("the first link after {:?}", begun.elapsed());
    keep_picture(&mut d, "link-first");
    let begun = Instant::now();
    run(&mut d, "c");
    while !mostly(&mut d, [0x78, 0x14, 0xA0]) { d.r.wait("the second page"); }
    println!("the second link after {:?}", begun.elapsed());
    keep_picture(&mut d, "link-second");
    d.r.until_line(|w| w.contains(" term ") && w.ends_with("\" waits"), "the second script to be through");
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" term ") && w.ends_with("\" waits")).count() != 2 { d.r.wait("the second script to be through"); }
    let all = d.r.windows().unwrap();
    assert_eq!(all.iter().filter(|w| w.contains(" program ")).count(), 1, "{all:?}");
    // It lies in front of the Terminal now, or a person whose program covers it would see nothing. So it does after it was put away.
    let in_front = |d: &mut Desk| { d.r.until_line(|w| w.contains(" front ") && w.contains(" program "), "Brave in front"); };
    in_front(&mut d);
    d.put_away("Two");
    run(&mut d, "e");
    while !mostly(&mut d, [0xA0, 0x14, 0x78]) { d.r.wait("the first page again"); }
    in_front(&mut d);
    d.menu(0);
    d.off("turning off with Brave open");
    let t = inside_with("bravelink2", "cat /home/many\n", &[], Some(&data));
    has(&t, &["first gave 0\n1 programs\nsecond gave 0\n1 programs\ndone\n"]);
    let _ = fs::remove_file(data);
}
/// One page with a coloured square in its middle.
fn small_pdf() -> Vec<u8> {
    let draws = "0.078 0.627 0.235 rg 50 50 300 300 re f";
    let parts = ["<< /Type /Catalog /Pages 2 0 R >>".to_string(), "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(), "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R >>".into(), format!("<< /Length {} >>\nstream\n{draws}\nendstream", draws.len())];
    let (mut b, mut at) = (String::from("%PDF-1.4\n"), Vec::new());
    for (i, p) in parts.iter().enumerate() { at.push(b.len()); b += &format!("{} 0 obj\n{p}\nendobj\n", i + 1); }
    let table = b.len();
    b += "xref\n0 5\n0000000000 65535 f \n";
    for a in at { b += &format!("{a:010} 00000 n \n"); }
    (b + &format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n")).into_bytes()
}
/// With a double-click in Files, as a page is opened too.
#[test]
fn brave_shows_a_pdf() {
    if !ready() { return; }
    let data = save_disk("bravepdf", 4096 * 128);
    let pdf = String::from_utf8(small_pdf()).unwrap();
    let Some(mut d) = desk_with_apps("bravepdf", &data, &[("/home/a.pdf", &pdf)]) else { return };
    d.menu(FILES);
    shows(&mut d, "Files", &["a.pdf"], &draw::UI);
    let (x, y) = shown(&d.r.picture(), "a.pdf", &draw::UI).unwrap();
    d.r.click(x as u32 - 6, y as u32 + 10, 2);
    while !mostly(&mut d, [0x14, 0xA0, 0x3C]) { d.r.wait("the square in the PDF"); }
    keep_picture(&mut d, "brave-pdf");
    d.menu(0);
    d.off("turning off after the PDF");
    let _ = fs::remove_file(data);
}
/// A disc with apps, as `--iso` with `--apps` makes it, as a CD and as a stick.
#[test]
fn a_full_disc_has_its_apps() {
    if !ready() { return; }
    let iso = temp("fulldisc.iso");
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    axiom_host::make_iso_with(&iso, &[], "With it: With an icon 1\n", stand_in("first", "With an icon", "", Some(0xFFFF_8000), &hello).into_iter().collect()).unwrap();
    for how in ["cd", "stick"] {
        let data = save_disk(&format!("fulldisc{how}"), 1024);
        let c = axiom_host::computer_on(axiom_host::Net::Closed, &iso, Some(&data)).unwrap();
        let mut d = desk_of(if how == "cd" { c } else { as_stick(&c) }, Some("yes"), &format!("fulldisc{how}"), &["-no-reboot"]);
        d.appears(1);
        d.r.click(58, 776, 1);
        // `programs/` is on a disc too, so how many lines there are depends on this computer. The apps are at the top.
        let (x, y) = d.r.find([0xFF, 0x80, 0]);
        d.r.click(x as u32 + 60, y as u32 + 10, 1);
        d.r.until_window("Hello");
        d.menu(0);
        d.off("its menu turns it off");
        let _ = fs::remove_file(data);
    }
    let _ = fs::remove_file(iso);
}
/// The real one: `cargo run -- --iso FILE --apps` first. On a fresh save disk and without a network both apps open, and show what they should.
#[test]
#[ignore = "by hand: AXIOM_FULL=the full image, and AXIOM_PICTURES=folder; AXIOM_HOW=stick for a stick"]
fn a_full_image_shows_brave_and_the_launcher() {
    let iso = PathBuf::from(std::env::var_os("AXIOM_FULL").expect("say where the image is, with AXIOM_FULL"));
    let data = save_disk("fullimage", 256 << 10);
    let c = axiom_host::computer_on(axiom_host::Net::None, &iso, Some(&data)).unwrap();
    let begun = Instant::now();
    let mut d = desk_of(if std::env::var_os("AXIOM_HOW").is_some_and(|h| h == "stick") { as_stick(&c) } else { c }, Some("yes"), "fullimage", &["-no-reboot"]);
    d.appears(1);
    println!("the desktop is there after {:?}", begun.elapsed());
    let top = 720 - 32 * (d.lines() - 1);
    keep_picture(&mut d, "full-menu");
    d.r.click(75, top, 1);
    while cards(&mut d) != [0, 1, 2, 3, 4, 5] { d.r.wait("the launcher's list of apps"); }
    d.r.click(58, 776, 1);
    d.r.click(75, top + 32, 1);
    while !d.r.windows().unwrap().iter().any(|w| w.contains("Brave\"")) { d.r.wait("Brave's window"); }
    d.r.pass(6000, "the picture is for a person, and should show the whole page");
    keep_picture(&mut d, "full-brave");
    println!("{:?}", d.r.windows());
    d.menu(0);
    d.off("its menu turns it off");
    println!("{}", inside_with("fullimage2", "busybox du -sk /home /home/.config /var/tmp/cache\nbusybox df /home\n", &[], Some(&data)));
    let _ = fs::remove_file(data);
}
/// What Brave keeps says that it is open. After AXIOM lost its power that is no longer so.
#[test]
fn brave_opens_after_a_hard_end() {
    let data = save_disk("bravehard", 4096 * 128);
    for start in ["first", "second"] {
        let Some(mut d) = desk_with_apps("bravehard", &data, &COLOURS) else { return };
        d.menu(BRAVE);
        while !d.r.windows().unwrap().iter().any(|w| w.contains(" program ")) { d.r.wait("Brave's window"); }
        d.r.pass(3000, "Brave drops what is typed while its address bar isn't ready, and never says when it is");
        keep_picture(&mut d, &format!("hard-{start}"));
        to_the_page(&mut d);
        if start == "first" { d.r.pass(6000, "AXIOM saves every few seconds, and says nothing when it has"); }
        let _ = d.c.kill();
        let _ = d.c.wait();
        if start == "first" {
            // The lock has to be there for the second start to mean anything. Looked for in a copy, or that look would be an ordinary start and end in between.
            let copy = temp("bravehard-copy.img");
            fs::copy(&data, &copy).unwrap();
            has(&inside_with("bravehard2", "busybox find /home -name 'Singleton*'\n", &[], Some(&copy)), &["SingletonLock"]);
            let _ = fs::remove_file(copy);
        }
    }
    let _ = fs::remove_file(data);
}
/// The way of a real link: the launcher's own library looks for a browser. There is no network here, so the page itself never comes.
#[test]
fn a_link_in_the_launcher_opens_in_brave() {
    let data = save_disk("launchlink", 4096 * 128);
    let Some(mut d) = desk_with_apps("launchlink", &data, &[]) else { return };
    if !fast() { return println!("SKIPPED: without KVM the launcher is too slow for a click"); }
    d.menu(LAUNCHER);
    while cards(&mut d) != [0, 1, 2, 3, 4, 5] { d.r.wait("the launcher's list of apps"); }
    // GitHub, in the line at the bottom.
    d.r.tap(1096, 732);
    // Its title says where it went. Opened without the address it would show something of its own.
    while !d.r.windows().unwrap().iter().any(|w| w.contains("\"github.com - Brave\"")) { d.r.wait("Brave with the address of the link"); }
    d.r.pass(4000, "the picture for a person should show what Brave makes of it");
    keep_picture(&mut d, "launcher-link");
    println!("{:?}", d.r.windows());
    d.menu(0);
    d.off("turning off with both open");
    let _ = fs::remove_file(data);
}

/// A program may bring its own window to the front, once for each key or click: two that always want to be there don't fight without end.
#[test]
fn programs_come_forward() {
    if !ready() { return; }
    let data = save_disk("forward", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let mut d = desk_with("forward", &data, &[("/axiom/hello-x", &hello), ("/axiom/f", b"/axiom/hello-x --forward One 300 &\n/axiom/hello-x --forward Two 170 &\nwait\n")]);
    d.terminal("b u s y b o x spc s h spc slash a x i o m slash f");
    for w in ["One", "Two"] { d.r.until_window(w); }
    d.keys("ctrl+alt+t");
    let both = |d: &mut Desk| { let all = d.r.windows().unwrap(); all[all.len() - 2..].iter().all(|w| w.contains(" program ")) };
    while !both(&mut d) { d.r.wait("both programs in front of the new Terminal"); }
    d.r.pass(1000, "each has asked some times more, and nothing tells when it has given up");
    let before = d.r.windows();
    // More than once, because they would take turns. Each has a rhythm of its own, or the same one would always be the last.
    for _ in 0..8 { d.r.pass(130, "nobody has pressed anything, so nothing may move"); assert_eq!(d.r.windows(), before); }
    d.menu(0);
    d.off("turning off with both there");
    let _ = fs::remove_file(data);
}
/// A program that comes forward while it waits for a file brings its box along, and the box is what a person sees and types into.
#[test]
fn a_box_comes_forward_with_its_program() {
    if !ready() { return; }
    let data = save_disk("forwardbox", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let mut d = desk_with("forwardbox", &data, &[("/axiom/hello-x", &hello)]);
    d.terminal("slash a x i o m slash h e l l o minus x spc minus minus f o r w a r d spc shift+t h r e e spc 2 0 0 spc b o x");
    d.r.until_window("Three");
    box_opens(&mut d, 1);
    d.keys("ctrl+alt+t");
    let top = |d: &mut Desk| { let all = d.r.windows().unwrap(); (all[all.len() - 2].clone(), all[all.len() - 1].clone()) };
    loop { let (below, front) = top(&mut d); if below.contains("\"Three\"") && front.contains(" files ") { break; } d.r.wait(&format!("the program in front of the new Terminal, and its box in front of it, not {below} and {front}")); }
    // The next key is the box's: it goes.
    d.keys("esc");
    while d.r.windows().unwrap().iter().filter(|w| w.contains(" files ")).count() != 1 { d.r.wait("the box to go"); }
    d.menu(0);
    d.off("turning off with the program there");
    let _ = fs::remove_file(data);
}
/// A window that is larger than the screen gets as large as can be seen, wherever it was before, and hears of it. One that says it must be larger gets its way.
#[test]
fn a_window_fits_the_screen() {
    if !ready() || !tools() { return; }
    let data = save_disk("fits", 1024);
    let hello = fs::read(axiom_host::HELLO_X).unwrap();
    let mut d = desk_on(axiom_host::Net::Closed, "fits", Some(&data), &[("/axiom/hello-x", &hello), ("/axiom/a", b"/axiom/hello-x --fits\n")], &["-no-reboot"]);
    d.appears(1);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    // Between the title at the top and the bar at the bottom, 1280 by 800.
    let until = |d: &mut Desk, w: u32, h: u32| loop { let n = in_front(d, "fits"); if (n[2], n[3]) == (w, h) { return n; } d.r.wait(&format!("a window of {w} by {h}")); };
    let whole = [0, 38, 1280, 712];
    assert_eq!(until(&mut d, 1280, 712), whole);
    keep_picture(&mut d, "fits");
    // Its last dot is on the screen, and is its own.
    d.r.click(1279, 749, 1);
    d.keys("s");
    let small = until(&mut d, 300, 200);
    assert_eq!(small[..2], whole[..2], "one that gets smaller stays where it is");
    // Somebody takes it to the lower right corner by its title, and it grows there.
    d.r.drag((150, 20), (1080, 500), Duration::from_millis(100));
    let there = until(&mut d, 300, 200);
    assert!(there[0] > 900 && there[1] > 500, "it wasn't moved: {there:?}");
    // Now partly off the screen. What was pushed off stays off: it comes back by as much as it grows, and not at all while a button is held in it.
    d.r.drag((there[0] + 150, there[1] - 18), (1250, 300), Duration::from_millis(100));
    let off = until(&mut d, 300, 200);
    assert!(off[0] + 300 > 1340, "it isn't over the edge: {off:?}");
    d.keys("l");
    assert_eq!(until(&mut d, 340, 240)[..2], [off[0] - 40, off[1]]);
    d.keys("s");
    until(&mut d, 300, 200);
    d.r.point(off[0] + 10, off[1] + 50);
    d.r.button("left", true);
    d.keys("l");
    assert_eq!(until(&mut d, 340, 240)[..2], [off[0] - 40, off[1]], "it ran away from the button");
    d.r.button("left", false);
    // Whole on the screen again, so that it has nothing to stay off with.
    d.r.drag((1100, 300), (800, 400), Duration::from_millis(100));
    assert!(until(&mut d, 340, 240)[0] < 900);
    d.keys("g");
    assert_eq!(until(&mut d, 1280, 712), whole);
    // It asks for what it can't get and has the size already.
    d.keys("g");
    d.keys("k");
    let tall = until(&mut d, 1100, 750);
    assert_eq!(tall[1], 38, "its title has to stay where a mouse gets to it");
    d.menu(0);
    d.off("turning off with a large window");
    let t = String::from_utf8(kept("fits2", "/home/fits", &data)).unwrap();
    let said: Vec<&str> = t.lines().skip_while(|l| *l != "size 1280 712").collect();
    let mut once = said.clone();
    once.dedup();
    assert_eq!(once, ["size 1280 712", "click 1279 711", "size 300 200", "size 340 240", "size 300 200", "click 50 50", "size 340 240", "size 1280 712", "size 1100 750"], "{t}");
    assert!(said.iter().filter(|l| **l == "size 1280 712").count() >= 3, "it wasn't told that nothing changed: {t}");
    let _ = fs::remove_file(data);
}

// ---- LibreOffice (46) ----
const SOFFICE: &str = "/usr/lib/libreoffice/program/soffice";
/// LibreOffice as this computer has it, for a disk. It isn't by this project, and nobody has to have it, so it may be missing even with `AXIOM_NO_SKIP`. Its two kinds of typefaces belong to its
/// package. Nothing else is brought along here: what GTK needs has to come by itself.
fn office() -> Option<axiom_host::image::Files> {
    let folders = ["/usr/lib/libreoffice", "/etc/libreoffice", "/usr/share/fonts/truetype/liberation", "/usr/share/fonts/truetype/libreoffice"];
    if let Some(f) = folders.iter().chain(&["/usr/lib/libreoffice/program/soffice.bin", "/usr/lib/libreoffice/program/libswlo.so", "/usr/lib/libreoffice/program/libsclo.so"]).find(|f| !Path::new(f).exists()) { println!("SKIPPED: LibreOffice is missing: {f}"); return None; }
    if !fast() { println!("SKIPPED: without KVM LibreOffice takes too long to start"); return None; }
    let mut all = axiom_host::image::Files::new();
    for at in folders { axiom_host::image::add_tree(&mut all, Path::new(at), at).unwrap(); }
    Some(all)
}
/// What this computer's LibreOffice makes of a file, without a window and with settings of its own: never those of whoever runs the tests.
fn office_here(name: &str, bytes: &[u8], ending: &str, to: &str) -> Vec<u8> {
    let at = temp(&format!("office-{name}"));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(at.join("out")).unwrap();
    let from = at.join(format!("it.{ending}"));
    fs::write(&from, bytes).unwrap();
    let o = Command::new("timeout").args(["-k", "5", "120", SOFFICE, "--headless", "--norestore", &format!("-env:UserInstallation=file://{}/own", at.display()), "--convert-to", to, "--outdir"]).arg(at.join("out")).arg(&from)
        .env_clear().env("PATH", "/usr/bin:/bin").env("HOME", &at).env("SAL_USE_VCLPLUGIN", "svp").output().unwrap();
    let got = fs::read(at.join("out").join(format!("it.{}", to.split(':').next().unwrap())));
    let _ = fs::remove_dir_all(&at);
    got.unwrap_or_else(|e| panic!("this computer's LibreOffice can't read {name}: {e}\n{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}
fn office_desk(name: &str, data: &Path, script: &str, more: &[(&str, &[u8])]) -> Option<Desk> {
    let mut all = office()?;
    all.insert("/axiom/a".into(), script.as_bytes().to_vec());
    for (at, b) in more { all.insert(at.to_string(), b.to_vec()); }
    let extra: Vec<(&str, &[u8])> = all.iter().map(|(n, b)| (n.as_str(), &b[..])).collect();
    let mut d = desk_on(axiom_host::Net::Closed, name, Some(data), &extra, if std::env::var_os("AXIOM_READ_ALL").is_some() { &["-no-reboot", "-m", "3072"] } else { &["-no-reboot"] });
    d.appears(1);
    d.terminal("slash a x i o m slash s h e l l spc slash a x i o m slash a");
    Some(d)
}
/// Waits until this window is in front and drawn, and gives its place and size. A program hears nothing in a window that it hasn't drawn yet: it is black until then, and nobody would click there.
fn in_front(d: &mut Desk, title: &str) -> [u32; 4] {
    loop {
        let l = d.r.until_window(title);
        if l.contains(" front ") {
            let n: Vec<u32> = l.split(' ').filter_map(|n| n.parse().ok()).collect();
            // Near its lower edge, where there is no text. The list of windows is ahead of the screen.
            d.r.settle(title);
            if d.r.colour((n[1] + n[3] / 2) as usize, (n[2] + n[4] - 4).min(799) as usize) != [0; 3] { return [n[1], n[2], n[3], n[4]]; }
        }
        d.r.wait(&format!("{title} in front, and drawn"));
    }
}
/// Presses a key that shows something and changes nothing, until LibreOffice reacts to it, and then goes back to the beginning. While it starts, it forgets what is typed, on Linux too, although all of its
/// window is there.
fn listens(d: &mut Desk, title: &str, key: &str) {
    // What lies below its toolbars. A line that blinks is no answer.
    let look = |d: &mut Desk, r: [u32; 4]| -> Vec<u8> { let p = d.r.picture(); (r[1] + 170..r[1] + 400).flat_map(|y| (r[0]..r[0] + r[2] - 80).map(move |x| ((y * 1280 + x) * 3) as usize)).map(|i| p[i + 1]).collect() };
    let other = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 8).count() > 60;
    loop {
        let r = in_front(d, title);
        let before = look(d, r);
        let mut until = |keys: &str, moved: bool| {
            d.keys(keys);
            let end = Instant::now() + limit() / 10;
            while Instant::now() < end { if other(&before, &look(d, r)) == moved { return true; } d.r.wait(&format!("an answer to {keys} in {title}")); }
            false
        };
        if until(key, true) && until("ctrl+home", false) { return; }
    }
}
/// LibreOffice's first window has a box in front of it that says something about the day.
fn past_the_tip(d: &mut Desk) { in_front(d, "Tip of the Day"); d.keys("ret"); }
/// A new text and a new table, and a Word file from Linux: typed, changed, saved and closed as a person does it, and then read by this computer's LibreOffice.
#[test]
fn libreoffice_saves_a_text_and_a_table() {
    if !ready() || !tools() || office().is_none() { return; }
    let word = office_here("word", b"One line.\nAnother line.\n", "txt", "docx");
    let data = save_disk("office", 64 << 10);
    let script = format!("for what in --writer --calc /home/word.docx; do /bin/sh {SOFFICE} $what; echo gave $?; done > /home/said 2>&1\n");
    let Some(mut d) = office_desk("office", &data, "busybox sh /axiom/all\n", &[("/axiom/all", script.as_bytes()), ("/home/word.docx", &word)]) else { return };
    past_the_tip(&mut d);
    in_front(&mut d, "Untitled 1 — LibreOffice Writer");
    d.keys("shift+h e l l o spc t h e r e");
    d.keys("ctrl+s");
    // The box wants to be larger than the screen. All of it has to be where a mouse gets to.
    let [x, y, w, h] = in_front(&mut d, "Save");
    keep_picture(&mut d, "office-save");
    assert!(x + w <= 1280 && y >= 34 && y + h <= 754, "a part of the box can't be reached: {x} {y} {w} {h}");
    d.keys("m i n e");
    d.r.click(x + w - 50, y + h - 24, 1);
    in_front(&mut d, "mine.odt — LibreOffice Writer");
    keep_picture(&mut d, "office-text");
    d.keys("alt+f4");
    // Three programs in one start of AXIOM: each has the time that a test usually has for itself.
    d.r.end = Instant::now() + limit();
    listens(&mut d, "Untitled 1 — LibreOffice Calc", "right");
    d.keys("4 0 ret 2 ret equal a 1 shift+equal a 2 ret");
    d.keys("ctrl+s");
    in_front(&mut d, "Save");
    d.keys("s u m s ret");
    in_front(&mut d, "sums.ods — LibreOffice Calc");
    keep_picture(&mut d, "office-table");
    d.keys("alt+f4");
    d.r.end = Instant::now() + limit();
    listens(&mut d, "word.docx — LibreOffice Writer", "shift+end");
    d.keys("shift+n e w spc");
    d.keys("ctrl+s");
    in_front(&mut d, "Confirm File Format");
    d.keys("ret");
    in_front(&mut d, "word.docx — LibreOffice Writer");
    // Nothing is left to save, or it would ask.
    d.keys("alt+f4");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off after LibreOffice");
    let said = String::from_utf8(kept("office-said", "/home/said", &data)).unwrap();
    assert_eq!(said.matches("gave 0\n").count(), 3, "{said}");
    let [mine, sums, new] = ["mine.odt", "sums.ods", "word.docx"].map(|n| kept(&format!("office-{n}"), &format!("/home/{n}"), &data));
    let text = |name: &str, b: &[u8], ending: &str| String::from_utf8(office_here(name, b, ending, "txt:Text")).unwrap().trim_start_matches('\u{feff}').trim_end().to_string();
    assert_eq!(text("mine", &mine, "odt"), "Hello there");
    assert_eq!(text("new", &new, "docx"), "New One line.\nAnother line.");
    assert_eq!(String::from_utf8(office_here("sums", &sums, "ods", "csv")).unwrap(), "40\n2\n42\n");
    // Not only its value: a flat file shows the formula.
    let flat = String::from_utf8(office_here("sums-flat", &sums, "ods", "fods")).unwrap();
    assert!(flat.contains("table:formula=\"of:=[.A1]+[.A2]\"") && flat.contains("office:value=\"42\""), "the formula is gone");
    let _ = fs::remove_file(data);
}
/// The save disk has no room for the changed document, nor for LibreOffice's own settings. It says so, and the old one is there to the byte afterwards.
#[test]
fn a_full_disk_keeps_the_old_document() {
    if !ready() || !tools() || office().is_none() { return; }
    let word = office_here("full-word", b"One line.\nAnother line.\n", "txt", "docx");
    let data = save_disk("officefull", 2048);
    // Half of the disk can be used, 1,020 KB. The document is on the disk before that is full.
    with_files("officefull1", "cp /t/word /home/word.docx\n", &[("/t/word", &word)], Some(&data));
    let fill = "dd if=/dev/urandom of=/home/filler bs=1024 count=$(($(df -k /home | tail -1 | awk '{print $4}') - 2)) 2> /dev/null\n";
    let Some(mut d) = office_desk("officefull", &data, &format!("busybox sh /axiom/fill\n/bin/sh {SOFFICE} /home/word.docx 2> /tmp/said\n"), &[("/axiom/fill", fill.as_bytes())]) else { return };
    d.said("] the save disk is full", 1);
    in_front(&mut d, "The save disk is full");
    d.keys("ret");
    past_the_tip(&mut d);
    listens(&mut d, "word.docx — LibreOffice Writer", "shift+end");
    d.keys("shift+n e w spc");
    d.keys("ctrl+s");
    in_front(&mut d, "Confirm File Format");
    d.keys("ret");
    in_front(&mut d, "word.docx — LibreOffice Writer");
    keep_picture(&mut d, "office-full");
    d.keys("alt+f4");
    d.r.until_waits();
    d.menu(0);
    d.off("turning off with a full disk");
    assert!(kept("officefull2", "/home/word.docx", &data) == word, "the old document isn't what it was");
    let _ = fs::remove_file(data);
}
