# AXIOM build 0002

- Made: 2027-01-02 15:22 UTC
- Commit: ada442b5ad6d84fdf15650bfcbdac9ef1c673974
- Commit date: 2027-01-02 15:14 UTC
- Branch: dev
- Latest change: Merge spec-08-stage-1: a small 32-bit Linux program runs
- Built with: rustc 1.98.1 (48a229cea 2026-09-01)
- Checked with: QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)
- BusyBox: 1:1.36.1-6ubuntu3.1
- Brave: not on this disc. AXIOM gets it from brave.com when somebody asks for it

## The latest change

    Merge spec-08-stage-1: a small 32-bit Linux program runs
    
    And two old holes are closed, through which any program could stop AXIOM or get the kernel's rights.
    
    Claude-Session: https://claude.ai/code/session_016YiKAJ1JX338JdKURDwVpX
    
## Changes since build 0001

    b4c298e 2027-01-02 08: stage 1 is built: a small 32-bit Linux program runs
    bfb1304 2027-01-02 A program could get the kernel's rights, and what the review found
    659765e 2027-01-02 08: 32-bit Linux programs that bring everything along can start
    82a5660 2027-01-02 08: the older door into the kernel, and 32-bit code
    975b943 2027-01-02 08: two small 32-bit programs for the tests
    8957aa4 2027-01-02 08: what stage 1 can do, and what goes round the filters
    5466bb7 2027-01-02 A program could stop AXIOM with one flag
    4ab92d7 2027-01-02 46: too much memory goes in eight hours, and that waits for 40
    ae24563 2027-01-02 46: eight hours in Brave, and what they showed
    7fdc4a1 2027-01-02 Bring in dev: specs 112 to 119
    4e00b5c 2027-01-02 10: with little waiting, a sound's place is hardly behind
    f9f2781 2027-01-01 46, 10: the sound's place moves evenly, and films lose few pictures
    bf7bfb7 2027-01-01 Nova's v0.1 is being built, as the owner said
    7d8900d 2027-01-01 Nova's website is thenovalang.org
    ef6cbf8 2027-01-01 119: the finder is asked too, Nova starts beside the first prompt, tests without it
    c9c2fd0 2027-01-01 119: Nova is a project of its own; here stays what ties it into AXIOM
    061076a 2027-01-01 nova/ is ignored: the language has a repository and a website of its own
    1be870e 2027-01-01 118: still being designed, so nobody starts on it yet
    c3e784a 2027-01-01 118: the plan mended after a second reading: menu lines, keys typed ahead, a library's source
    ee48e15 2027-01-01 118: a plan for building it, in 16 tasks
    64349da 2027-01-01 Specs 118 and 119: mended after the second reader; the start file tried again here and in AXIOM
    f9b5b47 2027-01-01 Spec 118: when bash really waits, and what the tests see
    4171df4 2027-01-01 Specs 118 and 119: mended after one reader each; bash keeps its own prompt on an inner terminal
    6517cf6 2027-01-01 Specs 118 and 119, drafts: bash in the shell, and Nova, AXIOM's own language
    95b5ecc 2027-01-01 46: a film passes on a fast core, and fails on a slow one
    1e34cf8 2027-01-01 46: the pointer doesn't lie over the colour that is looked at
    314c224 2027-01-01 Specs 51 and 117, roadmap: what can't be kept or known, and where 113 to 116 meet
    2986c10 2027-01-01 What the readers of 112 to 117 found
    f8ebe37 2027-01-01 Spec 117: mended after a second reader
    fe6f6fe 2027-01-01 Spec 113: mended after a second reader
    84664d8 2027-01-01 Specs 13, 19, 31, 33 and 56: say what 114 and 116 take over
    f281bfa 2027-01-01 Spec 115: mended after a second reader
    40ec9e4 2027-01-01 Spec 116: mended after a second reader
    c52e332 2027-01-01 Spec 114: mended after a second reader
    80a41e1 2027-01-01 Spec 112: mended after a second reader
    f310ff5 2027-01-01 Spec 113: mended after a first reader
    3fc818b 2027-01-01 Spec 116: mended after a first reader
    c1b657e 2027-01-01 Spec 112: mended after a first reader
    1cecc13 2027-01-01 Specs 114, 115 and 117: mended after a first reader
    6cf5887 2027-01-01 Specs 112 to 117: what programs asked for and didn't get, and what builders lack
    0abf5c0 2027-01-01 46: what the review found in a day in Brave
    0a6348b 2027-01-01 46: a day in Brave, what was measured
    a5aa34b 2027-01-01 46: eight hours in Brave
    dad7ef5 2027-01-01 desktop: draw a window's shadow only where it is seen
    5ead91b 2027-01-01 xserver: a bubble that goes gives the keyboard back
    47349b8 2027-01-01 46: a day in Brave, measured by hand
    82d039f 2027-01-01 46: what a day in Brave has to show
    a1a77af 2027-01-01 What the tests with every file read at the start showed
    c8a2edb 2027-01-01 AXIOM's files beside a disc are private, and a test of what stays of Brave
    660dcf9 2027-01-01 A test that fills the memory no longer lists what it deletes
    fad4aca 2027-01-01 The papers say how a person gets Brave
    491d9f9 2027-01-01 save-build.sh makes a disc from which Brave can be installed
    107e28a 2027-01-01 A normal start and a disc let people install Brave
    15a5a4f 2027-01-01 Get Brave from its makers in a window
    58bd413 2027-01-01 Check who signed a list of packages
    81c58a3 2027-01-01 A test of the sound device allows for what was played meanwhile
    7905afb 2027-01-01 A read of the terminal begins only in front
    4385286 2027-01-01 The papers say that Brave is out, and how it comes back
    b604829 2027-01-01 Brave goes until Brave Software has said yes
    1077ccb 2027-01-01 Brave's tests lie in a file of their own
    380456c 2027-01-01 Two tests no longer share a virtual computer's name
    98be1e9 2027-01-01 46, stage 8: a box for a file comes forward with its program
    d82223b 2027-01-01 46, stage 8: Brave and the launcher are there from the start
    2cd46ca 2027-01-01 A test of AppImages has time to see the second one wait
    d81d07b 2027-01-01 A test of Brave types the address again when its page took the first letters
    33b750b 2027-01-01 46, stage 8: an image with Brave on it says so and stays out of git
    ee0fbe1 2027-01-01 46, stage 8: what the review found
    daabd2a 2027-01-01 46, stage 8: the false apps are shown to the opener too
    6b043f7 2027-01-01 46, stage 8: an ISO file with the apps on it
    81196b2 2027-01-01 46, stage 8: links, pages and PDFs open in Brave
    18d2f7d 2027-01-01 46, stage 8: apps in the menu, with their icons
    28c40da 2027-01-01 46, stage 8: the launcher's recipe, and what the desktop is told about an app
    16e0b35 2027-01-01 46, stage 8: what it has to do
    de1e54b 2026-12-31 A test of the clipboard waits until what it pasted is seen
    e158e9d 2026-12-31 46, stage 7: nothing in Brave's container can lead the script to a file outside
    2b79b0e 2026-12-31 46, stage 7: Brave is built from its source, and --apps brings it along
    dd8226a 2026-12-31 46, stage 7: the contract for the Brave recipe
    96614c8 2026-12-31 A test of the picture reader no longer measures the computer
    80214c8 2026-12-31 A test keeps AXIOM busy for as long as it needs
    ecf9214 2026-12-31 46, stage 6: two tests that failed on a busy computer
    9b30816 2026-12-31 46, stage 6: LibreOffice does without RENDER too
    d740313 2026-12-31 Bring dev into 46, stage 6
    b165109 2026-12-31 46, stage 6: the papers
    ab1de0a 2026-12-31 46, stage 6: what the review and thirty deliberate mistakes found
    55419dd 2026-12-31 107, 108 and 110: what the last mending had left unclear
    1febc83 2026-12-31 46, stage 6: the Craft app's window now ends above the bar
    c171d97 2026-12-31 108 after a second reading by somebody new, and what was read when
    47fc33d 2026-12-31 106, 107, 109, 110 and 111 after a second reading by somebody new
    73ba195 2026-12-31 46, stage 6: LibreOffice opens, changes and saves a text and a table
    8547528 2026-12-31 Mend specs 106 to 111 after their first reading
    d760b20 2026-12-31 46, stage 6: what stops LibreOffice, and what will be built
    1dab2c2 2026-12-31 Six new specs, 106 to 111, from faults that no spec had taken on
    9bfff6f 2026-12-31 A test asks AXIOM again when it stays on after all
    96875dc 2026-12-30 46, stage 5: the launcher installs and starts a Craft app: the papers
    8c9ab90 2026-12-30 46, stage 5: a reason needs no rule for the program in front, and what an app writes is compared from its beginning
    9eb2975 2026-12-30 46, stage 5: mistakes that no test noticed
    0508a74 2026-12-30 46, stage 5: the app's tests click again when nothing came of a click for a long while
    89aab84 2026-12-30 46, stage 5: what a fresh reviewer found
    4fd9193 2026-12-30 46, stage 5: without KVM the app from the launcher is skipped, and the test says so
    be8cf37 2026-12-30 46, stage 5: the_launcher_installs, by hand on the real Internet, also with the network cut
    497eb7a 2026-12-30 46, stage 5: AniCraft opens and saves a picture, and an app that AXIOM closes has a reason
    efabde0 2026-12-30 46, stage 5: WIN_FOR says for which program a window is
    42343a4 2026-12-30 46, stage 5: whoever starts AppImages brings the library for sound along
    26efb8b 2026-12-30 46, stage 5: why an AppImage can't start is said in a window, too
    5d2c449 2026-12-30 46, stage 5: /axiom/file-box answers to zenity
    7c2ef5a 2026-12-30 46, stage 5: what the launcher needs to install and start an app: the contract
    e1b21b7 2026-12-30 46, stage 4b: madvise 11 takes back what nobody has got, too
    e4b95a7 2026-12-30 46, stage 4b: rooms, and Brave with its sandbox on: the papers
    584e53c 2026-12-30 46, stage 4b: a loader's name is looked up as it stands
    3ad1e68 2026-12-30 46, stage 4b: what two reviewers found
    2133d87 2026-12-30 46, stage 4b: the last mistakes that no test noticed
    b283e7c 2026-12-30 46, stage 4b: three more mistakes that no test noticed
    15af264 2026-12-30 46, stage 4b: three mistakes that no test noticed
    188696c 2026-12-30 46, stage 4b: a program that wants out of its rooms finds no way
    a312072 2026-12-30 46, stage 4b: Brave with its sandbox on, and what /proc says of its programs
    011817b 2026-12-30 46, stage 4b: /axiom/as-person starts a program as somebody who isn't the administrator
    28c0458 2026-12-30 46, stage 4b: rooms with a network of their own, in which there is nothing
    9f469a4 2026-12-30 46, stage 4b: rooms with process numbers of their own
    e4db4a7 2026-12-30 46, stage 4b: an empty root, and paths that say in which tree they are
    a3235c5 2026-12-30 46, stage 4b: user rooms, their maps, and rights for each thread
    9ec1754 2026-12-30 46, stage 4b: one folder and one mask for all who share them
    8577905 2026-12-30 46, stage 4a: what ran without KVM
    ed68e47 2026-12-30 46, stage 4a: what a reviewer found beside the filter
    52d92cf 2026-12-30 Many programs with thousands of filters may end at once, and a fact less depends on the Linux beside it
    8196560 2026-12-30 46, stage 4a: a program can put filters over its own calls
    4cf8060 2026-12-30 Two tests no longer fail on a slow computer
    a403bd6 2026-12-30 46, stage 4: the contracts anew, in two halves
    eea0ef7 2026-12-30 101, stage 2: what ran, and two checks more
    7f43de3 2026-12-30 What a fresh look at 101, stage 2 found
    e6fd938 2026-12-30 Tests ask AXIOM whether a click arrived, and wait until it is done with it
    2c0a109 2026-12-30 101, stage 1: a press stays where it was made
    30f59f8 2026-12-30 101, stage 1: the papers
    abc68ef 2026-12-30 101, stage 1: what the reviewer found
    5e0fb22 2026-12-30 101, stage 1: one test many times, and a click no longer overtakes a key
    17f7826 2026-12-30 101: what a fresh reader says about stages 1 and 2, and one fault of AXIOM's own
    78107d9 2026-12-30 46, stage 3: Brave shows a page, with its sandbox off
    71acc2e 2026-12-30 46, stage 3: the wheel's test told nothing after some turns, and a test that hangs leaves a picture
    a82f1e0 2026-12-30 46, stage 3: what a fresh reviewer found
    f1081b0 2026-12-30 46, stage 3: two more checks that deliberate mistakes asked for
    14d1375 2026-12-30 46, stage 3: the papers, and two mistakes the tests had missed
    df48115 2026-12-30 Merge dev into spec-46-stage-3: specs 97 to 105
    4802c7e 2026-12-30 46, stage 3: the old text stood there a second time
    200458c 2026-12-30 46, stage 3: what Brave needs to show a page
    484beec 2026-12-30 46, stage 3: what a fresh reader and Linux say about it
    98f06e7 2026-12-30 46, stage 3: what Brave needs for its window, written down
    a5f6b07 2026-12-30 97: only asking the network has a right of its own to set the clock
    5adbe88 2026-12-30 97 to 104: nobody waits for somebody who is stopped, and what a last look found
    77adcf3 2026-12-30 Merge dev into docs-97-to-105: stage 2 of 46 is built
    c3fb494 2026-12-30 99 and 48: mended after a second reading, and what was read is written down
    355b611 2026-12-30 97 and 100 to 104: mended after a second reading
    394ca9f 2026-12-30 98 and 105: mended after a second reading
    2f7bf8f 2026-12-30 103: DefWindowProc is in gui.rs
    abbce17 2026-12-30 The roadmap, the gates and the older specs know of 97 to 105
    4d26528 2026-12-30 Specs 97 to 105: mended after a first reading by five fresh agents
    d827e24 2026-12-30 46, stage 2: what a reviewer found, and the papers
    e53c21d 2026-12-30 Specs 97 to 105, and a stage in 48 for the kernel's heap
    c47ee2c 2026-12-30 The papers may have more than 99 parts
    cca8744 2026-12-30 46, stage 2: the ArtCraft launcher shows its window
    47f4b9e 2026-12-30 46, stage 2: the contract, mended by a fresh reader
    cd8f6c3 2026-12-30 Times far ahead aren't over
    23502f3 2026-12-30 Spec 46, stage 2: what the launcher's window needs
    93fc600 2026-12-30 The kit: what a second reviewer found
    36e083f 2026-12-30 35, stage 4: the guide shows an app of 29 lines, and a test uses it
    872079c 2026-12-30 35, stage 3: a kit for apps with a window
    e047d27 2026-12-30 Pictures: what a fresh reviewer found
    cffc167 2026-12-30 35, stage 2: a double-click opens a picture
    e3cbad8 2026-12-30 35, stage 1: PNG, JPEG, GIF and BMP are read as they are elsewhere
    4353db7 2026-12-30 Spec 35, stages 1 and 2: what a picture may take, and what damage means
    0290ba6 2026-12-30 Stopped groups cost little when many programs end, and are told as on Linux
    f6dcf40 2026-12-30 46, stage 1 is built: prctl. Many programs that end at once stop nobody
    eae3b97 2026-12-30 prctl does what it says, or is refused
    9125e20 2026-12-30 Spec 46, stage 1: what each request of prctl answers, before it is built
    0a02708 2026-12-29 AppImages: an ending one leaves the next alone, and `--to` fits the save disk
    825663b 2026-12-29 Spec 19 is built: .deb, .rpm and AppImages
    19c8be6 2026-12-29 Packages and AppImages: what a review found
    0ba3055 2026-12-29 AppImages start, from a folder that is gone afterwards
    ed1b26c 2026-12-29 .rpm packages open
    7789757 2026-12-29 Spec 19: what stages 3 and 4 are, before they are built
    c2bd8bc 2026-12-29 Spec 30 is built: letters, sizes, font files
    8c3b520 2026-12-29 Font files: what a review found
    d7a4656 2026-12-29 Spec 30: what stage 4 does a little differently
    aeef896 2026-12-29 Windows programs use font files
    142abe3 2026-12-29 A reader for TrueType files, for programs
    2ef9138 2026-12-29 Spec 30: what stage 4 is, before it is built
    716f01b 2026-12-29 Windows programs can tell which text is UTF-16
    591c82f 2026-12-29 Papers for text sizes: stage 3 of spec 30 is built
    5ab71f9 2026-12-29 In a Windows program each group of choices keeps its own
    3681348 2026-12-29 What a review of text sizes found, and keys for a slow Windows program
    ed71ccc 2026-12-29 Typing goes on where it was when a Windows program's dialog closes
    e6ea0e1 2026-12-29 Windows programs get text in the size, bold and slant they ask for
    ee37e50 2026-12-29 A Windows program's dialog closes when the program says so
    92156f0 2026-12-29 Spec 30: what stage 3 is, before it is built
    9a247ad 2026-12-29 Papers for the Settings window: spec 14 is built
    91cb9e4 2026-12-29 The attack test no longer hangs when its own size changes
    f4d5d31 2026-12-29 Settings window: what a fresh reviewer found
    07b7d52 2026-12-29 Settings window: time zone, clock and keyboard, with the mouse or with keys
    c5fe01b 2026-12-29 Settings: change one line of the file, and read the list of places
    4d672e7 2026-12-29 Seven more keyboards: French, Spanish, Portuguese, Italian, Swedish and Finnish, Danish, Norwegian
    83b42e9 2026-12-29 A test waits before it prints, so two programs no longer race
    4df1f09 2026-12-29 Spec 14: what stage 4 is, before it is built
    d630f29 2026-12-29 Keyboards: what a fresh reviewer found
    3281ef2 2026-12-29 Keyboards: tests for the start of an X11 program and for letters in two parts
    dae3dec 2026-12-29 Keyboards: the papers, and two checks for right Alt
    c6b32c4 2026-12-29 UK and German keyboards, for every kind of program
    8b3be70 2026-12-29 14: what a fresh reader found in stage 3
    4472d05 2026-12-29 14, stages 1 and 2: what a fresh reviewer found, and the papers
    f1f9a7c 2026-12-29 14, stage 2: Windows and DOS programs and services use local time
    315990d 2026-12-29 14, stage 1: the clock shows local time, and a zone can be chosen
    7006804 2026-12-29 14: what a fresh reader found in stages 1 and 2
    9b1eccc 2026-12-29 GitHub: install xclip, which a test of the X11 clipboard uses
    81a9f7e 2026-12-29 07 is built: X11 programs share the clipboard
    abe388a 2026-12-29 xserver: questions that are never answered keep nobody from asking
    c2c135e 2026-12-29 07, stage 3: what a fresh reader of the code found
    19b3fb9 2026-12-29 Tests: six mistakes in the clipboard's code that nothing noticed
    eb0819e 2026-12-29 Tests: xclip, GTK 3, GTK 4, Qt and Windows programs share the clipboard
    7fdd6b0 2026-12-29 xserver: one clipboard with everybody else, and XFIXES
    9c28f5c 2026-12-29 07: what a fresh reader found in stage 3
    5e2286b 2026-12-29 07: how X11 programs share the clipboard
    7ad23f8 2026-12-29 13 is built: one clipboard, selecting, and a box for files
    9ae3d73 2026-12-29 Long names, late pastes and a held key in the box for files
    5bca840 2026-12-29 What a reviewer found in the clipboard and the box for files
    97ddeab 2026-12-29 A person chooses the file that a program opens or saves
    7df7c5b 2026-12-29 Nobody but the job in front marks pastes, and texts stay while they are read
    fc8a7ca 2026-12-29 Windows programs share the clipboard, and their text boxes select
    4ec8597 2026-12-29 A file that is shown can't turn off the question before a paste
    ec68098 2026-12-29 Select, copy and paste in Terminal and Notes
    d93996e 2026-12-29 Selecting text in the terminal's and Notes' own code
    3667c0b 2026-12-29 One clipboard for all programs, and the command clip
    d1c5007 2026-12-29 13: the clipboard, as it can be built
    2b355f5 2026-12-29 STATUS: short parts of sound without a card
    2a86b76 2026-12-29 Nothing waits for sound any more
    6fb2887 2026-12-29 Tests of exact times stand a busy computer
    fc578d7 2026-12-29 Tunes made with Beep have no holes
    55d3834 2026-12-29 A trickle of sound takes nothing from others
    abf52b1 2026-12-29 Sound: what a fresh reader found
    3c6df11 2026-12-29 Linux programs are heard through ALSA
    fcc0e42 2026-12-29 10: Linux programs are heard through ALSA's own plugin
    3fb8955 2026-12-29 DOS programs can use the PC's speaker
    9b44b08 2026-12-29 Windows programs can play sound
    d0fb5b3 2026-12-29 10: how Windows and DOS programs make sound, as it can be built
    65a0093 2026-12-29 Programs can play sound
    c59bb7d 2026-12-29 The kernel can play a tone
    5b794c9 2026-12-29 10: as it can be built, and Linux programs too
    9e2674d 2026-12-29 GitHub ran every test of 9513f4f
    9513f4f 2026-12-29 What services print is written down early when it is much together
    241aeac 2026-12-29 26: what is built, what it costs and what is left
    b69d57e 2026-12-29 A program that finds no room for its first words never gets a turn
    ad05fc9 2026-12-29 26: a child that writes where its parent only read
    4e932d2 2026-12-29 Programs have the same pages of the files they run from
    1b26d38 2026-12-29 Starting a program from another takes no copy of its memory
    f9ce492 2026-12-29 A program that takes all memory hears that, and not that it did something wrong
    26bef91 2026-12-29 26: as it can be built
    f5d8033 2026-12-29 The kernel's clock no longer writes into a file that may only be read
    3b1dee0 2026-12-29 64: what a kernel that moves must not undo, and what the heap can't align
    78673f5 2026-12-29 64, stages 1 and 2: the papers
    23b9c78 2026-12-29 What a review of the kernel's limits found
    58d7cd1 2026-12-29 the_kernel_limits_itself: a copied slot, a forged one, and the kind of memory
    5179c64 2026-12-29 The heap's functions stay whole, and attack no longer depends on where memory ends
    bec248a 2026-12-29 The heap notices when it is damaged, and when something is given back twice
    ee8abee 2026-12-29 The kernel's code can't be written at its second address either, and programs can't ask where its tables are
    16e6230 2026-12-29 64: stages 1 and 2, as they can be built
    01cc87e 2026-12-28 rings: don't ask an older Linux about its own mistake
    59df6ea 2026-12-28 24: stage 4 is built, and with it the whole spec
    71261d4 2026-12-28 Every 18 lets a stopped program go on, a timer's too
    2d50739 2026-12-28 What a review of the timers found
    176be44 2026-12-28 rings: a fault with another signal waiting, whose place goes first, and signals from 32 on
    354400b 2026-12-28 Timers that send a signal, and who sent one
    bd4f955 2026-12-28 24: timers and who sent a signal, as Linux answers
    6b5d489 2026-12-28 63: the limits of stage 4 are built, and what they leave open
    8109004 2026-12-28 63: what a fresh reviewer found in the limits
    971f3ab 2026-12-28 63: a check that starting a program counts only what can be written
    c7d01e2 2026-12-28 A limit on memory that can be written also holds when a program starts
    9d28dac 2026-12-28 63: services are held to `memory` and `files`
    6ca7c4f 2026-12-28 An empty write makes no file longer
    6ac285b 2026-12-28 63: which limit a service's memory is
    2d4159a 2026-12-28 24: stage 3 is built, and what it leaves open
    078cc6e 2026-12-28 24: who takes all memory may not keep the others from opening files
    dd28698 2026-12-28 24: what a fresh look at the limits found
    5b2cf69 2026-12-28 24: mremap only makes larger what is there and one thing
    cec3e06 2026-12-28 24, stage 3: what a program may have
    969d711 2026-12-28 24: the spec says what limits do, and whom they count
    374a8b6 2026-12-28 24: the test program jobs leaves nothing behind
    a2f9170 2026-12-28 24, stages 1 and 2: the papers
    b707a94 2026-12-28 24: the shell hears of a program that ends before its line is all there
    a7878b3 2026-12-28 24: what a review and eighteen deliberate breaks found
    51700eb 2026-12-28 24, stage 2: Control+Z, and only the group in front reads the terminal
    f72fae8 2026-12-28 24, stage 1: programs stop and go on, and their parent hears of it
    a85ca95 2026-12-28 24: the spec says what Linux does, and brings AXIOM's shell along
    0ded659 2026-12-28 A pipe asks for memory before it grows
    4589dac 2026-12-28 04: a terminal is also refused when memory is already gone
    68703b8 2026-12-28 04: built, with the numbers of the last run
    74a447a 2026-12-28 04: what a fresh reviewer found in the terminals
    1fccace 2026-12-28 04: the papers, and the keeper of secrets comes after accounts
    3b6f434 2026-12-28 04: the test of full queues also notices a count that is missing
    03ba83e 2026-12-28 04, stage 2: size, signals, and whose terminal it is
    7834f2c 2026-12-28 04, stage 1: one program can be the terminal of another
    929dbb2 2026-12-28 04: the spec says what Linux does
    f577e1b 2026-12-28 A file copied onto itself stays
    4bda20d 2026-12-28 75, stage 1: no two files under one name for Windows programs
    59b4456 2026-12-28 75, stage 1 is built: names that aren't text stay what they are
    8e5718e 2026-12-28 75, stage 1: what the review found
    3b8fb28 2026-12-28 75, stage 1: Windows programs get odd variables, and old packages can go
    ea88b39 2026-12-28 75, stage 1: values and words that aren't text don't become other ones
    a7af7dc 2026-12-28 Spec 75, stage 1: Windows functions refuse names that aren't text, and the shell keeps them
    b7b37ab 2026-12-28 Spec 75, stage 1: the kernel keeps names that aren't text, and refuses too long ones
    08a09d1 2026-12-28 Spec 75, stage 1: names that aren't text are kept, not refused
    222ca1e 2026-12-28 What a fresh reviewer found in `fetch` (49, stage 4)
    cc693ad 2026-12-28 Spec 49, stage 4: the papers
    8d654fd 2026-12-28 Spec 49, stage 4: `fetch`, one file from a website that it is sure of
    ad7eb98 2026-12-28 Spec 49, stage 4: `web`, a connection that is sure who answers
    ec945f1 2026-12-28 Spec 49, stage 4: AXIOM's own list of whom to trust on the Internet
    e5ec91b 2026-12-28 Spec 49, stage 4: rustls, ring and rustls-webpki, for programs only
    14e8df3 2026-12-28 Spec 49, stage 4: what a fresh reader found
    7ac459b 2026-12-28 Spec 49, stage 2 is built: the papers
    b94ad5e 2026-12-28 blake2 and poly1305 on the list, and a password at an uneven cost (49)
    0eb3ed9 2026-12-28 What the review of stage 2 found (49)
    651fad5 2026-12-28 Sealing, signatures and passwords (49, stage 2)
    448d8aa 2026-12-28 Spec 49, stage 1 is built: the papers
    dbc2c0d 2026-12-28 What a fresh reviewer found in random numbers (49, stage 1)
    9c5daff 2026-12-28 Nobody gets numbers for a key before there are enough (49, stage 1)
    6abd188 2026-12-28 Spec 49: what a builder had to guess, and what a fresh reader found
    06630e9 2026-12-28 Random numbers come from a device, the processor and moments, and are counted (49, stage 1)
    d0023a3 2026-12-28 One crate for cryptography: sums, and a generator of random numbers (49, stage 1)
    48db957 2026-12-28 Spec 63: the last commit of stage 3
    084617b 2026-12-28 Services: one folder that cannot be read leaves the others alone
    0d9b754 2026-12-28 Spec 63, stage 3 is built: the papers
    affdec0 2026-12-28 Services: what the review of stage 3 found
    28a7bb6 2026-12-28 Services: a person's log counts too, whoever writes first
    5a7113e 2026-12-28 Services: the check of gate 1, and add never pushes out another service
    58fe520 2026-12-28 Services: jobs that were deleted, changed, or take AXIOM along
    1dad8c1 2026-12-28 Spec 63: what a fresh reader found in stage 3
    7acf3f9 2026-12-28 Services: a person's own folder, and services add
    d9a5366 2026-12-28 Services: jobs start at their times
    842423e 2026-12-28 Spec 63: what stage 3 has to say about jobs, before it is built
    ddc6ab9 2026-12-28 Spec 63, stage 2 is built: the papers
    d628e51 2026-12-28 Services: a watcher that can't be started is given up too (63, stage 2)
    d975d62 2026-12-28 Services: what the review found (63, stage 2)
    ad08a4e 2026-12-28 This computer's dbus-daemon runs as a service, unchanged (63, stage 2)
    937dea1 2026-12-28 The kernel starts the services, and waits for them when it turns off (63, stage 2)
    dcda418 2026-12-28 /axiom/services: the watcher and the command (63, stage 2)
    a162138 2026-12-28 Services: what the watcher does when (63, stage 2)
    989332f 2026-12-28 What services need from the kernel (63, stage 2)
    7c18954 2026-12-28 Spec 63: mend stage 2 before building it
    173beab 2026-12-27 Spec 63, stage 1: which commits it is in
    5c941f7 2026-12-27 Service files: no app can take a name or a socket from another
    bb8fd78 2026-12-27 Spec 63, stage 1 is built: the papers
    3c26aec 2026-12-27 Service files: what a second reader of the code found
    843e722 2026-12-27 Service files: what they say, their order, and when a job is due
    64b3538 2026-12-27 Time zones: how far a place's clocks are from UTC, and when they first show a time
    41f9073 2026-12-27 Spec 63: what a service file may say, and when a job is due
    82d9171 2026-12-27 Spec 37, stage 3c is built: the papers
    2e57b8a 2026-12-27 The hostile program can't wait for a word that memory had no room for
    71ebbc3 2026-12-27 The hostile program copes when there is no room for one more socket
    1c27db9 2026-12-27 A crash's reason isn't replaced by a start that said nothing
    9b11772 2026-12-27 A start menu and a safe start, for an AXIOM that doesn't start properly
    2733b5f 2026-12-27 Spec 37, stage 3c: say what the start menu and the safe start do in each case
    4473840 2026-12-27 fix: keys typed while a disk is slow aren't lost any more
    e47fd9b 2026-12-27 docs: stage 3b of spec 37 is built, in QEMU
    cf2382c 2026-12-27 fix: what a review of the crash restart found
    e574468 2026-12-27 feat: after a crash AXIOM starts again by itself and says what happened
    709f78d 2026-12-27 feat: a layout for messages that outlive a restart
    cdf9b96 2026-12-27 docs: spec 37 stage 3b mended after a fresh reading
    b1c0110 2026-12-27 test: the attack loads all its own pages before it uses up the memory
    fd4bb47 2026-12-27 fix: a timer left on by the firmware is switched off, and no memory is lost unsaid
    240fba7 2026-12-27 test: the attack no longer waits for ever when its wake-up is refused
    aa50004 2026-12-27 feat: AXIOM checks the computer at start and measures its clock
    6e55c01 2026-12-27 docs: spec 37 stage 3 mended and split in three
    0cd265e 2026-12-27 fix: turning off wipes old events first, and reads no reserved memory
    2352d78 2026-12-27 feat: AXIOM turns off and restarts through the firmware's ACPI tables
    b776bdf 2026-12-27 docs: spec 37 mended before building stage 2
    6d37e57 2026-12-27 fix: the volume's table of clusters has room for every cluster
    622eee1 2026-12-27 docs: the ISO starts as a USB stick in QEMU (spec 37, stage 1)
    77fada5 2026-12-27 feat: the ISO also starts as a USB stick
    a3f36f0 2026-12-27 docs: spec 37 mended before building stage 1
    1630728 2026-12-27 fix: writing the save disk anew drops no good copy
    20ade0b 2026-12-27 docs: the start-up disk is read as needed (spec 27)
    08a509f 2026-12-27 fix: a moved start-up file that can't be read isn't lost
    5dad7f9 2026-12-27 feat: the start-up disk is read as needed
    40b7acb 2026-12-27 refactor: files are looked at piece by piece
    047d1b7 2026-12-27 feat: the start-up disk lists its files
    de792bf 2026-12-27 docs: spec 27 mended before building
    921aa9a 2026-12-27 fix: a very large package is refused, not crashed on
    6c2d670 2026-12-27 docs: .deb packages open (spec 19, stages 1, 2 and 5)
    5733121 2026-12-27 fix: asking for free space takes no memory
    ae31a0f 2026-12-27 fix: what the review of packages found
    1035e9b 2026-12-27 test: a package opens with the mouse
    c79d9f4 2026-12-27 fix: a package's program that can't start says why
    3445154 2026-12-27 feat: .deb packages run, and can be taken out again
    b77af90 2026-12-27 feat: free space tells what can be kept
    4f5a253 2026-12-27 docs: spec 19 mended before building
    b54d6b4 2026-12-27 fix: what the review of spec 30 found
    7a3df2b 2026-12-27 docs: spec 30, stages 1 and 2, are built
    d151df3 2026-12-27 feat: names from most of Europe can be read, in Windows programs too
    cf1d936 2026-12-27 feat: letters for Europe, Greek, Cyrillic, signs and frames
    b81df2f 2026-12-27 feat: lettering as strokes, drawn when needed
    7952e6a 2026-12-27 docs: spec 30 mended before building
    3f5106a 2026-12-27 test: one page the kernel keeps for good is not a leak
    c52e634 2026-12-27 Merge branch 'dev' into docs/specs-83-96
    82d6a7b 2026-12-26 docs: what the calculator's test proves, and two tests that failed once; test: an entered window hears the new place
    2f6271d 2026-12-26 docs: a test that failed once, and what is known about it
    f9329e7 2026-12-26 test: the calculator's whole number is compared, digit by digit
    e1bc619 2026-12-26 fix: a socket is never given the port it dials as its own
    0390ad0 2026-12-26 docs: spec 07, stage 4
    6bda062 2026-12-26 fix: programs don't learn where the pointer is in others' windows, and focus is told in one walk
    44f7b49 2026-12-26 Spec 90: stage 2 waits for 88, and who needs what
    ccc0782 2026-12-26 Spec 89: Wine's tests of waiting run in stage 4
    723ed69 2026-12-26 Mend what the second reading found in specs 88 and 90
    a372af9 2026-12-26 Mend what the second reading found in spec 84
    19c3c67 2026-12-26 Mend what the second reading found in specs 89 and 93
    71d2fb4 2026-12-26 Specs 84 and 88: XInput 2 is there now
    edafb66 2026-12-26 Merge branch 'dev' into docs/specs-83-96
    052dbc9 2026-12-26 Mend what the fifth fresh reader found in specs 87, 88 and 90
    a91c652 2026-12-26 Mend what the fourth fresh reader found in specs 84, 85 and 86
    0757588 2026-12-26 test: a program ended with its menu open, and the packages GitHub's run needs
    ad39a74 2026-12-26 Mend what the third fresh reader found in specs 89, 93 and 95
    910bafd 2026-12-26 Mend what the second fresh reader found in specs 83, 91 and 94
    341e136 2026-12-26 Mend what the first fresh reader found in specs 92 and 96 and the shared papers
    917e70c 2026-12-26 feat: GTK programs can be used
    c8e4fcb 2026-12-26 Plan for people who play games: specs 83 to 96, gate G and the decisions they share
    d4ef84d 2026-12-26 feat: XInput 2, through which newer programs hear the mouse and the keyboard
    694f24f 2026-12-26 test: wait for the calculator's window to have its size
    bf55bc9 2026-12-26 feat: a Qt program can be used
    fe6f5c6 2026-12-26 feat: Qt and the library that finds letters have their files, and each AXIOM a number of its own
    05ad142 2026-12-26 Merge branch 'dev' into docs/specs-second-reading
    ffc2d6c 2026-12-26 docs: what a station keeps, a proxy that asks only when it must, a way into QEMU that works
    33ac885 2026-12-26 feat: futex wake-op, which wakes two and changes a number
    48b197f 2026-12-26 docs: specs 76 and 81 after a second reading
    d3f3cca 2026-12-26 docs: specs 80 and 82 after a second reading
    e958fbd 2026-12-26 docs: specs 77 and 78 after a second reading, and a check for broken tables
    dff11d9 2026-12-26 docs: a station that starts again without a hand, a way to go offline that can be built, promise 2 as it was
    6f93a07 2026-12-26 docs: wrap long lines in the new specs; the example list of keys has two keys for each purpose
    77873b9 2026-12-26 Merge branch 'dev' into docs/specs-75-82
    1e1b624 2026-12-26 docs: specs 76, 77 and 81 after a first outside reading; a fresh reader before each stage
    8c39e52 2026-12-26 docs: specs 78, 80 and 82 after a first outside reading, and the specs they lean on
    a5bbf33 2026-12-26 docs: spec 79, second reading: a list of what is visible, no --direct, sign-in is looked at
    2fea04b 2026-12-26 docs: spec 75, second reading: who lets go of a lock, long names, marks on pages
    a31a798 2026-12-26 docs: what the new specs say of others, those others now say too
    63f22ac 2026-12-26 docs: what a program with many X11 connections can still do
    b21d42f 2026-12-26 Merge branch 'dev' into docs/specs-75-82
    4ac335c 2026-12-26 docs: spec 79 gets a way out, a home that is looked at, and what 73 must give it
    450c960 2026-12-26 docs: spec 75 corrected after a reading against the code and Linux
    9241edc 2026-12-26 docs: spec 07, stages 1 and 2
    a0127b5 2026-12-26 fix: one X11 program can't crash or hold up the others, and menus and Alt work
    72a636b 2026-12-26 test: two programs that print at the same moment do so one after the other
    f37e6df 2026-12-26 docs: close gaps in specs 78, 80 and 81
    a1dcfa3 2026-12-26 docs: specs 75 to 82 in the roadmap, the gates and the specs they touch
    f0a740a 2026-12-26 docs: from a stage to a commit, and a test that prints what to build next
    2f7ac82 2026-12-26 docs: spec 82, AXIOM without its makers
    8959f6c 2026-12-26 docs: spec 81, Computers many people use
    e2635cf 2026-12-26 docs: spec 80, Making apps for AXIOM
    48204d8 2026-12-26 docs: spec 79, An assistant that works for you, within limits
    6a91200 2026-12-26 docs: spec 78, Is this computer all right?
    e14caed 2026-12-26 docs: spec 77, Fingerprints and smart cards
    bc96645 2026-12-26 docs: spec 76, Company and school networks
    8b35e5c 2026-12-26 docs: spec 75, Calls that still say yes, and file times
    02dfb36 2026-12-26 fix: X11 programs learn only of held keys that were pressed for them
    d4db189 2026-12-26 test: xeyes, xclock and xlogo open windows
    81ccb10 2026-12-26 test: hostile X11 programs, and real ones on this computer
    a1135a4 2026-12-26 feat: X11 windows, events, input, copying, drawing and text
    3aae849 2026-12-26 feat: a Linux program opens a window
    80650a5 2026-12-26 feat: a program can wait for window events and sockets together
    d9dea41 2026-12-26 docs: spec 23 lists every known difference
    baeec65 2026-12-26 docs: spec 23 is built
    df0d2df 2026-12-26 fix: files say when they last changed, and naming a locked file doesn't unlock it
    2a52787 2026-12-26 test: git keeps a history inside AXIOM
    d4aee74 2026-12-26 test: hostile locks, times and copies
    a1f8e06 2026-12-26 fix: a long list of locks can't use up the kernel's memory
    496f960 2026-12-26 feat: sendfile and copy_file_range
    7389bc2 2026-12-26 feat: file locks are real
    e730508 2026-12-26 feat: the rules for file locks, tested by themselves
    9a29038 2026-12-26 feat: links are counted, and access says when a file isn't meant to be run
    a1c55d1 2026-12-26 feat: files keep the time a program gives them, to the nanosecond while AXIOM is on
    43898f0 2026-12-26 Exact layouts for REMOTE and FLOWS, one list of what runs later, and needs that were missing
    b8c961e 2026-12-26 Merge dev: names from programs, and Notes counting its memory
    83606d8 2026-12-26 Fix what a review of the new specs found: help that outlives Stop, traces an app could erase, keys that can't open a folder, and wrong facts
    812bfb2 2026-12-26 Specs 63 and 73 answer what a builder would have to ask; 47 says how layers behave
    bb67bab 2026-12-26 fix: names and titles from programs can't break a question or the log, and Notes counts the memory it takes exactly
    7a42865 2026-12-26 Merge dev: stage 1 of spec 28
    a6fc1fa 2026-12-26 Check that the docs agree with each other
    8fa2d60 2026-12-26 Roadmap: 12 new parts, what can be started now, and settled answers where people want different things
    9b7e12e 2026-12-26 Specs 63 to 74: services, a hardened kernel, everyday apps, families, trying programs and more
    470ae9d 2026-12-26 docs: stage 1 of spec 28 is built
    9c0ff12 2026-12-26 Notes: loses nothing. Saving keeps the file's own bytes and mode, asks before it writes over another program's changes, and never opens a file it couldn't read
    65557fd 2026-12-26 Desktop: one way to close, which asks before anything is lost and lets a program decide
    09e55e1 2026-12-26 Notes: the text by itself, which gives back byte for byte what nobody touched
    f39f995 2026-12-26 docs: folders take themselves apart, and two ways to stop the kernel are closed
    f540e10 2026-12-26 fix: letting go of a deep folder no longer stops the kernel, and attack notices checks that fail in a child
    39fa59d 2026-12-26 docs: stage 1 of spec 23 is built, and what else it fixed
    fc2e6c1 2026-12-26 fix: two ways a program could harm the kernel through files
    0b3107e 2026-12-26 fix: deleting files while listing a folder no longer skips any
    ce13bdf 2026-12-26 fix: fallocate clears what it says it clears, and files opened for reading stay as they are
    12a56ae 2026-12-26 fix: swapping two files keeps both, and a folder can't be moved into itself through a link
    2e68060 2026-12-26 refactor: open files are made in one place
    073dd0a 2026-12-26 feat: msync that doesn't wait for the disk is written down as an untrue answer
    c6f8380 2026-12-26 docs: call tracing is built, and what it showed
    911cfe7 2026-12-26 feat: AXIOM_TRACE=calls writes every system call of a program to the log
    5143937 2026-12-26 feat: the kernel's log can be read inside AXIOM, with dmesg
    5fb6fc8 2026-12-26 feat: calls that are told yes without being done are written down
    82eb0f2 2026-12-26 feat: what the kernel said in the last window is kept, and a crash is explained
    2ac8fd2 2026-12-26 docs: the website has its own repository on GitHub
    052dfa5 2026-12-26 docs: GitHub's runner has passed everything, the network included
    a367d75 2026-12-26 docs: the commits of networking have new numbers
    74d6fc3 2026-12-26 fix: a connection attempt can be given up, and only errors that end a connection are kept
    7780871 2026-12-26 docs: link to getaxiomos.org
    efc9b9f 2026-12-26 docs: 62 tests, and the commits after the reviews
    0af7d49 2026-12-26 fix: what a review found in the Windows sockets
    95a3310 2026-12-26 fix: nine faults a review found in the network, four of them in TCP
    65ce90b 2026-12-26 test: only the ten-minute limit can end what this stranger keeps open
    7e3262e 2026-12-26 docs: networking is built, what ran on it, and what it doesn't do
    92bcd4a 2026-12-26 feat: AXIOM knows whom to trust for https, from Mozilla's public list
    b111357 2026-12-26 docs: ignore site/, the folder that holds the website getaxiomos.org
    81c0d66 2026-12-26 feat: Windows programs can use the network, the official curl among them
    e956777 2026-12-26 fix: a crowd of made-up neighbours can't make AXIOM forget the router
    f09aa70 2026-12-26 fix: three ways in which others on the network could mislead AXIOM
    dbd04b7 2026-12-26 feat: a network, with an address at start, names, TCP, UDP and echo for Linux programs
    e18f5a4 2026-12-26 feat: packets and TCP, tested without a kernel through a line that loses things
    1c6f1e6 2026-12-26 docs: spec 06 corrected after trying what it says on Linux
    6189480 2026-12-26 docs: specs 37 to 56 no longer contradict each other on keys, disks and updates
    0863328 2026-12-26 docs: a call filter that says yes and does nothing, now run and not only read
    dfdad23 2026-12-26 docs: AXIOM as a main OS, in three gates; older docs corrected to match
    ee8351d 2026-12-26 docs: specs 57 to 62, help, accessibility, languages and companies
    60ee091 2026-12-26 docs: specs 50 to 56, accounts, permissions, encryption, updates and apps
    dca1e7f 2026-12-26 docs: specs 44 to 49, networks, sound, Brave, the ArtCraft launcher and keys
    1712f65 2026-12-26 docs: specs 37 to 43, for AXIOM on a real PC
    cbe00a4 2026-12-26 docs: the tests for local sockets haven't run on GitHub yet
    6c0199f 2026-12-26 test: sockets lost inside messages and connections give everything back
    364a0e6 2026-12-26 feat: a build is saved only when every test passes
    eda0dc4 2026-12-26 docs: local sockets, named pipes and shared memory are built
    8eca6f6 2026-12-26 test: local sockets agree with Linux when run more than once at a time

Files:

     .gitattributes                                                  |     2 +
     .github/workflows/test.yml                                      |    20 +-
     .gitignore                                                      |    16 +
     AGENTS.md                                                       |   330 +-
     Cargo.toml                                                      |     3 +
     README.md                                                       |    20 +-
     again.sh                                                        |    68 +
     apps/artcraft-launcher/get.sh                                   |    57 +
     apps/artcraft-launcher/recipe.toml                              |    14 +
     apps/artcraft-launcher/release-signing-key.asc                  |    16 +
     build.rs                                                        |   101 +-
     deny.toml                                                       |    34 +
     docs/ARCHITECTURE.md                                            |   332 +-
     docs/BUILD_AND_TEST.md                                          |   497 +-
     docs/EXTENDING.md                                               |   158 +-
     docs/MAIN_OS.md                                                 |   218 +
     docs/ROADMAP.md                                                 |   537 +-
     docs/STATUS.md                                                  |   666 +-
     docs/specs/02-waiting.md                                        |     6 +-
     docs/specs/03-local-sockets.md                                  |     6 +-
     docs/specs/04-pseudo-terminals.md                               |   127 +-
     docs/specs/05-persistent-files.md                               |    10 +-
     docs/specs/06-networking.md                                     |    89 +-
     docs/specs/07-linux-windows.md                                  |   137 +-
     docs/specs/08-32-bit.md                                         |    93 +-
     docs/specs/09-vc-runtime.md                                     |     4 +-
     docs/specs/10-sound.md                                          |   231 +-
     docs/specs/100-same-answers.md                                  |   158 +
     docs/specs/101-driving-axiom.md                                 |   157 +
     docs/specs/102-pictures-files-and-dragging.md                   |   181 +
     docs/specs/103-turning-off-without-losing-work.md               |   156 +
     docs/specs/104-the-desktops-apps-as-programs.md                 |   134 +
     docs/specs/105-room-on-the-disk.md                              |   173 +
     docs/specs/106-long-calls.md                                    |   174 +
     docs/specs/107-terminal.md                                      |   193 +
     docs/specs/108-known-differences.md                             |   160 +
     docs/specs/109-font-kinds.md                                    |   142 +
     docs/specs/110-picture-kinds.md                                 |   142 +
     docs/specs/111-small-windows-programs.md                        |   138 +
     docs/specs/112-linux-windows-that-behave.md                     |   175 +
     docs/specs/113-windows-programs-on-the-network.md               |   214 +
     docs/specs/114-windows-installer-packages.md                    |   221 +
     docs/specs/115-the-same-libraries.md                            |   184 +
     docs/specs/116-a-session-bus-and-file-boxes.md                  |   190 +
     docs/specs/117-test-runs-that-leave-evidence.md                 |   214 +
     docs/specs/118-bash-in-the-shell.md                             |   265 +
     docs/specs/119-nova.md                                          |   142 +
     docs/specs/13-clipboard.md                                      |   205 +-
     docs/specs/14-settings.md                                       |   339 +-
     docs/specs/15-windows-failures.md                               |     2 +-
     docs/specs/16-dos.md                                            |     7 +-
     docs/specs/17-windows-scripts.md                                |     5 +-
     docs/specs/19-packages.md                                       |   306 +-
     docs/specs/20-security-review.md                                |    18 +-
     docs/specs/22-tracing.md                                        |    33 +-
     docs/specs/23-file-truth.md                                     |    41 +-
     docs/specs/24-job-control.md                                    |   248 +-
     docs/specs/25-shell-scripts.md                                  |    19 +-
     docs/specs/26-shared-pages.md                                   |   194 +-
     docs/specs/27-disk-on-demand.md                                 |   145 +-
     docs/specs/28-files-and-notes.md                                |    25 +-
     docs/specs/29-windows-and-drawing.md                            |    16 +-
     docs/specs/30-text.md                                           |   240 +-
     docs/specs/31-windows-registry.md                               |     2 +-
     docs/specs/32-windows-sharing.md                                |     7 +-
     docs/specs/33-windows-components.md                             |     7 +-
     docs/specs/34-freebsd.md                                        |     5 +-
     docs/specs/35-app-kit.md                                        |   173 +-
     docs/specs/36-saved-files-and-sharing.md                        |    87 +-
     docs/specs/37-real-pc.md                                        |   304 +
     docs/specs/38-usb.md                                            |   140 +
     docs/specs/39-real-disks.md                                     |   141 +
     docs/specs/40-file-system.md                                    |   176 +
     docs/specs/41-processors.md                                     |   128 +
     docs/specs/42-screens.md                                        |   125 +
     docs/specs/43-power.md                                          |   144 +
     docs/specs/44-real-networks.md                                  |   136 +
     docs/specs/45-sound-camera-bluetooth.md                         |   123 +
     docs/specs/46-browser-and-office.md                             |   811 +
     docs/specs/47-developers.md                                     |   125 +
     docs/specs/48-staying-up.md                                     |   140 +
     docs/specs/49-cryptography.md                                   |   303 +
     docs/specs/50-accounts.md                                       |   123 +
     docs/specs/51-permissions.md                                    |   174 +
     docs/specs/52-encryption.md                                     |   147 +
     docs/specs/53-updates.md                                        |   174 +
     docs/specs/54-backup.md                                         |   115 +
     docs/specs/55-installing.md                                     |   166 +
     docs/specs/56-app-store.md                                      |   137 +
     docs/specs/57-finding-and-help.md                               |   119 +
     docs/specs/58-accessibility.md                                  |   125 +
     docs/specs/59-languages.md                                      |   121 +
     docs/specs/60-printers-and-phones.md                            |   117 +
     docs/specs/61-managing-many.md                                  |   160 +
     docs/specs/62-releases.md                                       |   176 +
     docs/specs/63-services.md                                       |   390 +
     docs/specs/64-kernel-hardening.md                               |   192 +
     docs/specs/65-more-computers.md                                 |   157 +
     docs/specs/66-everyday-apps.md                                  |   153 +
     docs/specs/67-passkeys-and-passwords.md                         |   164 +
     docs/specs/68-whole-systems.md                                  |   155 +
     docs/specs/69-remote-help.md                                    |   186 +
     docs/specs/70-families.md                                       |   168 +
     docs/specs/71-two-computers.md                                  |   133 +
     docs/specs/72-making-it-yours.md                                |   190 +
     docs/specs/73-try-and-undo.md                                   |   231 +
     docs/specs/74-what-happened.md                                  |   198 +
     docs/specs/75-calls-that-say-yes.md                             |   258 +
     docs/specs/76-company-networks.md                               |   294 +
     docs/specs/77-fingerprints-and-cards.md                         |   221 +
     docs/specs/78-is-it-all-right.md                                |   218 +
     docs/specs/79-assistants.md                                     |   329 +
     docs/specs/80-making-apps.md                                    |   208 +
     docs/specs/81-shared-computers.md                               |   284 +
     docs/specs/82-without-its-makers.md                             |   318 +
     docs/specs/83-games-without-a-card.md                           |   127 +
     docs/specs/84-3d-for-programs.md                                |   212 +
     docs/specs/85-intel-3d.md                                       |   123 +
     docs/specs/86-amd-3d.md                                         |   110 +
     docs/specs/87-frames.md                                         |   159 +
     docs/specs/88-controllers.md                                    |   206 +
     docs/specs/89-steam-and-proton.md                               |   160 +
     docs/specs/90-speed-while-playing.md                            |   158 +
     docs/specs/91-game-home.md                                      |   129 +
     docs/specs/92-overlay-clips-and-streams.md                      |   114 +
     docs/specs/93-saves-shaders-and-mods.md                         |   144 +
     docs/specs/94-which-games-work.md                               |   152 +
     docs/specs/95-playing-from-elsewhere.md                         |    87 +
     docs/specs/96-handheld-pcs.md                                   |   110 +
     docs/specs/97-the-right-time.md                                 |   166 +
     docs/specs/98-waiting-for-disks.md                              |   135 +
     docs/specs/99-groups.md                                         |   154 +
     docs/specs/README.md                                            |    76 +-
     docs/superpowers/plans/2027-01-01-bash-in-the-shell.md          |   543 +
     save-build.sh                                                   |   105 +-
     src/apps.rs                                                     |   241 +
     src/image.rs                                                    |   505 +-
     src/iso.rs                                                      |   104 +-
     src/lib.rs                                                      |   153 +-
     src/line.rs                                                     |   117 +
     src/main.rs                                                     |   118 +-
     src/symbol.rs                                                   |    27 +-
     system/apps.rs                                                  |    43 +
     system/bootinfo.rs                                              |    10 +
     system/certs/LICENSE                                            |    61 +
     system/certs/README.md                                          |   142 +
     system/certs/brave/README.md                                    |    20 +
     system/certs/brave/address                                      |     1 +
     system/certs/brave/keys.gpg                                     |   Bin 0 -> 3724 bytes
     system/certs/limited                                            |     4 +
     system/certs/mozilla/002c0b4f.0                                 |    31 +
     system/certs/mozilla/0179095f.0                                 |    32 +
     system/certs/mozilla/062cdee6.0                                 |    21 +
     system/certs/mozilla/064e0aa9.0                                 |    31 +
     system/certs/mozilla/06dc52d5.0                                 |    34 +
     system/certs/mozilla/09789157.0                                 |    24 +
     system/certs/mozilla/0a775a30.0                                 |    13 +
     system/certs/mozilla/0b1b94ef.0                                 |    32 +
     system/certs/mozilla/0b9bc432.0                                 |    14 +
     system/certs/mozilla/0bf05006.0                                 |    16 +
     system/certs/mozilla/0f5dc4f3.0                                 |    31 +
     system/certs/mozilla/0f6fa695.0                                 |    32 +
     system/certs/mozilla/1001acf7.0                                 |    31 +
     system/certs/mozilla/1cef98f5.0                                 |    15 +
     system/certs/mozilla/1d3472b9.0                                 |    14 +
     system/certs/mozilla/1e08bfd1.0                                 |    31 +
     system/certs/mozilla/1e09d511.0                                 |    23 +
     system/certs/mozilla/2923b3f9.0                                 |    22 +
     system/certs/mozilla/2ae6433e.0                                 |    31 +
     system/certs/mozilla/2ccbdda3.0                                 |    14 +
     system/certs/mozilla/30e1580d.0                                 |    32 +
     system/certs/mozilla/32888f65.0                                 |    35 +
     system/certs/mozilla/36c6b318.0                                 |    32 +
     system/certs/mozilla/3bde41ac.0                                 |    35 +
     system/certs/mozilla/3e359ba6.0                                 |    14 +
     system/certs/mozilla/3fb36b73.0                                 |    33 +
     system/certs/mozilla/40193066.0                                 |    34 +
     system/certs/mozilla/4042bcee.0                                 |    31 +
     system/certs/mozilla/422cf4bf.0                                 |    15 +
     system/certs/mozilla/48bec511.0                                 |    22 +
     system/certs/mozilla/4bfab552.0                                 |    23 +
     system/certs/mozilla/5443e9e3.0                                 |    23 +
     system/certs/mozilla/5860aaa6.0                                 |    14 +
     system/certs/mozilla/5931b5bc.0                                 |    18 +
     system/certs/mozilla/5f15c80c.0                                 |    31 +
     system/certs/mozilla/5f618aec.0                                 |    31 +
     system/certs/mozilla/607986c7.0                                 |    22 +
     system/certs/mozilla/6805c744.0                                 |    14 +
     system/certs/mozilla/68dd7389.0                                 |    34 +
     system/certs/mozilla/6a9bdba3.0                                 |    14 +
     system/certs/mozilla/6d41d539.0                                 |    31 +
     system/certs/mozilla/6fa5da56.0                                 |    34 +
     system/certs/mozilla/7719f463.0                                 |    17 +
     system/certs/mozilla/773e07ad.0                                 |    15 +
     system/certs/mozilla/7a3adc42.0                                 |    31 +
     system/certs/mozilla/7a780d93.0                                 |    31 +
     system/certs/mozilla/7f3d5d1d.0                                 |    15 +
     system/certs/mozilla/7fa05551.0                                 |    33 +
     system/certs/mozilla/8160b96c.0                                 |    24 +
     system/certs/mozilla/8508e720.0                                 |    13 +
     system/certs/mozilla/865fbdf9.0                                 |    14 +
     system/certs/mozilla/878d9bca.0                                 |    32 +
     system/certs/mozilla/8cb5ee0f.0                                 |    12 +
     system/certs/mozilla/8d89cda1.0                                 |    15 +
     system/certs/mozilla/8f103249.0                                 |    32 +
     system/certs/mozilla/9046744a.0                                 |    32 +
     system/certs/mozilla/90c5a3c8.0                                 |    31 +
     system/certs/mozilla/930ac5d2.0                                 |    33 +
     system/certs/mozilla/9482e63a.0                                 |    15 +
     system/certs/mozilla/9846683b.0                                 |    14 +
     system/certs/mozilla/988a38cb.0                                 |    24 +
     system/certs/mozilla/9b46e03d.0                                 |    31 +
     system/certs/mozilla/9bf03295.0                                 |    33 +
     system/certs/mozilla/9cd9d94b.0                                 |    32 +
     system/certs/mozilla/9d04f354.0                                 |    22 +
     system/certs/mozilla/9e654b62.0                                 |    32 +
     system/certs/mozilla/9ef4a08a.0                                 |    18 +
     system/certs/mozilla/9f727ac7.0                                 |    33 +
     system/certs/mozilla/a09a51ae.0                                 |    33 +
     system/certs/mozilla/a3418fda.0                                 |    13 +
     system/certs/mozilla/a89d74c2.0                                 |    32 +
     system/certs/mozilla/a94d09e5.0                                 |    44 +
     system/certs/mozilla/b0d5255e.0                                 |    32 +
     system/certs/mozilla/b0e59380.0                                 |    12 +
     system/certs/mozilla/b433981b.0                                 |    34 +
     system/certs/mozilla/b7a5b843.0                                 |    21 +
     system/certs/mozilla/b81b93f0.0                                 |    16 +
     system/certs/mozilla/b8d25de6.0                                 |    32 +
     system/certs/mozilla/bf53fb88.0                                 |    33 +
     system/certs/mozilla/c01eb047.0                                 |    31 +
     system/certs/mozilla/c28a8a30.0                                 |    25 +
     system/certs/mozilla/cbf06781.0                                 |    23 +
     system/certs/mozilla/cc450945.0                                 |    34 +
     system/certs/mozilla/cd58d51e.0                                 |    21 +
     system/certs/mozilla/cd8c0d63.0                                 |    32 +
     system/certs/mozilla/ce5e74ef.0                                 |    20 +
     system/certs/mozilla/d4dae3dd.0                                 |    25 +
     system/certs/mozilla/d52c538d.0                                 |    31 +
     system/certs/mozilla/d6325660.0                                 |    34 +
     system/certs/mozilla/da0cfd1d.0                                 |    14 +
     system/certs/mozilla/dc4d6a89.0                                 |    32 +
     system/certs/mozilla/dd8e9d41.0                                 |    15 +
     system/certs/mozilla/ddcda989.0                                 |    15 +
     system/certs/mozilla/de6d66f3.0                                 |    13 +
     system/certs/mozilla/e35234b1.0                                 |    33 +
     system/certs/mozilla/e73d606e.0                                 |    22 +
     system/certs/mozilla/e868b802.0                                 |    15 +
     system/certs/mozilla/ecccd8db.0                                 |    15 +
     system/certs/mozilla/ed858448.0                                 |    14 +
     system/certs/mozilla/eed8c118.0                                 |    16 +
     system/certs/mozilla/ef954a4e.0                                 |    31 +
     system/certs/mozilla/f0c70a8d.0                                 |    16 +
     system/certs/mozilla/f30dd6ad.0                                 |    16 +
     system/certs/mozilla/f44703f1.0                                 |    18 +
     system/certs/mozilla/faf4fe6b.0                                 |    14 +
     system/certs/mozilla/fb717492.0                                 |    14 +
     system/certs/mozilla/fc5a8f99.0                                 |    34 +
     system/certs/mozilla/fd64f3fc.0                                 |    33 +
     system/certs/mozilla/fe8a2cd8.0                                 |    21 +
     system/certs/mozilla/feffd413.0                                 |    13 +
     system/certs/mozilla/ff34af3f.0                                 |    26 +
     system/certs/mozilla/ffdd40f9.0                                 |    33 +
     system/certs/renew.py                                           |    68 +
     system/crypto/Cargo.lock                                        |   463 +
     system/crypto/Cargo.toml                                        |    29 +
     system/crypto/nothing/windows-sys/Cargo.toml                    |    11 +
     system/crypto/nothing/windows-sys/src/lib.rs                    |     1 +
     system/crypto/src/known.rs                                      |   236 +
     system/crypto/src/known_secrets.rs                              |   239 +
     system/crypto/src/lib.rs                                        |    44 +
     system/crypto/src/random.rs                                     |   105 +
     system/crypto/src/secrets.rs                                    |   118 +
     system/crypto/src/signed.rs                                     |   130 +
     system/crypto/src/web.rs                                        |    76 +
     system/crypto/vendor/aead-0.6.1/.cargo-checksum.json            |     1 +
     system/crypto/vendor/aead-0.6.1/.cargo_vcs_info.json            |     6 +
     system/crypto/vendor/aead-0.6.1/CHANGELOG.md                    |   150 +
     system/crypto/vendor/aead-0.6.1/Cargo.lock                      |   443 +
     system/crypto/vendor/aead-0.6.1/Cargo.toml                      |   123 +
     system/crypto/vendor/aead-0.6.1/Cargo.toml.orig                 |    38 +
     system/crypto/vendor/aead-0.6.1/LICENSE-APACHE                  |   202 +
     system/crypto/vendor/aead-0.6.1/LICENSE-MIT                     |    26 +
     system/crypto/vendor/aead-0.6.1/README.md                       |    56 +
     system/crypto/vendor/aead-0.6.1/src/dev.rs                      |   194 +
     system/crypto/vendor/aead-0.6.1/src/lib.rs                      |   504 +
     system/crypto/vendor/aead-0.6.1/tests/data/postfix_fail.blb     |   Bin 0 -> 120 bytes
     system/crypto/vendor/aead-0.6.1/tests/data/postfix_pass.blb     |   Bin 0 -> 120 bytes
     system/crypto/vendor/aead-0.6.1/tests/data/prefix_fail.blb      |   Bin 0 -> 120 bytes
     system/crypto/vendor/aead-0.6.1/tests/data/prefix_pass.blb      |   Bin 0 -> 120 bytes
     system/crypto/vendor/aead-0.6.1/tests/dummy.rs                  |   195 +
     system/crypto/vendor/argon2-0.6.0/.cargo-checksum.json          |     1 +
     system/crypto/vendor/argon2-0.6.0/.cargo_vcs_info.json          |     6 +
     system/crypto/vendor/argon2-0.6.0/CHANGELOG.md                  |   249 +
     system/crypto/vendor/argon2-0.6.0/Cargo.lock                    |   227 +
     system/crypto/vendor/argon2-0.6.0/Cargo.toml                    |   151 +
     system/crypto/vendor/argon2-0.6.0/Cargo.toml.orig               |    90 +
     system/crypto/vendor/argon2-0.6.0/LICENSE-APACHE                |   201 +
     system/crypto/vendor/argon2-0.6.0/LICENSE-MIT                   |    25 +
     system/crypto/vendor/argon2-0.6.0/README.md                     |    59 +
     system/crypto/vendor/argon2-0.6.0/src/algorithm.rs              |   126 +
     system/crypto/vendor/argon2-0.6.0/src/blake2b_long.rs           |    74 +
     system/crypto/vendor/argon2-0.6.0/src/block.rs                  |   201 +
     system/crypto/vendor/argon2-0.6.0/src/error.rs                  |   132 +
     system/crypto/vendor/argon2-0.6.0/src/lib.rs                    |   797 +
     system/crypto/vendor/argon2-0.6.0/src/memory.rs                 |   158 +
     system/crypto/vendor/argon2-0.6.0/src/params.rs                 |   663 +
     system/crypto/vendor/argon2-0.6.0/src/version.rs                |    44 +
     system/crypto/vendor/argon2-0.6.0/tests/kat.rs                  |   828 +
     system/crypto/vendor/argon2-0.6.0/tests/phc_strings.rs          |   224 +
     system/crypto/vendor/base64ct-1.8.3/.cargo-checksum.json        |     1 +
     system/crypto/vendor/base64ct-1.8.3/.cargo_vcs_info.json        |     6 +
     system/crypto/vendor/base64ct-1.8.3/CHANGELOG.md                |   208 +
     system/crypto/vendor/base64ct-1.8.3/Cargo.lock                  |   212 +
     system/crypto/vendor/base64ct-1.8.3/Cargo.toml                  |   101 +
     system/crypto/vendor/base64ct-1.8.3/Cargo.toml.orig             |    30 +
     system/crypto/vendor/base64ct-1.8.3/LICENSE-APACHE              |   201 +
     system/crypto/vendor/base64ct-1.8.3/LICENSE-MIT                 |    26 +
     system/crypto/vendor/base64ct-1.8.3/README.md                   |    87 +
     system/crypto/vendor/base64ct-1.8.3/benches/mod.rs              |    62 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet.rs             |   125 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet/bcrypt.rs      |    33 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet/crypt.rs       |    40 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet/pbkdf2.rs      |    33 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet/shacrypt.rs    |    69 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet/standard.rs    |    54 +
     system/crypto/vendor/base64ct-1.8.3/src/alphabet/url.rs         |    54 +
     system/crypto/vendor/base64ct-1.8.3/src/decoder.rs              |   635 +
     system/crypto/vendor/base64ct-1.8.3/src/encoder.rs              |   364 +
     system/crypto/vendor/base64ct-1.8.3/src/encoding.rs             |   376 +
     system/crypto/vendor/base64ct-1.8.3/src/errors.rs               |    81 +
     system/crypto/vendor/base64ct-1.8.3/src/lib.rs                  |   108 +
     system/crypto/vendor/base64ct-1.8.3/src/line_ending.rs          |    53 +
     system/crypto/vendor/base64ct-1.8.3/src/test_vectors.rs         |    67 +
     system/crypto/vendor/base64ct-1.8.3/tests/bcrypt.rs             |    68 +
     system/crypto/vendor/base64ct-1.8.3/tests/common/mod.rs         |    80 +
     system/crypto/vendor/base64ct-1.8.3/tests/crypt.rs              |    70 +
     system/crypto/vendor/base64ct-1.8.3/tests/pbkdf2.rs             |    78 +
     .../vendor/base64ct-1.8.3/tests/proptests.proptest-regressions  |    10 +
     system/crypto/vendor/base64ct-1.8.3/tests/proptests.rs          |   170 +
     system/crypto/vendor/base64ct-1.8.3/tests/shacrypt.rs           |    98 +
     system/crypto/vendor/base64ct-1.8.3/tests/standard.rs           |   142 +
     system/crypto/vendor/base64ct-1.8.3/tests/url.rs                |   128 +
     system/crypto/vendor/blake2-0.11.0/.cargo-checksum.json         |     1 +
     system/crypto/vendor/blake2-0.11.0/.cargo_vcs_info.json         |     6 +
     system/crypto/vendor/blake2-0.11.0/CHANGELOG.md                 |   159 +
     system/crypto/vendor/blake2-0.11.0/Cargo.lock                   |    91 +
     system/crypto/vendor/blake2-0.11.0/Cargo.toml                   |    82 +
     system/crypto/vendor/blake2-0.11.0/Cargo.toml.orig              |    30 +
     system/crypto/vendor/blake2-0.11.0/LICENSE-APACHE               |   201 +
     system/crypto/vendor/blake2-0.11.0/LICENSE-MIT                  |    27 +
     system/crypto/vendor/blake2-0.11.0/README.md                    |    89 +
     system/crypto/vendor/blake2-0.11.0/benches/mod.rs               |    22 +
     system/crypto/vendor/blake2-0.11.0/src/consts.rs                |    29 +
     system/crypto/vendor/blake2-0.11.0/src/lib.rs                   |   132 +
     system/crypto/vendor/blake2-0.11.0/src/macros.rs                |   475 +
     system/crypto/vendor/blake2-0.11.0/src/simd.rs                  |   188 +
     system/crypto/vendor/blake2-0.11.0/tests/data/blake2b_kat.blb   |   Bin 0 -> 179 bytes
     .../crypto/vendor/blake2-0.11.0/tests/data/blake2b_mac_kat.blb  |   Bin 0 -> 50315 bytes
     .../vendor/blake2-0.11.0/tests/data/blake2b_variable_kat.blb    |   Bin 0 -> 48 bytes
     .../crypto/vendor/blake2-0.11.0/tests/data/blake2s_mac_kat.blb  |   Bin 0 -> 41835 bytes
     .../vendor/blake2-0.11.0/tests/data/blake2s_variable_kat.blb    |   Bin 0 -> 35 bytes
     system/crypto/vendor/blake2-0.11.0/tests/mac.rs                 |    41 +
     system/crypto/vendor/blake2-0.11.0/tests/mod.rs                 |     7 +
     system/crypto/vendor/blake2-0.11.0/tests/persona.rs             |    51 +
     system/crypto/vendor/blake2-0.11.0/tests/unkeyed.rs             |    28 +
     system/crypto/vendor/block-buffer-0.12.3/.cargo-checksum.json   |     1 +
     system/crypto/vendor/block-buffer-0.12.3/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/block-buffer-0.12.3/CHANGELOG.md           |    99 +
     system/crypto/vendor/block-buffer-0.12.3/Cargo.lock             |    39 +
     system/crypto/vendor/block-buffer-0.12.3/Cargo.toml             |    94 +
     system/crypto/vendor/block-buffer-0.12.3/Cargo.toml.orig        |    22 +
     system/crypto/vendor/block-buffer-0.12.3/LICENSE-APACHE         |   201 +
     system/crypto/vendor/block-buffer-0.12.3/LICENSE-MIT            |    25 +
     system/crypto/vendor/block-buffer-0.12.3/README.md              |    40 +
     system/crypto/vendor/block-buffer-0.12.3/src/lib.rs             |   453 +
     system/crypto/vendor/block-buffer-0.12.3/src/read.rs            |   199 +
     system/crypto/vendor/block-buffer-0.12.3/src/sealed.rs          |   147 +
     system/crypto/vendor/block-buffer-0.12.3/tests/mod.rs           |   435 +
     system/crypto/vendor/cc-1.12.0/.cargo-checksum.json             |     1 +
     system/crypto/vendor/cc-1.12.0/.cargo_vcs_info.json             |     6 +
     system/crypto/vendor/cc-1.12.0/.clippy.toml                     |     7 +
     system/crypto/vendor/cc-1.12.0/.tombi.toml                      |    15 +
     system/crypto/vendor/cc-1.12.0/CHANGELOG.md                     |  1115 ++
     system/crypto/vendor/cc-1.12.0/CONTRIBUTING.md                  |    56 +
     system/crypto/vendor/cc-1.12.0/Cargo.lock                       |   140 +
     system/crypto/vendor/cc-1.12.0/Cargo.toml                       |    93 +
     system/crypto/vendor/cc-1.12.0/Cargo.toml.orig                  |    84 +
     system/crypto/vendor/cc-1.12.0/DEVELOPMENT.md                   |    46 +
     system/crypto/vendor/cc-1.12.0/LICENSE-APACHE                   |   201 +
     system/crypto/vendor/cc-1.12.0/LICENSE-MIT                      |    25 +
     system/crypto/vendor/cc-1.12.0/README.md                        |    29 +
     system/crypto/vendor/cc-1.12.0/release-plz.toml                 |    18 +
     system/crypto/vendor/cc-1.12.0/src/build_env.rs                 |   353 +
     system/crypto/vendor/cc-1.12.0/src/command_helpers.rs           |   880 ++
     system/crypto/vendor/cc-1.12.0/src/compile_commands.rs          |   380 +
     system/crypto/vendor/cc-1.12.0/src/detect_compiler_family.c     |    15 +
     system/crypto/vendor/cc-1.12.0/src/detect_cpp_stdlib.cpp        |     5 +
     system/crypto/vendor/cc-1.12.0/src/flags.rs                     |   787 +
     system/crypto/vendor/cc-1.12.0/src/lib.rs                       |  6264 ++++++++
     system/crypto/vendor/cc-1.12.0/src/logger.rs                    |   232 +
     system/crypto/vendor/cc-1.12.0/src/parallel/async_executor.rs   |   104 +
     system/crypto/vendor/cc-1.12.0/src/parallel/command_runner.rs   |   190 +
     system/crypto/vendor/cc-1.12.0/src/parallel/job_token.rs        |   475 +
     system/crypto/vendor/cc-1.12.0/src/parallel/mod.rs              |     7 +
     system/crypto/vendor/cc-1.12.0/src/parallel/reactor/mod.rs      |    14 +
     system/crypto/vendor/cc-1.12.0/src/parallel/reactor/unix.rs     |   291 +
     .../crypto/vendor/cc-1.12.0/src/parallel/reactor/unsupported.rs |    29 +
     system/crypto/vendor/cc-1.12.0/src/parallel/reactor/windows.rs  |   129 +
     system/crypto/vendor/cc-1.12.0/src/parallel/stderr.rs           |    92 +
     system/crypto/vendor/cc-1.12.0/src/target.rs                    |    41 +
     system/crypto/vendor/cc-1.12.0/src/target/apple.rs              |    70 +
     system/crypto/vendor/cc-1.12.0/src/target/generated.rs          |   356 +
     system/crypto/vendor/cc-1.12.0/src/target/llvm.rs               |   323 +
     system/crypto/vendor/cc-1.12.0/src/target/parser.rs             |   669 +
     system/crypto/vendor/cc-1.12.0/src/tempfile.rs                  |    89 +
     system/crypto/vendor/cc-1.12.0/src/tool.rs                      |   930 ++
     system/crypto/vendor/cc-1.12.0/src/utilities.rs                 |   354 +
     system/crypto/vendor/cfg-if-1.0.5/.cargo-checksum.json          |     1 +
     system/crypto/vendor/cfg-if-1.0.5/.cargo_vcs_info.json          |     6 +
     system/crypto/vendor/cfg-if-1.0.5/.github/dependabot.yml        |    14 +
     system/crypto/vendor/cfg-if-1.0.5/.github/workflows/main.yaml   |    48 +
     .../crypto/vendor/cfg-if-1.0.5/.github/workflows/publish.yaml   |    25 +
     system/crypto/vendor/cfg-if-1.0.5/CHANGELOG.md                  |    33 +
     system/crypto/vendor/cfg-if-1.0.5/Cargo.lock                    |    16 +
     system/crypto/vendor/cfg-if-1.0.5/Cargo.toml                    |    47 +
     system/crypto/vendor/cfg-if-1.0.5/Cargo.toml.orig               |    20 +
     system/crypto/vendor/cfg-if-1.0.5/LICENSE-APACHE                |   201 +
     system/crypto/vendor/cfg-if-1.0.5/LICENSE-MIT                   |    25 +
     system/crypto/vendor/cfg-if-1.0.5/README.md                     |    61 +
     system/crypto/vendor/cfg-if-1.0.5/src/lib.rs                    |   218 +
     system/crypto/vendor/cfg-if-1.0.5/tests/xcrate.rs               |    16 +
     system/crypto/vendor/chacha20-0.10.2/.cargo-checksum.json       |     1 +
     system/crypto/vendor/chacha20-0.10.2/.cargo_vcs_info.json       |     6 +
     system/crypto/vendor/chacha20-0.10.2/CHANGELOG.md               |   305 +
     system/crypto/vendor/chacha20-0.10.2/Cargo.lock                 |   114 +
     system/crypto/vendor/chacha20-0.10.2/Cargo.toml                 |   147 +
     system/crypto/vendor/chacha20-0.10.2/Cargo.toml.orig            |    90 +
     system/crypto/vendor/chacha20-0.10.2/LICENSE-APACHE             |   201 +
     system/crypto/vendor/chacha20-0.10.2/LICENSE-MIT                |    25 +
     system/crypto/vendor/chacha20-0.10.2/README.md                  |   145 +
     system/crypto/vendor/chacha20-0.10.2/benches/mod.rs             |    27 +
     system/crypto/vendor/chacha20-0.10.2/src/backends.rs            |    32 +
     system/crypto/vendor/chacha20-0.10.2/src/backends/avx2.rs       |   354 +
     system/crypto/vendor/chacha20-0.10.2/src/backends/avx512.rs     |   625 +
     system/crypto/vendor/chacha20-0.10.2/src/backends/neon.rs       |   364 +
     system/crypto/vendor/chacha20-0.10.2/src/backends/soft.rs       |    87 +
     system/crypto/vendor/chacha20-0.10.2/src/backends/sse2.rs       |   283 +
     system/crypto/vendor/chacha20-0.10.2/src/chacha.rs              |    38 +
     system/crypto/vendor/chacha20-0.10.2/src/legacy.rs              |    32 +
     system/crypto/vendor/chacha20-0.10.2/src/lib.rs                 |   343 +
     system/crypto/vendor/chacha20-0.10.2/src/rng.rs                 |   344 +
     system/crypto/vendor/chacha20-0.10.2/src/variants.rs            |    84 +
     system/crypto/vendor/chacha20-0.10.2/src/xchacha.rs             |   179 +
     .../vendor/chacha20-0.10.2/tests/data/chacha20-legacy.blb       |   Bin 0 -> 1046 bytes
     system/crypto/vendor/chacha20-0.10.2/tests/data/chacha20.blb    |   Bin 0 -> 813 bytes
     system/crypto/vendor/chacha20-0.10.2/tests/kats.rs              |   236 +
     system/crypto/vendor/chacha20-0.10.2/tests/rng.rs               |   552 +
     .../crypto/vendor/chacha20poly1305-0.11.0/.cargo-checksum.json  |     1 +
     .../crypto/vendor/chacha20poly1305-0.11.0/.cargo_vcs_info.json  |     6 +
     system/crypto/vendor/chacha20poly1305-0.11.0/CHANGELOG.md       |   226 +
     system/crypto/vendor/chacha20poly1305-0.11.0/Cargo.lock         |   198 +
     system/crypto/vendor/chacha20poly1305-0.11.0/Cargo.toml         |   138 +
     system/crypto/vendor/chacha20poly1305-0.11.0/Cargo.toml.orig    |    46 +
     system/crypto/vendor/chacha20poly1305-0.11.0/LICENSE-APACHE     |   201 +
     system/crypto/vendor/chacha20poly1305-0.11.0/LICENSE-MIT        |    25 +
     system/crypto/vendor/chacha20poly1305-0.11.0/README.md          |    83 +
     system/crypto/vendor/chacha20poly1305-0.11.0/src/cipher.rs      |   112 +
     system/crypto/vendor/chacha20poly1305-0.11.0/src/lib.rs         |   319 +
     .../tests/data/wycheproof_chacha20poly1305_fail.blb             |   Bin 0 -> 2344 bytes
     .../tests/data/wycheproof_chacha20poly1305_pass.blb             |   Bin 0 -> 39033 bytes
     .../tests/data/wycheproof_xchacha20poly1305_fail.blb            |   Bin 0 -> 2356 bytes
     .../tests/data/wycheproof_xchacha20poly1305_pass.blb            |   Bin 0 -> 36716 bytes
     system/crypto/vendor/chacha20poly1305-0.11.0/tests/lib.rs       |   188 +
     system/crypto/vendor/cipher-0.5.3/.cargo-checksum.json          |     1 +
     system/crypto/vendor/cipher-0.5.3/.cargo_vcs_info.json          |     6 +
     system/crypto/vendor/cipher-0.5.3/CHANGELOG.md                  |   209 +
     system/crypto/vendor/cipher-0.5.3/Cargo.lock                    |   125 +
     system/crypto/vendor/cipher-0.5.3/Cargo.toml                    |   123 +
     system/crypto/vendor/cipher-0.5.3/Cargo.toml.orig               |    40 +
     system/crypto/vendor/cipher-0.5.3/LICENSE-APACHE                |   201 +
     system/crypto/vendor/cipher-0.5.3/LICENSE-MIT                   |    25 +
     system/crypto/vendor/cipher-0.5.3/README.md                     |    54 +
     system/crypto/vendor/cipher-0.5.3/src/block.rs                  |   416 +
     system/crypto/vendor/cipher-0.5.3/src/block/backends.rs         |   206 +
     system/crypto/vendor/cipher-0.5.3/src/block/ctx.rs              |   120 +
     system/crypto/vendor/cipher-0.5.3/src/dev.rs                    |     7 +
     system/crypto/vendor/cipher-0.5.3/src/dev/block_bench.rs        |   125 +
     system/crypto/vendor/cipher-0.5.3/src/dev/block_cipher.rs       |   168 +
     system/crypto/vendor/cipher-0.5.3/src/dev/block_mode.rs         |   176 +
     system/crypto/vendor/cipher-0.5.3/src/dev/stream.rs             |   180 +
     system/crypto/vendor/cipher-0.5.3/src/lib.rs                    |    40 +
     system/crypto/vendor/cipher-0.5.3/src/stream.rs                 |   319 +
     system/crypto/vendor/cipher-0.5.3/src/stream/core_api.rs        |   330 +
     system/crypto/vendor/cipher-0.5.3/src/stream/errors.rs          |    39 +
     system/crypto/vendor/cipher-0.5.3/src/stream/wrapper.rs         |   232 +
     system/crypto/vendor/cipher-0.5.3/src/tweak.rs                  |   152 +
     system/crypto/vendor/cipher-0.5.3/src/tweak/ctx.rs              |    41 +
     system/crypto/vendor/cipher-0.5.3/src/tweak/zero.rs             |   118 +
     .../vendor/cipher-0.5.3/tests/data/dummy_stream_cipher.blb      |   Bin 0 -> 84 bytes
     system/crypto/vendor/cipher-0.5.3/tests/stream.rs               |   177 +
     system/crypto/vendor/cmov-0.5.4/.cargo-checksum.json            |     1 +
     system/crypto/vendor/cmov-0.5.4/.cargo_vcs_info.json            |     6 +
     system/crypto/vendor/cmov-0.5.4/CHANGELOG.md                    |   162 +
     system/crypto/vendor/cmov-0.5.4/Cargo.lock                      |   621 +
     system/crypto/vendor/cmov-0.5.4/Cargo.toml                      |   105 +
     system/crypto/vendor/cmov-0.5.4/Cargo.toml.orig                 |    27 +
     system/crypto/vendor/cmov-0.5.4/LICENSE-APACHE                  |   202 +
     system/crypto/vendor/cmov-0.5.4/LICENSE-MIT                     |    25 +
     system/crypto/vendor/cmov-0.5.4/README.md                       |   124 +
     system/crypto/vendor/cmov-0.5.4/src/array.rs                    |    29 +
     system/crypto/vendor/cmov-0.5.4/src/backends.rs                 |    17 +
     system/crypto/vendor/cmov-0.5.4/src/backends/aarch64.rs         |   181 +
     system/crypto/vendor/cmov-0.5.4/src/backends/soft.rs            |   308 +
     system/crypto/vendor/cmov-0.5.4/src/backends/x86.rs             |   220 +
     system/crypto/vendor/cmov-0.5.4/src/lib.rs                      |   337 +
     system/crypto/vendor/cmov-0.5.4/src/macros.rs                   |    63 +
     system/crypto/vendor/cmov-0.5.4/src/slice.rs                    |   547 +
     system/crypto/vendor/cmov-0.5.4/tests/core_impls.rs             |   379 +
     system/crypto/vendor/cmov-0.5.4/tests/proptests.rs              |   128 +
     system/crypto/vendor/cmov-0.5.4/tests/regression.rs             |    50 +
     system/crypto/vendor/cpufeatures-0.3.2/.cargo-checksum.json     |     1 +
     system/crypto/vendor/cpufeatures-0.3.2/.cargo_vcs_info.json     |     6 +
     system/crypto/vendor/cpufeatures-0.3.2/CHANGELOG.md             |   215 +
     system/crypto/vendor/cpufeatures-0.3.2/Cargo.lock               |    16 +
     system/crypto/vendor/cpufeatures-0.3.2/Cargo.toml               |   110 +
     system/crypto/vendor/cpufeatures-0.3.2/Cargo.toml.orig          |    30 +
     system/crypto/vendor/cpufeatures-0.3.2/LICENSE-APACHE           |   201 +
     system/crypto/vendor/cpufeatures-0.3.2/LICENSE-MIT              |    25 +
     system/crypto/vendor/cpufeatures-0.3.2/README.md                |   288 +
     system/crypto/vendor/cpufeatures-0.3.2/build.rs                 |    80 +
     system/crypto/vendor/cpufeatures-0.3.2/src/aarch64.rs           |   599 +
     system/crypto/vendor/cpufeatures-0.3.2/src/lib.rs               |   107 +
     system/crypto/vendor/cpufeatures-0.3.2/src/loongarch64.rs       |   128 +
     system/crypto/vendor/cpufeatures-0.3.2/src/miri.rs              |    19 +
     system/crypto/vendor/cpufeatures-0.3.2/src/x86.rs               |   313 +
     system/crypto/vendor/cpufeatures-0.3.2/tests/aarch64.rs         |   253 +
     system/crypto/vendor/cpufeatures-0.3.2/tests/loongarch64.rs     |    34 +
     system/crypto/vendor/cpufeatures-0.3.2/tests/x86.rs             |   487 +
     system/crypto/vendor/crypto-common-0.2.2/.cargo-checksum.json   |     1 +
     system/crypto/vendor/crypto-common-0.2.2/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/crypto-common-0.2.2/CHANGELOG.md           |   113 +
     system/crypto/vendor/crypto-common-0.2.2/Cargo.lock             |   410 +
     system/crypto/vendor/crypto-common-0.2.2/Cargo.toml             |   102 +
     system/crypto/vendor/crypto-common-0.2.2/Cargo.toml.orig        |    31 +
     system/crypto/vendor/crypto-common-0.2.2/LICENSE-APACHE         |   201 +
     system/crypto/vendor/crypto-common-0.2.2/LICENSE-MIT            |    25 +
     system/crypto/vendor/crypto-common-0.2.2/README.md              |    44 +
     system/crypto/vendor/crypto-common-0.2.2/src/generate.rs        |    92 +
     system/crypto/vendor/crypto-common-0.2.2/src/hazmat.rs          |   363 +
     system/crypto/vendor/crypto-common-0.2.2/src/lib.rs             |   398 +
     system/crypto/vendor/ctutils-0.4.9/.cargo-checksum.json         |     1 +
     system/crypto/vendor/ctutils-0.4.9/.cargo_vcs_info.json         |     6 +
     system/crypto/vendor/ctutils-0.4.9/CHANGELOG.md                 |   213 +
     system/crypto/vendor/ctutils-0.4.9/Cargo.lock                   |   357 +
     system/crypto/vendor/ctutils-0.4.9/Cargo.toml                   |   115 +
     system/crypto/vendor/ctutils-0.4.9/Cargo.toml.orig              |    36 +
     system/crypto/vendor/ctutils-0.4.9/LICENSE-APACHE               |   202 +
     system/crypto/vendor/ctutils-0.4.9/LICENSE-MIT                  |    25 +
     system/crypto/vendor/ctutils-0.4.9/README.md                    |   131 +
     system/crypto/vendor/ctutils-0.4.9/src/choice.rs                |  1017 ++
     system/crypto/vendor/ctutils-0.4.9/src/ct_option.rs             |   916 ++
     system/crypto/vendor/ctutils-0.4.9/src/lib.rs                   |   143 +
     system/crypto/vendor/ctutils-0.4.9/src/primitives.rs            |   446 +
     system/crypto/vendor/ctutils-0.4.9/src/traits.rs                |    14 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_assign.rs      |   213 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_eq.rs          |   327 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_find.rs        |   127 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_gt.rs          |    99 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_index.rs       |    48 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_lookup.rs      |   161 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_lt.rs          |   152 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_neg.rs         |   206 +
     system/crypto/vendor/ctutils-0.4.9/src/traits/ct_select.rs      |   209 +
     system/crypto/vendor/ctutils-0.4.9/tests/ct_lookup.rs           |    88 +
     system/crypto/vendor/ctutils-0.4.9/tests/primitives.rs          |    86 +
     system/crypto/vendor/ctutils-0.4.9/tests/proptests.rs           |    90 +
     .../crypto/vendor/curve25519-dalek-5.1.1/.cargo-checksum.json   |     1 +
     .../crypto/vendor/curve25519-dalek-5.1.1/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/curve25519-dalek-5.1.1/ACKNOWLEDGEMENTS.md |    63 +
     system/crypto/vendor/curve25519-dalek-5.1.1/AGENTS.md           |    14 +
     system/crypto/vendor/curve25519-dalek-5.1.1/CHANGELOG.md        |   318 +
     system/crypto/vendor/curve25519-dalek-5.1.1/Cargo.lock          |  1285 ++
     system/crypto/vendor/curve25519-dalek-5.1.1/Cargo.toml          |   180 +
     system/crypto/vendor/curve25519-dalek-5.1.1/Cargo.toml.orig     |    90 +
     system/crypto/vendor/curve25519-dalek-5.1.1/LICENSE             |    32 +
     system/crypto/vendor/curve25519-dalek-5.1.1/Makefile            |    11 +
     system/crypto/vendor/curve25519-dalek-5.1.1/README.md           |   325 +
     .../vendor/curve25519-dalek-5.1.1/benches/dalek_benchmarks.rs   |   480 +
     system/crypto/vendor/curve25519-dalek-5.1.1/build.rs            |   162 +
     .../docs/assets/rustdoc-include-katex-header.html               |    12 +
     system/crypto/vendor/curve25519-dalek-5.1.1/docs/avx2-notes.md  |   140 +
     system/crypto/vendor/curve25519-dalek-5.1.1/docs/ifma-notes.md  |   580 +
     .../vendor/curve25519-dalek-5.1.1/docs/parallel-formulas.md     |   333 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/backend.rs      |   312 +
     .../crypto/vendor/curve25519-dalek-5.1.1/src/backend/serial.rs  |    49 +
     .../curve25519-dalek-5.1.1/src/backend/serial/curve_models.rs   |   567 +
     .../curve25519-dalek-5.1.1/src/backend/serial/fiat_u32.rs       |    26 +
     .../curve25519-dalek-5.1.1/src/backend/serial/fiat_u32/field.rs |   271 +
     .../curve25519-dalek-5.1.1/src/backend/serial/fiat_u64.rs       |    28 +
     .../curve25519-dalek-5.1.1/src/backend/serial/fiat_u64/field.rs |   262 +
     .../curve25519-dalek-5.1.1/src/backend/serial/scalar_mul.rs     |    36 +
     .../src/backend/serial/scalar_mul/pippenger.rs                  |   199 +
     .../src/backend/serial/scalar_mul/precomputed_straus.rs         |   118 +
     .../src/backend/serial/scalar_mul/straus.rs                     |   195 +
     .../src/backend/serial/scalar_mul/variable_base.rs              |    48 +
     .../src/backend/serial/scalar_mul/vartime_double_base.rs        |    62 +
     .../src/backend/serial/scalar_mul/vartime_triple_base.rs        |   268 +
     .../vendor/curve25519-dalek-5.1.1/src/backend/serial/u32.rs     |    22 +
     .../curve25519-dalek-5.1.1/src/backend/serial/u32/constants.rs  |  5004 ++++++
     .../curve25519-dalek-5.1.1/src/backend/serial/u32/field.rs      |   607 +
     .../curve25519-dalek-5.1.1/src/backend/serial/u32/scalar.rs     |   558 +
     .../vendor/curve25519-dalek-5.1.1/src/backend/serial/u64.rs     |    27 +
     .../curve25519-dalek-5.1.1/src/backend/serial/u64/constants.rs  |  8061 ++++++++++
     .../curve25519-dalek-5.1.1/src/backend/serial/u64/field.rs      |   723 +
     .../curve25519-dalek-5.1.1/src/backend/serial/u64/scalar.rs     |   518 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/backend/util.rs |    59 +
     .../crypto/vendor/curve25519-dalek-5.1.1/src/backend/vector.rs  |    22 +
     .../vendor/curve25519-dalek-5.1.1/src/backend/vector/avx2.rs    |    20 +
     .../curve25519-dalek-5.1.1/src/backend/vector/avx2/constants.rs |  1191 ++
     .../curve25519-dalek-5.1.1/src/backend/vector/avx2/edwards.rs   |   570 +
     .../curve25519-dalek-5.1.1/src/backend/vector/avx2/field.rs     |   988 ++
     .../vendor/curve25519-dalek-5.1.1/src/backend/vector/ifma.rs    |    20 +
     .../curve25519-dalek-5.1.1/src/backend/vector/ifma/constants.rs |  2064 +++
     .../curve25519-dalek-5.1.1/src/backend/vector/ifma/edwards.rs   |   337 +
     .../curve25519-dalek-5.1.1/src/backend/vector/ifma/field.rs     |   899 ++
     .../curve25519-dalek-5.1.1/src/backend/vector/packed_simd.rs    |   350 +
     .../curve25519-dalek-5.1.1/src/backend/vector/scalar_mul.rs     |    33 +
     .../src/backend/vector/scalar_mul/pippenger.rs                  |   176 +
     .../src/backend/vector/scalar_mul/precomputed_straus.rs         |   117 +
     .../src/backend/vector/scalar_mul/straus.rs                     |   118 +
     .../src/backend/vector/scalar_mul/variable_base.rs              |    44 +
     .../src/backend/vector/scalar_mul/vartime_double_base.rs        |    83 +
     .../src/backend/vector/scalar_mul/vartime_triple_base.rs        |   181 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/constants.rs    |   231 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/diagnostics.rs  |    25 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/edwards.rs      |  2791 ++++
     .../crypto/vendor/curve25519-dalek-5.1.1/src/edwards/affine.rs  |   114 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/field.rs        |   939 ++
     system/crypto/vendor/curve25519-dalek-5.1.1/src/lib.rs          |   109 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/lizard.rs       |    11 +
     .../crypto/vendor/curve25519-dalek-5.1.1/src/lizard/README.md   |   515 +
     .../vendor/curve25519-dalek-5.1.1/src/lizard/jacobi_quartic.rs  |    71 +
     .../curve25519-dalek-5.1.1/src/lizard/lizard_constants.rs       |    49 +
     .../curve25519-dalek-5.1.1/src/lizard/lizard_ristretto.rs       |   411 +
     .../vendor/curve25519-dalek-5.1.1/src/lizard/u32_constants.rs   |    46 +
     .../vendor/curve25519-dalek-5.1.1/src/lizard/u64_constants.rs   |    63 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/macros.rs       |   123 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/montgomery.rs   |   771 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/ristretto.rs    |  1740 +++
     .../vendor/curve25519-dalek-5.1.1/src/ristretto/elligator.rs    |   389 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/scalar.rs       |  2437 +++
     system/crypto/vendor/curve25519-dalek-5.1.1/src/traits.rs       |   429 +
     system/crypto/vendor/curve25519-dalek-5.1.1/src/window.rs       |   276 +
     .../crypto/vendor/curve25519-dalek-5.1.1/tests/build_tests.sh   |    88 +
     .../crypto/vendor/curve25519-dalek-5.1.1/vendor/ristretto.sage  |   881 ++
     .../vendor/curve25519-dalek-derive-0.1.1/.cargo-checksum.json   |     1 +
     .../vendor/curve25519-dalek-derive-0.1.1/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/curve25519-dalek-derive-0.1.1/CHANGELOG.md |     8 +
     system/crypto/vendor/curve25519-dalek-derive-0.1.1/Cargo.toml   |    34 +
     .../crypto/vendor/curve25519-dalek-derive-0.1.1/Cargo.toml.orig |    19 +
     .../crypto/vendor/curve25519-dalek-derive-0.1.1/LICENSE-APACHE  |   201 +
     system/crypto/vendor/curve25519-dalek-derive-0.1.1/LICENSE-MIT  |    23 +
     system/crypto/vendor/curve25519-dalek-derive-0.1.1/README.md    |   198 +
     system/crypto/vendor/curve25519-dalek-derive-0.1.1/src/lib.rs   |   466 +
     .../crypto/vendor/curve25519-dalek-derive-0.1.1/tests/tests.rs  |   148 +
     system/crypto/vendor/digest-0.11.3/.cargo-checksum.json         |     1 +
     system/crypto/vendor/digest-0.11.3/.cargo_vcs_info.json         |     6 +
     system/crypto/vendor/digest-0.11.3/CHANGELOG.md                 |   226 +
     system/crypto/vendor/digest-0.11.3/Cargo.lock                   |   492 +
     system/crypto/vendor/digest-0.11.3/Cargo.toml                   |   132 +
     system/crypto/vendor/digest-0.11.3/Cargo.toml.orig              |    43 +
     system/crypto/vendor/digest-0.11.3/LICENSE-APACHE               |   201 +
     system/crypto/vendor/digest-0.11.3/LICENSE-MIT                  |    26 +
     system/crypto/vendor/digest-0.11.3/README.md                    |   135 +
     system/crypto/vendor/digest-0.11.3/src/block_api.rs             |   163 +
     system/crypto/vendor/digest-0.11.3/src/block_api/ct_variable.rs |   205 +
     system/crypto/vendor/digest-0.11.3/src/buffer_macros.rs         |     3 +
     system/crypto/vendor/digest-0.11.3/src/buffer_macros/fixed.rs   |   488 +
     .../crypto/vendor/digest-0.11.3/src/buffer_macros/variable.rs   |   211 +
     system/crypto/vendor/digest-0.11.3/src/buffer_macros/xof.rs     |   319 +
     system/crypto/vendor/digest-0.11.3/src/dev.rs                   |   159 +
     system/crypto/vendor/digest-0.11.3/src/dev/fixed.rs             |    62 +
     system/crypto/vendor/digest-0.11.3/src/dev/mac.rs               |   163 +
     system/crypto/vendor/digest-0.11.3/src/dev/rng.rs               |    38 +
     system/crypto/vendor/digest-0.11.3/src/dev/variable.rs          |    79 +
     system/crypto/vendor/digest-0.11.3/src/dev/xof.rs               |    50 +
     system/crypto/vendor/digest-0.11.3/src/digest.rs                |   238 +
     system/crypto/vendor/digest-0.11.3/src/lib.rs                   |   261 +
     system/crypto/vendor/digest-0.11.3/src/mac.rs                   |   266 +
     system/crypto/vendor/digest-0.11.3/src/xof_fixed.rs             |   152 +
     .../digest-0.11.3/tests/data/fixed_hash_serialization.bin       |   Bin 0 -> 16 bytes
     system/crypto/vendor/digest-0.11.3/tests/dummy_fixed.rs         |   127 +
     system/crypto/vendor/ed25519-3.0.0/.cargo-checksum.json         |     1 +
     system/crypto/vendor/ed25519-3.0.0/.cargo_vcs_info.json         |     6 +
     system/crypto/vendor/ed25519-3.0.0/CHANGELOG.md                 |   279 +
     system/crypto/vendor/ed25519-3.0.0/Cargo.lock                   |   185 +
     system/crypto/vendor/ed25519-3.0.0/Cargo.toml                   |   138 +
     system/crypto/vendor/ed25519-3.0.0/Cargo.toml.orig              |    44 +
     system/crypto/vendor/ed25519-3.0.0/LICENSE-APACHE               |   201 +
     system/crypto/vendor/ed25519-3.0.0/LICENSE-MIT                  |    25 +
     system/crypto/vendor/ed25519-3.0.0/README.md                    |    72 +
     system/crypto/vendor/ed25519-3.0.0/src/hex.rs                   |    87 +
     system/crypto/vendor/ed25519-3.0.0/src/lib.rs                   |   481 +
     system/crypto/vendor/ed25519-3.0.0/src/pkcs8.rs                 |   379 +
     system/crypto/vendor/ed25519-3.0.0/tests/examples/pkcs8-v1.der  |   Bin 0 -> 48 bytes
     system/crypto/vendor/ed25519-3.0.0/tests/examples/pkcs8-v1.pem  |     3 +
     system/crypto/vendor/ed25519-3.0.0/tests/examples/pkcs8-v2.der  |   Bin 0 -> 116 bytes
     system/crypto/vendor/ed25519-3.0.0/tests/examples/pkcs8-v2.pem  |     5 +
     system/crypto/vendor/ed25519-3.0.0/tests/examples/pubkey.der    |   Bin 0 -> 44 bytes
     system/crypto/vendor/ed25519-3.0.0/tests/examples/pubkey.pem    |     3 +
     system/crypto/vendor/ed25519-3.0.0/tests/hex.rs                 |    61 +
     system/crypto/vendor/ed25519-3.0.0/tests/pkcs8.rs               |    85 +
     system/crypto/vendor/ed25519-dalek-3.0.0/.cargo-checksum.json   |     1 +
     system/crypto/vendor/ed25519-dalek-3.0.0/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/ed25519-dalek-3.0.0/.travis.yml            |    33 +
     system/crypto/vendor/ed25519-dalek-3.0.0/CHANGELOG.md           |    80 +
     system/crypto/vendor/ed25519-dalek-3.0.0/Cargo.lock             |  1340 ++
     system/crypto/vendor/ed25519-dalek-3.0.0/Cargo.toml             |   226 +
     system/crypto/vendor/ed25519-dalek-3.0.0/Cargo.toml.orig        |    92 +
     system/crypto/vendor/ed25519-dalek-3.0.0/LICENSE                |    28 +
     system/crypto/vendor/ed25519-dalek-3.0.0/README.md              |   172 +
     .../vendor/ed25519-dalek-3.0.0/benches/ed25519_benchmarks.rs    |    99 +
     .../ed25519-dalek-3.0.0/docs/assets/ed25519-malleability.png    |   Bin 0 -> 44136 bytes
     .../docs/assets/rustdoc-include-katex-header.html               |    12 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/batch.rs           |   251 +
     .../crypto/vendor/ed25519-dalek-3.0.0/src/batch/transcript.rs   |   380 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/constants.rs       |    32 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/context.rs         |   126 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/errors.rs          |   116 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/hazmat.rs          |   362 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/lib.rs             |   297 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/signature.rs       |   175 +
     system/crypto/vendor/ed25519-dalek-3.0.0/src/signing.rs         |  1009 ++
     system/crypto/vendor/ed25519-dalek-3.0.0/src/verifying.rs       |   759 +
     .../crypto/vendor/ed25519-dalek-3.0.0/src/verifying/stream.rs   |    45 +
     system/crypto/vendor/ed25519-dalek-3.0.0/tests/ed25519.rs       |   734 +
     .../vendor/ed25519-dalek-3.0.0/tests/examples/pkcs8-v1.der      |   Bin 0 -> 48 bytes
     .../vendor/ed25519-dalek-3.0.0/tests/examples/pkcs8-v2.der      |   Bin 0 -> 116 bytes
     .../crypto/vendor/ed25519-dalek-3.0.0/tests/examples/pubkey.der |   Bin 0 -> 44 bytes
     system/crypto/vendor/ed25519-dalek-3.0.0/tests/pkcs8.rs         |    87 +
     .../vendor/ed25519-dalek-3.0.0/tests/validation_criteria.rs     |   231 +
     system/crypto/vendor/ed25519-dalek-3.0.0/tests/x25519.rs        |    80 +
     system/crypto/vendor/fiat-crypto-0.3.0/.cargo-checksum.json     |     1 +
     system/crypto/vendor/fiat-crypto-0.3.0/.cargo_vcs_info.json     |     6 +
     system/crypto/vendor/fiat-crypto-0.3.0/AUTHORS                  |    17 +
     system/crypto/vendor/fiat-crypto-0.3.0/CONTRIBUTORS             |    29 +
     system/crypto/vendor/fiat-crypto-0.3.0/COPYRIGHT                |     7 +
     system/crypto/vendor/fiat-crypto-0.3.0/Cargo.lock               |     7 +
     system/crypto/vendor/fiat-crypto-0.3.0/Cargo.toml               |    38 +
     system/crypto/vendor/fiat-crypto-0.3.0/Cargo.toml.orig          |    19 +
     system/crypto/vendor/fiat-crypto-0.3.0/LICENSE-APACHE           |    15 +
     system/crypto/vendor/fiat-crypto-0.3.0/LICENSE-BSD-1            |    23 +
     system/crypto/vendor/fiat-crypto-0.3.0/LICENSE-MIT              |    21 +
     system/crypto/vendor/fiat-crypto-0.3.0/README.md                |    10 +
     system/crypto/vendor/fiat-crypto-0.3.0/src/curve25519_32.rs     |  1078 ++
     system/crypto/vendor/fiat-crypto-0.3.0/src/curve25519_64.rs     |   716 +
     .../crypto/vendor/fiat-crypto-0.3.0/src/curve25519_scalar_32.rs |  4884 ++++++
     .../crypto/vendor/fiat-crypto-0.3.0/src/curve25519_scalar_64.rs |  1918 +++
     .../vendor/fiat-crypto-0.3.0/src/curve25519_solinas_64.rs       |   506 +
     system/crypto/vendor/fiat-crypto-0.3.0/src/lib.rs               |    34 +
     system/crypto/vendor/fiat-crypto-0.3.0/src/p224_32.rs           |  3840 +++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p224_64.rs           |  1958 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p256_32.rs           |  4600 ++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p256_64.rs           |  1881 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p256_scalar_32.rs    |  5398 +++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p256_scalar_64.rs    |  2085 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p384_32.rs           |  9881 ++++++++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p384_64.rs           |  3659 +++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p384_scalar_32.rs    | 11465 ++++++++++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p384_scalar_64.rs    |  3713 +++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p434_64.rs           |  4568 ++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p448_solinas_32.rs   |  1766 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p448_solinas_64.rs   |   996 ++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p521_32.rs           |  1902 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/p521_64.rs           |  1107 ++
     system/crypto/vendor/fiat-crypto-0.3.0/src/poly1305_32.rs       |   593 +
     system/crypto/vendor/fiat-crypto-0.3.0/src/poly1305_64.rs       |   545 +
     .../crypto/vendor/fiat-crypto-0.3.0/src/secp256k1_dettman_32.rs |   226 +
     .../crypto/vendor/fiat-crypto-0.3.0/src/secp256k1_dettman_64.rs |   145 +
     .../vendor/fiat-crypto-0.3.0/src/secp256k1_montgomery_32.rs     |  5425 +++++++
     .../vendor/fiat-crypto-0.3.0/src/secp256k1_montgomery_64.rs     |  2045 +++
     .../fiat-crypto-0.3.0/src/secp256k1_montgomery_scalar_32.rs     |  5689 +++++++
     .../fiat-crypto-0.3.0/src/secp256k1_montgomery_scalar_64.rs     |  2105 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/sm2_32.rs            |  5270 +++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/sm2_64.rs            |  2037 +++
     system/crypto/vendor/fiat-crypto-0.3.0/src/sm2_scalar_32.rs     |  5686 +++++++
     system/crypto/vendor/fiat-crypto-0.3.0/src/sm2_scalar_64.rs     |  2085 +++
     .../crypto/vendor/find-msvc-tools-0.1.16/.cargo-checksum.json   |     1 +
     .../crypto/vendor/find-msvc-tools-0.1.16/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/find-msvc-tools-0.1.16/CHANGELOG.md        |   108 +
     system/crypto/vendor/find-msvc-tools-0.1.16/Cargo.lock          |     7 +
     system/crypto/vendor/find-msvc-tools-0.1.16/Cargo.toml          |    49 +
     system/crypto/vendor/find-msvc-tools-0.1.16/Cargo.toml.orig     |    14 +
     system/crypto/vendor/find-msvc-tools-0.1.16/LICENSE-APACHE      |   201 +
     system/crypto/vendor/find-msvc-tools-0.1.16/LICENSE-MIT         |    25 +
     system/crypto/vendor/find-msvc-tools-0.1.16/README.md           |    30 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/com.rs          |   127 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/find_tools.rs   |  1603 ++
     system/crypto/vendor/find-msvc-tools-0.1.16/src/lib.rs          |    31 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/registry.rs     |   191 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/setup_config.rs |   412 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/tool.rs         |    45 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/vs_instances.rs |   199 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/winapi.rs       |   147 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/windows_link.rs |    20 +
     system/crypto/vendor/find-msvc-tools-0.1.16/src/windows_sys.rs  |    17 +
     .../vendor/find-msvc-tools-0.1.16/src/windows_sys_bindings.rs   |   115 +
     system/crypto/vendor/getrandom-0.2.17/.cargo-checksum.json      |     1 +
     system/crypto/vendor/getrandom-0.2.17/.cargo_vcs_info.json      |     6 +
     system/crypto/vendor/getrandom-0.2.17/CHANGELOG.md              |   508 +
     system/crypto/vendor/getrandom-0.2.17/Cargo.lock                |   413 +
     system/crypto/vendor/getrandom-0.2.17/Cargo.toml                |   121 +
     system/crypto/vendor/getrandom-0.2.17/Cargo.toml.orig           |    67 +
     system/crypto/vendor/getrandom-0.2.17/LICENSE-APACHE            |   201 +
     system/crypto/vendor/getrandom-0.2.17/LICENSE-MIT               |    26 +
     system/crypto/vendor/getrandom-0.2.17/README.md                 |    81 +
     system/crypto/vendor/getrandom-0.2.17/SECURITY.md               |    13 +
     system/crypto/vendor/getrandom-0.2.17/benches/buffer.rs         |    71 +
     system/crypto/vendor/getrandom-0.2.17/src/apple-other.rs        |    24 +
     system/crypto/vendor/getrandom-0.2.17/src/custom.rs             |   105 +
     system/crypto/vendor/getrandom-0.2.17/src/error.rs              |   189 +
     system/crypto/vendor/getrandom-0.2.17/src/error_impls.rs        |    15 +
     system/crypto/vendor/getrandom-0.2.17/src/espidf.rs             |    18 +
     system/crypto/vendor/getrandom-0.2.17/src/fuchsia.rs            |    13 +
     system/crypto/vendor/getrandom-0.2.17/src/getentropy.rs         |    21 +
     system/crypto/vendor/getrandom-0.2.17/src/getrandom.rs          |    25 +
     system/crypto/vendor/getrandom-0.2.17/src/hermit.rs             |    29 +
     system/crypto/vendor/getrandom-0.2.17/src/js.rs                 |   155 +
     system/crypto/vendor/getrandom-0.2.17/src/lazy.rs               |    56 +
     system/crypto/vendor/getrandom-0.2.17/src/lib.rs                |   407 +
     system/crypto/vendor/getrandom-0.2.17/src/linux_android.rs      |     7 +
     .../vendor/getrandom-0.2.17/src/linux_android_with_fallback.rs  |    33 +
     system/crypto/vendor/getrandom-0.2.17/src/netbsd.rs             |    46 +
     system/crypto/vendor/getrandom-0.2.17/src/rdrand.rs             |   121 +
     system/crypto/vendor/getrandom-0.2.17/src/solaris.rs            |    34 +
     system/crypto/vendor/getrandom-0.2.17/src/solid.rs              |    18 +
     system/crypto/vendor/getrandom-0.2.17/src/use_file.rs           |   120 +
     system/crypto/vendor/getrandom-0.2.17/src/util.rs               |    35 +
     system/crypto/vendor/getrandom-0.2.17/src/util_libc.rs          |   162 +
     system/crypto/vendor/getrandom-0.2.17/src/vxworks.rs            |    29 +
     system/crypto/vendor/getrandom-0.2.17/src/wasi.rs               |    17 +
     system/crypto/vendor/getrandom-0.2.17/src/windows.rs            |    60 +
     system/crypto/vendor/getrandom-0.2.17/tests/common/mod.rs       |   100 +
     system/crypto/vendor/getrandom-0.2.17/tests/custom.rs           |    54 +
     system/crypto/vendor/getrandom-0.2.17/tests/normal.rs           |    11 +
     system/crypto/vendor/getrandom-0.2.17/tests/rdrand.rs           |    22 +
     system/crypto/vendor/hybrid-array-0.4.16/.cargo-checksum.json   |     1 +
     system/crypto/vendor/hybrid-array-0.4.16/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/hybrid-array-0.4.16/.clippy.toml           |     2 +
     system/crypto/vendor/hybrid-array-0.4.16/.codecov.yml           |     5 +
     system/crypto/vendor/hybrid-array-0.4.16/.github/dependabot.yml |    12 +
     .../hybrid-array-0.4.16/.github/workflows/hybrid-array.yml      |   125 +
     .../vendor/hybrid-array-0.4.16/.github/workflows/publish.yml    |    26 +
     system/crypto/vendor/hybrid-array-0.4.16/CHANGELOG.md           |   246 +
     system/crypto/vendor/hybrid-array-0.4.16/Cargo.lock             |   178 +
     system/crypto/vendor/hybrid-array-0.4.16/Cargo.toml             |   141 +
     system/crypto/vendor/hybrid-array-0.4.16/Cargo.toml.orig        |    80 +
     system/crypto/vendor/hybrid-array-0.4.16/LICENSE-APACHE         |   201 +
     system/crypto/vendor/hybrid-array-0.4.16/LICENSE-MIT            |    25 +
     system/crypto/vendor/hybrid-array-0.4.16/README.md              |    71 +
     system/crypto/vendor/hybrid-array-0.4.16/src/flatten.rs         |   137 +
     system/crypto/vendor/hybrid-array-0.4.16/src/from_fn.rs         |   106 +
     system/crypto/vendor/hybrid-array-0.4.16/src/iter.rs            |   132 +
     system/crypto/vendor/hybrid-array-0.4.16/src/lib.rs             |  1231 ++
     system/crypto/vendor/hybrid-array-0.4.16/src/serde.rs           |    98 +
     system/crypto/vendor/hybrid-array-0.4.16/src/sizes.rs           |  1255 ++
     system/crypto/vendor/hybrid-array-0.4.16/src/traits.rs          |   289 +
     system/crypto/vendor/hybrid-array-0.4.16/tests/ctutils.rs       |    42 +
     system/crypto/vendor/hybrid-array-0.4.16/tests/mod.rs           |   583 +
     system/crypto/vendor/hybrid-array-0.4.16/tests/subtle.rs        |    29 +
     system/crypto/vendor/inout-0.2.6/.cargo-checksum.json           |     1 +
     system/crypto/vendor/inout-0.2.6/.cargo_vcs_info.json           |     6 +
     system/crypto/vendor/inout-0.2.6/CHANGELOG.md                   |    89 +
     system/crypto/vendor/inout-0.2.6/Cargo.lock                     |    35 +
     system/crypto/vendor/inout-0.2.6/Cargo.toml                     |    91 +
     system/crypto/vendor/inout-0.2.6/Cargo.toml.orig                |    22 +
     system/crypto/vendor/inout-0.2.6/LICENSE-APACHE                 |   201 +
     system/crypto/vendor/inout-0.2.6/LICENSE-MIT                    |    26 +
     system/crypto/vendor/inout-0.2.6/README.md                      |    40 +
     system/crypto/vendor/inout-0.2.6/src/errors.rs                  |    53 +
     system/crypto/vendor/inout-0.2.6/src/inout.rs                   |   224 +
     system/crypto/vendor/inout-0.2.6/src/inout_buf.rs               |   326 +
     system/crypto/vendor/inout-0.2.6/src/lib.rs                     |    21 +
     system/crypto/vendor/inout-0.2.6/src/reserved.rs                |   261 +
     system/crypto/vendor/inout-0.2.6/tests/reserved.rs              |   104 +
     system/crypto/vendor/inout-0.2.6/tests/split-inout.rs           |    36 +
     system/crypto/vendor/libc-0.2.192/.cargo-checksum.json          |     1 +
     system/crypto/vendor/libc-0.2.192/.cargo_vcs_info.json          |     6 +
     system/crypto/vendor/libc-0.2.192/CHANGELOG.md                  |  1495 ++
     system/crypto/vendor/libc-0.2.192/Cargo.lock                    |    16 +
     system/crypto/vendor/libc-0.2.192/Cargo.toml                    |   237 +
     system/crypto/vendor/libc-0.2.192/Cargo.toml.orig               |   233 +
     system/crypto/vendor/libc-0.2.192/LICENSE-APACHE                |   176 +
     system/crypto/vendor/libc-0.2.192/LICENSE-MIT                   |    25 +
     system/crypto/vendor/libc-0.2.192/README.md                     |   101 +
     system/crypto/vendor/libc-0.2.192/build.rs                      |   630 +
     system/crypto/vendor/libc-0.2.192/src/fuchsia/aarch64.rs        |   100 +
     system/crypto/vendor/libc-0.2.192/src/fuchsia/mod.rs            |  4197 +++++
     system/crypto/vendor/libc-0.2.192/src/fuchsia/riscv64.rs        |    68 +
     system/crypto/vendor/libc-0.2.192/src/fuchsia/x86_64.rs         |   152 +
     system/crypto/vendor/libc-0.2.192/src/helenos.rs                |    77 +
     system/crypto/vendor/libc-0.2.192/src/hermit.rs                 |   562 +
     system/crypto/vendor/libc-0.2.192/src/lib.rs                    |   369 +
     system/crypto/vendor/libc-0.2.192/src/macros.rs                 |  1655 ++
     system/crypto/vendor/libc-0.2.192/src/new/aix/mod.rs            |     6 +
     system/crypto/vendor/libc-0.2.192/src/new/aix/unistd.rs         |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/libc/signal.rs  |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/libc/unistd.rs  |     7 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/libpthread/mod.rs  |    20 +
     .../src/new/apple/libpthread/pthread_/introspection.rs          |    36 +
     .../libc-0.2.192/src/new/apple/libpthread/pthread_/pthread.rs   |    76 +
     .../src/new/apple/libpthread/pthread_/pthread_impl.rs           |    12 +
     .../src/new/apple/libpthread/pthread_/pthread_spis.rs           |    14 +
     .../libc-0.2.192/src/new/apple/libpthread/pthread_/qos.rs       |    25 +
     .../libc-0.2.192/src/new/apple/libpthread/pthread_/sched.rs     |     9 +
     .../libc-0.2.192/src/new/apple/libpthread/pthread_/spawn.rs     |    16 +
     .../libc-0.2.192/src/new/apple/libpthread/pthread_/stack_np.rs  |    12 +
     .../src/new/apple/libpthread/sys/_pthread/_pthread_types.rs     |    79 +
     .../vendor/libc-0.2.192/src/new/apple/libpthread/sys/mod.rs     |    14 +
     .../vendor/libc-0.2.192/src/new/apple/libpthread/sys/qos.rs     |    22 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/mod.rs          |    19 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/arm/_mcontext.rs      |    15 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/i386/_mcontext.rs     |    15 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/mach/arm/_structs.rs  |    37 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/mach/i386/_structs.rs |    92 +
     .../libc-0.2.192/src/new/apple/xnu/mach/machine/_structs.rs     |    13 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/xnu/mach/mod.rs |    20 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/machine/_mcontext.rs  |    11 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/xnu/mod.rs      |    36 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/xnu/net/bpf.rs  |    61 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/xnu/net/mod.rs  |     6 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/xnu/netinet/mod.rs |     5 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/xnu/netinet/tcp.rs |    84 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/netinet6/in6_var.rs   |    36 +
     .../vendor/libc-0.2.192/src/new/apple/xnu/netinet6/mod.rs       |     6 +
     .../libc-0.2.192/src/new/apple/xnu/sys/_types/_ucontext.rs      |    17 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/xnu/sys/ioccom.rs  |    49 +
     system/crypto/vendor/libc-0.2.192/src/new/apple/xnu/sys/mod.rs  |    18 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/xnu/sys/signal.rs  |     6 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/xnu/sys/sockio.rs  |    86 +
     .../crypto/vendor/libc-0.2.192/src/new/apple/xnu/sys/ttycom.rs  |    93 +
     .../libc-0.2.192/src/new/bionic_libc/kernel_uapi/linux/fs.rs    |    27 +
     .../libc-0.2.192/src/new/bionic_libc/kernel_uapi/linux/mod.rs   |     6 +
     .../libc-0.2.192/src/new/bionic_libc/kernel_uapi/linux/types.rs |    21 +
     .../vendor/libc-0.2.192/src/new/bionic_libc/kernel_uapi/mod.rs  |     3 +
     system/crypto/vendor/libc-0.2.192/src/new/bionic_libc/mod.rs    |    10 +
     .../crypto/vendor/libc-0.2.192/src/new/bionic_libc/pthread.rs   |    43 +
     .../crypto/vendor/libc-0.2.192/src/new/bionic_libc/sys/mod.rs   |     3 +
     .../vendor/libc-0.2.192/src/new/bionic_libc/sys/socket.rs       |    51 +
     system/crypto/vendor/libc-0.2.192/src/new/bionic_libc/unistd.rs |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/common/bsd.rs         |     1 +
     .../crypto/vendor/libc-0.2.192/src/new/common/freebsd_like.rs   |     1 +
     .../crypto/vendor/libc-0.2.192/src/new/common/linux_like/fs.rs  |    73 +
     .../crypto/vendor/libc-0.2.192/src/new/common/linux_like/mod.rs |    12 +
     .../vendor/libc-0.2.192/src/new/common/linux_like/pthread.rs    |    28 +
     system/crypto/vendor/libc-0.2.192/src/new/common/mod.rs         |    39 +
     system/crypto/vendor/libc-0.2.192/src/new/common/netbsd_like.rs |     1 +
     system/crypto/vendor/libc-0.2.192/src/new/common/posix/mod.rs   |    15 +
     .../crypto/vendor/libc-0.2.192/src/new/common/posix/pthread.rs  |   332 +
     .../crypto/vendor/libc-0.2.192/src/new/common/posix/unistd.rs   |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/common/solarish.rs    |     1 +
     system/crypto/vendor/libc-0.2.192/src/new/cygwin/mod.rs         |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/cygwin/unistd.rs      |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/dragonfly/mod.rs      |     6 +
     system/crypto/vendor/libc-0.2.192/src/new/dragonfly/unistd.rs   |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/emscripten/mod.rs     |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/emscripten/pthread.rs |    16 +
     system/crypto/vendor/libc-0.2.192/src/new/emscripten/sched.rs   |    38 +
     system/crypto/vendor/libc-0.2.192/src/new/emscripten/unistd.rs  |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/espidf/mod.rs         |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/mod.rs        |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/net/dlt.rs    |    20 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/net/if_mib.rs |    48 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/net/mod.rs    |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/net/route.rs  |    39 +
     .../vendor/libc-0.2.192/src/new/freebsd/netinet6/in6_var.rs     |   107 +
     .../crypto/vendor/libc-0.2.192/src/new/freebsd/netinet6/mod.rs  |     5 +
     .../vendor/libc-0.2.192/src/new/freebsd/sys/elf_common.rs       |    20 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/sys/file.rs   |    46 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/sys/ioccom.rs |    49 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/sys/mod.rs    |     8 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/sys/socket.rs |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/freebsd/unistd.rs     |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/fuchsia/mod.rs        |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/fuchsia/unistd.rs     |     7 +
     .../vendor/libc-0.2.192/src/new/glibc/bits/signum_generic.rs    |    19 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/io.rs           |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/io/sys/mod.rs   |     6 +
     .../crypto/vendor/libc-0.2.192/src/new/glibc/io/sys/statvfs.rs  |    15 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/mod.rs          |    68 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/posix/unistd.rs |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/signal.rs       |    10 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/socket/mod.rs   |     6 +
     .../vendor/libc-0.2.192/src/new/glibc/socket/sys/socket.rs      |    20 +
     system/crypto/vendor/libc-0.2.192/src/new/glibc/sys.rs          |    18 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/mips/mod.rs       |     6 +
     .../libc-0.2.192/src/new/glibc/sysdeps/mips/nptl/bits/mod.rs    |     3 +
     .../src/new/glibc/sysdeps/mips/nptl/bits/struct_mutex.rs        |    19 +
     .../src/new/glibc/sysdeps/nptl/bits/struct_mutex.rs             |    20 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/nptl/mod.rs       |    29 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/nptl/pthread.rs   |    82 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/powerpc/mod.rs    |     6 +
     .../libc-0.2.192/src/new/glibc/sysdeps/powerpc/nptl/bits/mod.rs |     3 +
     .../src/new/glibc/sysdeps/powerpc/nptl/bits/struct_mutex.rs     |    19 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/s390/mod.rs       |     6 +
     .../libc-0.2.192/src/new/glibc/sysdeps/s390/nptl/bits/mod.rs    |     3 +
     .../src/new/glibc/sysdeps/s390/nptl/bits/struct_mutex.rs        |    19 +
     .../src/new/glibc/sysdeps/unix/linux/bits/sigaction.rs          |    31 +
     .../src/new/glibc/sysdeps/unix/linux/bits/signum_arch.rs        |    28 +
     .../src/new/glibc/sysdeps/unix/linux/bits/socket.rs             |     3 +
     .../src/new/glibc/sysdeps/unix/linux/bits/socket_type.rs        |    20 +
     .../src/new/glibc/sysdeps/unix/linux/bits/statvfs.rs            |    53 +
     .../src/new/glibc/sysdeps/unix/linux/bits/types/mod.rs          |     5 +
     .../src/new/glibc/sysdeps/unix/linux/bits/types/siginfo_t.rs    |   267 +
     .../src/new/glibc/sysdeps/unix/linux/mips/bits/sigaction.rs     |    29 +
     .../src/new/glibc/sysdeps/unix/linux/mips/bits/signum_arch.rs   |    28 +
     .../src/new/glibc/sysdeps/unix/linux/mips/bits/socket_type.rs   |    20 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/unix/linux/mod.rs |    70 +
     .../libc-0.2.192/src/new/glibc/sysdeps/unix/linux/net/route.rs  |    30 +
     .../src/new/glibc/sysdeps/unix/linux/s390/bits/sigaction.rs     |    27 +
     .../src/new/glibc/sysdeps/unix/linux/sparc/bits/sigaction.rs    |    28 +
     .../src/new/glibc/sysdeps/unix/linux/sparc/bits/signum_arch.rs  |    28 +
     .../src/new/glibc/sysdeps/unix/linux/sparc/bits/socket_type.rs  |    20 +
     .../libc-0.2.192/src/new/glibc/sysdeps/unix/linux/sys/mod.rs    |     5 +
     .../libc-0.2.192/src/new/glibc/sysdeps/unix/linux/sys/mount.rs  |    36 +
     .../vendor/libc-0.2.192/src/new/glibc/sysdeps/unix/mod.rs       |     6 +
     .../crypto/vendor/libc-0.2.192/src/new/glibc/sysdeps/x86/mod.rs |     6 +
     .../libc-0.2.192/src/new/glibc/sysdeps/x86/nptl/bits/mod.rs     |     3 +
     .../src/new/glibc/sysdeps/x86/nptl/bits/struct_mutex.rs         |    19 +
     system/crypto/vendor/libc-0.2.192/src/new/haiku/mod.rs          |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/haiku/unistd.rs       |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/abi/errno.rs  |    43 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/bits.rs       |    11 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/dirent_mod.rs |    25 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/errno.rs      |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/fibril.rs     |    33 +
     .../crypto/vendor/libc-0.2.192/src/new/helenos/fibril_synch.rs  |    64 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/inet/addr.rs  |    26 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/inet/dnsr.rs  |    23 +
     .../crypto/vendor/libc-0.2.192/src/new/helenos/inet/endpoint.rs |    23 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/inet/tcp.rs   |    74 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/ipc/mod.rs    |    12 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/loc.rs        |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/mod.rs        |    29 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/offset.rs     |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/stdio.rs      |    34 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/stdlib.rs     |    18 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/time.rs       |    20 +
     system/crypto/vendor/libc-0.2.192/src/new/helenos/vfs/vfs.rs    |    43 +
     system/crypto/vendor/libc-0.2.192/src/new/hermit_abi/mod.rs     |     3 +
     system/crypto/vendor/libc-0.2.192/src/new/horizon/mod.rs        |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/hurd/mod.rs           |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/illumos/mod.rs        |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/illumos/unistd.rs     |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/l4re/mod.rs           |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/l4re/packet.rs        |    29 +
     .../libc-0.2.192/src/new/linux_uapi/arch/mips/asm/socket.rs     |   180 +
     .../libc-0.2.192/src/new/linux_uapi/arch/powerpc/asm/socket.rs  |    15 +
     .../libc-0.2.192/src/new/linux_uapi/arch/sparc/asm/socket.rs    |   190 +
     system/crypto/vendor/libc-0.2.192/src/new/linux_uapi/asm/mod.rs |    21 +
     .../crypto/vendor/libc-0.2.192/src/new/linux_uapi/asm/socket.rs |   223 +
     .../crypto/vendor/libc-0.2.192/src/new/linux_uapi/linux/can.rs  |   143 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/can/bcm.rs     |    52 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/can/error.rs   |    73 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/can/j1939.rs   |    62 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/can/netlink.rs |   125 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/can/raw.rs     |    18 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/capability.rs  |    70 +
     .../crypto/vendor/libc-0.2.192/src/new/linux_uapi/linux/fs.rs   |    31 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/fsverity.rs    |    75 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/futex.rs       |    76 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/if_addr.rs     |    37 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/if_link.rs     |    83 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/if_packet.rs   |   258 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/keyctl.rs      |    69 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/membarrier.rs  |    20 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/mmc/ioctl.rs   |    47 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/mmc/mod.rs     |     5 +
     .../crypto/vendor/libc-0.2.192/src/new/linux_uapi/linux/mod.rs  |    21 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/mount.rs       |    68 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/netlink.rs     |   177 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/pidfd.rs       |    59 +
     .../crypto/vendor/libc-0.2.192/src/new/linux_uapi/linux/sctp.rs |   175 +
     .../crypto/vendor/libc-0.2.192/src/new/linux_uapi/linux/tls.rs  |   177 +
     .../vendor/libc-0.2.192/src/new/linux_uapi/linux/types.rs       |    17 +
     system/crypto/vendor/libc-0.2.192/src/new/linux_uapi/mod.rs     |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/mod.rs                |   315 +
     .../crypto/vendor/libc-0.2.192/src/new/musl/arch/generic/mod.rs |     8 +
     .../vendor/libc-0.2.192/src/new/musl/arch/mips/bits/socket.rs   |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/arch/mips/mod.rs |     8 +
     .../vendor/libc-0.2.192/src/new/musl/arch/mips64/bits/socket.rs |     7 +
     .../crypto/vendor/libc-0.2.192/src/new/musl/arch/mips64/mod.rs  |     8 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/arch/mod.rs      |    11 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/mod.rs           |    35 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/pthread.rs       |    63 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/sched.rs         |    38 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/signal.rs        |   226 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/sys/socket.rs    |   107 +
     system/crypto/vendor/libc-0.2.192/src/new/musl/unistd.rs        |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/mod.rs         |    14 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/net/if_.rs     |   101 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/file.rs    |    16 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/ipc.rs     |    17 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/mman.rs    |    13 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/mod.rs     |    12 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/socket.rs  |    44 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/statvfs.rs |    50 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/time.rs    |    15 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/timex.rs   |    95 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/sys/types.rs   |    16 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/unistd.rs      |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/utmp_.rs       |    33 +
     system/crypto/vendor/libc-0.2.192/src/new/netbsd/utmpx_.rs      |    92 +
     system/crypto/vendor/libc-0.2.192/src/new/newlib/mod.rs         |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/newlib/unistd.rs      |   159 +
     system/crypto/vendor/libc-0.2.192/src/new/nto/mod.rs            |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/nto/net/bpf.rs        |    83 +
     system/crypto/vendor/libc-0.2.192/src/new/nto/net/if_.rs        |    67 +
     system/crypto/vendor/libc-0.2.192/src/new/nto/unistd.rs         |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/nuttx/mod.rs          |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/nuttx/unistd.rs       |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/mod.rs        |     9 +
     .../vendor/libc-0.2.192/src/new/openbsd/netinet/if_ether.rs     |    97 +
     .../crypto/vendor/libc-0.2.192/src/new/openbsd/netinet/mod.rs   |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/sys/ipc.rs    |    17 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/sys/mod.rs    |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/sys/sched.rs  |    22 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/sys/select.rs |    11 +
     .../crypto/vendor/libc-0.2.192/src/new/openbsd/sys/sensors.rs   |    80 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/sys/sysctl.rs |    35 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/unistd.rs     |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/uvm/mod.rs    |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/openbsd/uvm/uvmexp.rs |   117 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/mod.rs           |    12 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_error.rs    |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_fs.rs       |    14 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_heap.rs     |     8 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_log.rs      |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_prng.rs     |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_sfs.rs      |    23 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_time.rs     |    18 +
     system/crypto/vendor/libc-0.2.192/src/new/qtee/qsee_timer.rs    |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/dlfcn.rs         |    26 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/errno.rs         |   154 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/fcntl.rs         |    51 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/limits.rs        |    67 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/mod.rs           |   337 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/mqueue.rs        |    74 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/pthread.rs       |   275 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/semaphore.rs     |    13 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/signal.rs        |   119 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/stdio.rs         |    77 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/stdlib.rs        |    67 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/sys/mman.rs      |    55 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/sys/mod.rs       |     6 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/sys/sched.rs     |    27 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/sys/stat.rs      |    36 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/sys/types.rs     |     9 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/time.rs          |    46 +
     system/crypto/vendor/libc-0.2.192/src/new/qurt/unistd.rs        |   267 +
     system/crypto/vendor/libc-0.2.192/src/new/redox/mod.rs          |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/relibc/mod.rs         |     6 +
     system/crypto/vendor/libc-0.2.192/src/new/relibc/unistd.rs      |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/rtems/mod.rs          |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/sgx/mod.rs            |     1 +
     system/crypto/vendor/libc-0.2.192/src/new/sgx/unistd.rs         |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/solaris/mod.rs        |     5 +
     system/crypto/vendor/libc-0.2.192/src/new/solaris/unistd.rs     |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/solid/mod.rs          |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/teeos/mod.rs          |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/trusty/mod.rs         |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/uclibc/mod.rs         |    20 +
     system/crypto/vendor/libc-0.2.192/src/new/uclibc/pthread.rs     |    66 +
     system/crypto/vendor/libc-0.2.192/src/new/uclibc/socket.rs      |    63 +
     .../src/new/uclibc/sysdeps/linux/common/bits/mod.rs             |     6 +
     .../src/new/uclibc/sysdeps/linux/common/bits/siginfo.rs         |   229 +
     .../vendor/libc-0.2.192/src/new/uclibc/sysdeps/linux/mod.rs     |    12 +
     system/crypto/vendor/libc-0.2.192/src/new/uclibc/unistd.rs      |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/ucrt/mod.rs           |     4 +
     system/crypto/vendor/libc-0.2.192/src/new/vita/mod.rs           |     2 +
     system/crypto/vendor/libc-0.2.192/src/new/vxworks/mod.rs        |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/vxworks/unistd.rs     |     7 +
     system/crypto/vendor/libc-0.2.192/src/new/wasi/mod.rs           |     3 +
     system/crypto/vendor/libc-0.2.192/src/new/xous/mod.rs           |     2 +
     system/crypto/vendor/libc-0.2.192/src/primitives.rs             |    58 +
     system/crypto/vendor/libc-0.2.192/src/psp.rs                    |  4131 +++++
     system/crypto/vendor/libc-0.2.192/src/qtee/mod.rs               |     8 +
     system/crypto/vendor/libc-0.2.192/src/qurt/mod.rs               |    18 +
     system/crypto/vendor/libc-0.2.192/src/sgx.rs                    |    17 +
     system/crypto/vendor/libc-0.2.192/src/solid/aarch64.rs          |     1 +
     system/crypto/vendor/libc-0.2.192/src/solid/arm.rs              |     1 +
     system/crypto/vendor/libc-0.2.192/src/solid/mod.rs              |   878 ++
     system/crypto/vendor/libc-0.2.192/src/switch.rs                 |    19 +
     system/crypto/vendor/libc-0.2.192/src/teeos/mod.rs              |  1348 ++
     system/crypto/vendor/libc-0.2.192/src/trusty.rs                 |    73 +
     system/crypto/vendor/libc-0.2.192/src/types.rs                  |   142 +
     system/crypto/vendor/libc-0.2.192/src/unix/aix/mod.rs           |  3396 ++++
     system/crypto/vendor/libc-0.2.192/src/unix/aix/powerpc64.rs     |   439 +
     system/crypto/vendor/libc-0.2.192/src/unix/bsd/apple/b32/mod.rs |    75 +
     .../vendor/libc-0.2.192/src/unix/bsd/apple/b64/aarch64/mod.rs   |    15 +
     system/crypto/vendor/libc-0.2.192/src/unix/bsd/apple/b64/mod.rs |    80 +
     .../vendor/libc-0.2.192/src/unix/bsd/apple/b64/x86_64/mod.rs    |    79 +
     system/crypto/vendor/libc-0.2.192/src/unix/bsd/apple/mod.rs     |  5603 +++++++
     .../libc-0.2.192/src/unix/bsd/freebsdlike/dragonfly/mod.rs      |  1483 ++
     .../libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/aarch64.rs    |    43 +
     .../vendor/libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/arm.rs |    27 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd11/b32.rs           |    29 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd11/b64.rs           |    28 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd11/mod.rs           |   336 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd12/mod.rs           |   371 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd12/x86_64.rs        |     7 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd13/mod.rs           |   415 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd13/x86_64.rs        |     7 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd14/mod.rs           |   416 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd14/x86_64.rs        |    14 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd15/mod.rs           |   418 +
     .../src/unix/bsd/freebsdlike/freebsd/freebsd15/x86_64.rs        |    14 +
     .../vendor/libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/mod.rs |  5358 +++++++
     .../libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/powerpc.rs    |    30 +
     .../libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/powerpc64.rs  |    31 +
     .../libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/riscv64.rs    |    44 +
     .../vendor/libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/x86.rs |    52 +
     .../libc-0.2.192/src/unix/bsd/freebsdlike/freebsd/x86_64/mod.rs |   187 +
     .../crypto/vendor/libc-0.2.192/src/unix/bsd/freebsdlike/mod.rs  |  1962 +++
     system/crypto/vendor/libc-0.2.192/src/unix/bsd/mod.rs           |   969 ++
     .../crypto/vendor/libc-0.2.192/src/unix/bsd/netbsdlike/mod.rs   |   929 ++
     .../libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/aarch64.rs      |   132 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/arm.rs   |    70 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/mips.rs  |    11 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/mod.rs   |  2503 +++
     .../libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/powerpc.rs      |    10 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/riscv64.rs      |    97 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/sparc64.rs      |     7 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/x86.rs   |     5 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/netbsd/x86_64.rs       |    59 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/aarch64.rs     |    20 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/arm.rs  |     5 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/mips64.rs      |     4 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/mod.rs  |  2128 +++
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/powerpc.rs     |     5 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/powerpc64.rs   |     5 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/riscv64.rs     |    25 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/sparc64.rs     |     4 +
     .../vendor/libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/x86.rs  |     5 +
     .../libc-0.2.192/src/unix/bsd/netbsdlike/openbsd/x86_64.rs      |    65 +
     system/crypto/vendor/libc-0.2.192/src/unix/cygwin/mod.rs        |  2405 +++
     system/crypto/vendor/libc-0.2.192/src/unix/haiku/b32.rs         |    18 +
     system/crypto/vendor/libc-0.2.192/src/unix/haiku/b64.rs         |    18 +
     system/crypto/vendor/libc-0.2.192/src/unix/haiku/bsd.rs         |   153 +
     system/crypto/vendor/libc-0.2.192/src/unix/haiku/mod.rs         |  2011 +++
     system/crypto/vendor/libc-0.2.192/src/unix/haiku/native.rs      |  1390 ++
     system/crypto/vendor/libc-0.2.192/src/unix/haiku/x86_64.rs      |    58 +
     system/crypto/vendor/libc-0.2.192/src/unix/hurd/b32.rs          |    34 +
     system/crypto/vendor/libc-0.2.192/src/unix/hurd/b64.rs          |    34 +
     system/crypto/vendor/libc-0.2.192/src/unix/hurd/mod.rs          |  4788 ++++++
     .../vendor/libc-0.2.192/src/unix/linux_like/android/b32/arm.rs  |   494 +
     .../vendor/libc-0.2.192/src/unix/linux_like/android/b32/mod.rs  |   222 +
     .../libc-0.2.192/src/unix/linux_like/android/b32/x86/mod.rs     |   565 +
     .../libc-0.2.192/src/unix/linux_like/android/b64/aarch64/mod.rs |   500 +
     .../vendor/libc-0.2.192/src/unix/linux_like/android/b64/mod.rs  |   224 +
     .../libc-0.2.192/src/unix/linux_like/android/b64/riscv64/mod.rs |   383 +
     .../libc-0.2.192/src/unix/linux_like/android/b64/x86_64/mod.rs  |   616 +
     .../vendor/libc-0.2.192/src/unix/linux_like/android/mod.rs      |  3994 +++++
     .../vendor/libc-0.2.192/src/unix/linux_like/emscripten/lfs64.rs |   214 +
     .../vendor/libc-0.2.192/src/unix/linux_like/emscripten/mod.rs   |  1581 ++
     .../crypto/vendor/libc-0.2.192/src/unix/linux_like/l4re/mod.rs  |   251 +
     .../libc-0.2.192/src/unix/linux_like/l4re/uclibc/aarch64/mod.rs |   398 +
     .../vendor/libc-0.2.192/src/unix/linux_like/l4re/uclibc/mod.rs  |   588 +
     .../libc-0.2.192/src/unix/linux_like/l4re/uclibc/x86_64/mod.rs  |   418 +
     .../libc-0.2.192/src/unix/linux_like/linux/arch/generic/mod.rs  |   183 +
     .../libc-0.2.192/src/unix/linux_like/linux/arch/mips/mod.rs     |   210 +
     .../vendor/libc-0.2.192/src/unix/linux_like/linux/arch/mod.rs   |    20 +
     .../libc-0.2.192/src/unix/linux_like/linux/arch/powerpc/mod.rs  |   156 +
     .../libc-0.2.192/src/unix/linux_like/linux/arch/sparc/mod.rs    |   147 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/arm/mod.rs   |   836 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/csky/mod.rs  |   677 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/m68k/mod.rs  |   818 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/mips/mod.rs  |   862 ++
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/mod.rs       |   417 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/powerpc.rs   |   821 +
     .../src/unix/linux_like/linux/gnu/b32/riscv32/mod.rs            |   740 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/sparc/mod.rs |   801 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b32/x86/mod.rs   |   961 ++
     .../src/unix/linux_like/linux/gnu/b64/aarch64/ilp32.rs          |    10 +
     .../src/unix/linux_like/linux/gnu/b64/aarch64/lp64.rs           |    13 +
     .../src/unix/linux_like/linux/gnu/b64/aarch64/mod.rs            |   883 ++
     .../src/unix/linux_like/linux/gnu/b64/loongarch64/mod.rs        |   791 +
     .../src/unix/linux_like/linux/gnu/b64/mips64/mod.rs             |   802 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b64/mod.rs       |   224 +
     .../src/unix/linux_like/linux/gnu/b64/powerpc64/mod.rs          |   919 ++
     .../src/unix/linux_like/linux/gnu/b64/riscv64/mod.rs            |   830 +
     .../libc-0.2.192/src/unix/linux_like/linux/gnu/b64/s390x.rs     |   855 ++
     .../src/unix/linux_like/linux/gnu/b64/sparc64/mod.rs            |   816 +
     .../src/unix/linux_like/linux/gnu/b64/x86_64/mod.rs             |   662 +
     .../src/unix/linux_like/linux/gnu/b64/x86_64/not_x32.rs         |   382 +
     .../src/unix/linux_like/linux/gnu/b64/x86_64/x32.rs             |   361 +
     .../vendor/libc-0.2.192/src/unix/linux_like/linux/gnu/mod.rs    |  1254 ++
     .../crypto/vendor/libc-0.2.192/src/unix/linux_like/linux/mod.rs |  3839 +++++
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b32/arm/mod.rs  |   830 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b32/hexagon.rs  |   726 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b32/mips/mod.rs |   874 ++
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b32/mod.rs      |    47 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b32/powerpc.rs  |   830 +
     .../src/unix/linux_like/linux/musl/b32/riscv32/mod.rs           |   643 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b32/x86/mod.rs  |   873 ++
     .../src/unix/linux_like/linux/musl/b64/aarch64/mod.rs           |   688 +
     .../src/unix/linux_like/linux/musl/b64/loongarch64/mod.rs       |   639 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b64/mips64.rs   |   677 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b64/mod.rs      |    88 +
     .../src/unix/linux_like/linux/musl/b64/powerpc64.rs             |   723 +
     .../src/unix/linux_like/linux/musl/b64/riscv64/mod.rs           |   635 +
     .../libc-0.2.192/src/unix/linux_like/linux/musl/b64/s390x.rs    |   730 +
     .../src/unix/linux_like/linux/musl/b64/wasm32/mod.rs            |   662 +
     .../src/unix/linux_like/linux/musl/b64/wasm32/wali.rs           |   441 +
     .../src/unix/linux_like/linux/musl/b64/x86_64/mod.rs            |   826 +
     .../vendor/libc-0.2.192/src/unix/linux_like/linux/musl/lfs64.rs |   242 +
     .../vendor/libc-0.2.192/src/unix/linux_like/linux/musl/mod.rs   |   856 ++
     .../libc-0.2.192/src/unix/linux_like/linux/uclibc/arm/mod.rs    |   913 ++
     .../src/unix/linux_like/linux/uclibc/mips/mips32/mod.rs         |   680 +
     .../src/unix/linux_like/linux/uclibc/mips/mips64/mod.rs         |   194 +
     .../libc-0.2.192/src/unix/linux_like/linux/uclibc/mips/mod.rs   |   306 +
     .../vendor/libc-0.2.192/src/unix/linux_like/linux/uclibc/mod.rs |   355 +
     .../libc-0.2.192/src/unix/linux_like/linux/uclibc/x86_64/mod.rs |   309 +
     .../libc-0.2.192/src/unix/linux_like/linux_l4re_shared.rs       |  1987 +++
     system/crypto/vendor/libc-0.2.192/src/unix/linux_like/mod.rs    |  2330 +++
     system/crypto/vendor/libc-0.2.192/src/unix/mod.rs               |  2578 ++++
     system/crypto/vendor/libc-0.2.192/src/unix/newlib/espidf/mod.rs |   135 +
     .../crypto/vendor/libc-0.2.192/src/unix/newlib/horizon/mod.rs   |   284 +
     system/crypto/vendor/libc-0.2.192/src/unix/newlib/mod.rs        |  1070 ++
     system/crypto/vendor/libc-0.2.192/src/unix/newlib/rtems/mod.rs  |   203 +
     system/crypto/vendor/libc-0.2.192/src/unix/newlib/vita/mod.rs   |   233 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/arch/aarch64.rs  |    44 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/arch/i686.rs     |    10 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/arch/mod.rs      |    13 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/arch/x86_64.rs   |   119 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/io_pkt/mod.rs    |   160 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/io_sock/mod.rs   |   126 +
     system/crypto/vendor/libc-0.2.192/src/unix/nto/mod.rs           |  3136 ++++
     system/crypto/vendor/libc-0.2.192/src/unix/nto/neutrino.rs      |  1419 ++
     system/crypto/vendor/libc-0.2.192/src/unix/nuttx/mod.rs         |   721 +
     system/crypto/vendor/libc-0.2.192/src/unix/redox/mod.rs         |  1829 +++
     system/crypto/vendor/libc-0.2.192/src/unix/solarish/compat.rs   |   222 +
     system/crypto/vendor/libc-0.2.192/src/unix/solarish/illumos.rs  |   316 +
     system/crypto/vendor/libc-0.2.192/src/unix/solarish/mod.rs      |  3092 ++++
     system/crypto/vendor/libc-0.2.192/src/unix/solarish/solaris.rs  |   211 +
     system/crypto/vendor/libc-0.2.192/src/unix/solarish/x86.rs      |    31 +
     system/crypto/vendor/libc-0.2.192/src/unix/solarish/x86_64.rs   |   154 +
     .../crypto/vendor/libc-0.2.192/src/unix/solarish/x86_common.rs  |    69 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/aarch64.rs        |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/arm.rs            |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/mod.rs            |  2494 +++
     system/crypto/vendor/libc-0.2.192/src/vxworks/powerpc.rs        |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/powerpc64.rs      |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/riscv32.rs        |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/riscv64.rs        |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/x86.rs            |     1 +
     system/crypto/vendor/libc-0.2.192/src/vxworks/x86_64.rs         |     1 +
     system/crypto/vendor/libc-0.2.192/src/wasi/mod.rs               |  1219 ++
     system/crypto/vendor/libc-0.2.192/src/wasi/p2.rs                |   184 +
     system/crypto/vendor/libc-0.2.192/src/windows/gnu/mod.rs        |    35 +
     system/crypto/vendor/libc-0.2.192/src/windows/mod.rs            |   645 +
     system/crypto/vendor/libc-0.2.192/src/windows/msvc/mod.rs       |    14 +
     system/crypto/vendor/libc-0.2.192/src/xous.rs                   |    20 +
     system/crypto/vendor/libc-0.2.192/tests/const_fn.rs             |     3 +
     system/crypto/vendor/once_cell-1.21.4/.cargo-checksum.json      |     1 +
     system/crypto/vendor/once_cell-1.21.4/.cargo_vcs_info.json      |     6 +
     system/crypto/vendor/once_cell-1.21.4/.github/workflows/ci.yaml |    28 +
     system/crypto/vendor/once_cell-1.21.4/CHANGELOG.md              |   263 +
     system/crypto/vendor/once_cell-1.21.4/Cargo.lock                |   179 +
     system/crypto/vendor/once_cell-1.21.4/Cargo.toml                |   119 +
     system/crypto/vendor/once_cell-1.21.4/Cargo.toml.orig           |    92 +
     system/crypto/vendor/once_cell-1.21.4/LICENSE-APACHE            |   201 +
     system/crypto/vendor/once_cell-1.21.4/LICENSE-MIT               |    23 +
     system/crypto/vendor/once_cell-1.21.4/README.md                 |    57 +
     system/crypto/vendor/once_cell-1.21.4/bors.toml                 |     2 +
     system/crypto/vendor/once_cell-1.21.4/examples/bench.rs         |    28 +
     system/crypto/vendor/once_cell-1.21.4/examples/bench_acquire.rs |    39 +
     system/crypto/vendor/once_cell-1.21.4/examples/lazy_static.rs   |    36 +
     .../once_cell-1.21.4/examples/reentrant_init_deadlocks.rs       |    14 +
     system/crypto/vendor/once_cell-1.21.4/examples/regex.rs         |    49 +
     .../vendor/once_cell-1.21.4/examples/test_synchronization.rs    |    38 +
     system/crypto/vendor/once_cell-1.21.4/src/imp_cs.rs             |    78 +
     system/crypto/vendor/once_cell-1.21.4/src/imp_pl.rs             |   176 +
     system/crypto/vendor/once_cell-1.21.4/src/imp_std.rs            |   415 +
     system/crypto/vendor/once_cell-1.21.4/src/lib.rs                |  1422 ++
     system/crypto/vendor/once_cell-1.21.4/src/race.rs               |   498 +
     system/crypto/vendor/once_cell-1.21.4/tests/it/main.rs          |    12 +
     system/crypto/vendor/once_cell-1.21.4/tests/it/race.rs          |   191 +
     system/crypto/vendor/once_cell-1.21.4/tests/it/race_once_box.rs |   162 +
     system/crypto/vendor/once_cell-1.21.4/tests/it/sync_lazy.rs     |   176 +
     .../crypto/vendor/once_cell-1.21.4/tests/it/sync_once_cell.rs   |   328 +
     system/crypto/vendor/once_cell-1.21.4/tests/it/unsync_lazy.rs   |   134 +
     .../crypto/vendor/once_cell-1.21.4/tests/it/unsync_once_cell.rs |   154 +
     system/crypto/vendor/password-hash-0.6.1/.cargo-checksum.json   |     1 +
     system/crypto/vendor/password-hash-0.6.1/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/password-hash-0.6.1/CHANGELOG.md           |   216 +
     system/crypto/vendor/password-hash-0.6.1/Cargo.lock             |   414 +
     system/crypto/vendor/password-hash-0.6.1/Cargo.toml             |   120 +
     system/crypto/vendor/password-hash-0.6.1/Cargo.toml.orig        |    33 +
     system/crypto/vendor/password-hash-0.6.1/LICENSE-APACHE         |   201 +
     system/crypto/vendor/password-hash-0.6.1/LICENSE-MIT            |    25 +
     system/crypto/vendor/password-hash-0.6.1/README.md              |    77 +
     system/crypto/vendor/password-hash-0.6.1/src/error.rs           |    97 +
     system/crypto/vendor/password-hash-0.6.1/src/lib.rs             |   247 +
     system/crypto/vendor/password-hash-0.6.1/tests/traits.rs        |    97 +
     system/crypto/vendor/phc-0.6.1/.cargo-checksum.json             |     1 +
     system/crypto/vendor/phc-0.6.1/.cargo_vcs_info.json             |     6 +
     system/crypto/vendor/phc-0.6.1/CHANGELOG.md                     |    17 +
     system/crypto/vendor/phc-0.6.1/Cargo.lock                       |   403 +
     system/crypto/vendor/phc-0.6.1/Cargo.toml                       |    85 +
     system/crypto/vendor/phc-0.6.1/Cargo.toml.orig                  |    32 +
     system/crypto/vendor/phc-0.6.1/LICENSE-APACHE                   |   201 +
     system/crypto/vendor/phc-0.6.1/LICENSE-MIT                      |    25 +
     system/crypto/vendor/phc-0.6.1/README.md                        |    57 +
     system/crypto/vendor/phc-0.6.1/src/error.rs                     |   112 +
     system/crypto/vendor/phc-0.6.1/src/ident.rs                     |   185 +
     system/crypto/vendor/phc-0.6.1/src/lib.rs                       |   338 +
     system/crypto/vendor/phc-0.6.1/src/output.rs                    |   326 +
     system/crypto/vendor/phc-0.6.1/src/params.rs                    |   399 +
     system/crypto/vendor/phc-0.6.1/src/salt.rs                      |   403 +
     system/crypto/vendor/phc-0.6.1/src/string_buf.rs                |   108 +
     system/crypto/vendor/phc-0.6.1/src/value.rs                     |   288 +
     system/crypto/vendor/phc-0.6.1/tests/encoding.rs                |    34 +
     system/crypto/vendor/phc-0.6.1/tests/password_hash.rs           |   146 +
     system/crypto/vendor/phc-0.6.1/tests/test_vectors.rs            |    42 +
     system/crypto/vendor/poly1305-0.9.1/.cargo-checksum.json        |     1 +
     system/crypto/vendor/poly1305-0.9.1/.cargo_vcs_info.json        |     6 +
     system/crypto/vendor/poly1305-0.9.1/CHANGELOG.md                |   147 +
     system/crypto/vendor/poly1305-0.9.1/Cargo.lock                  |    89 +
     system/crypto/vendor/poly1305-0.9.1/Cargo.toml                  |   112 +
     system/crypto/vendor/poly1305-0.9.1/Cargo.toml.orig             |    69 +
     system/crypto/vendor/poly1305-0.9.1/LICENSE-APACHE              |   201 +
     system/crypto/vendor/poly1305-0.9.1/LICENSE-MIT                 |    25 +
     system/crypto/vendor/poly1305-0.9.1/README.md                   |    85 +
     system/crypto/vendor/poly1305-0.9.1/benches/poly1305.rs         |    34 +
     system/crypto/vendor/poly1305-0.9.1/fuzz/main.rs                |    11 +
     system/crypto/vendor/poly1305-0.9.1/src/backend.rs              |    15 +
     system/crypto/vendor/poly1305-0.9.1/src/backend/autodetect.rs   |    84 +
     system/crypto/vendor/poly1305-0.9.1/src/backend/avx2.rs         |   210 +
     system/crypto/vendor/poly1305-0.9.1/src/backend/avx2/helpers.rs |  1992 +++
     system/crypto/vendor/poly1305-0.9.1/src/backend/soft.rs         |   252 +
     system/crypto/vendor/poly1305-0.9.1/src/fuzz.rs                 |   189 +
     .../src/fuzz/id=000000,sig=06,src=000014,op=flip4,pos=11        |   Bin 0 -> 452 bytes
     .../fuzz/id=000001,sig=06,src=000006+000014,op=splice,rep=64    |   Bin 0 -> 434 bytes
     .../fuzz/id=000002,sig=06,src=000008+000014,op=splice,rep=32    |   Bin 0 -> 432 bytes
     .../src/fuzz/id=000003,sig=06,src=000003,op=havoc,rep=64        |   Bin 0 -> 192 bytes
     .../fuzz/id=000004,sig=06,src=000022+000005,op=splice,rep=32    |     1 +
     .../fuzz/id=000005,sig=06,src=000008+000007,op=splice,rep=128   |   Bin 0 -> 24594 bytes
     .../src/fuzz/id=000006,sig=06,src=000005,op=havoc,rep=8         |     1 +
     .../fuzz/id=000007,sig=06,src=000024+000000,op=splice,rep=64    |   Bin 0 -> 3276 bytes
     ...00008,sig=06,src=000019,time=165655+000011,op=splice,rep=128 |   Bin 0 -> 48 bytes
     system/crypto/vendor/poly1305-0.9.1/src/lib.rs                  |   138 +
     system/crypto/vendor/poly1305-0.9.1/tests/lib.rs                |   107 +
     system/crypto/vendor/proc-macro2-1.0.113/.cargo-checksum.json   |     1 +
     system/crypto/vendor/proc-macro2-1.0.113/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/proc-macro2-1.0.113/.github/FUNDING.yml    |     1 +
     .../crypto/vendor/proc-macro2-1.0.113/.github/workflows/ci.yml  |   230 +
     system/crypto/vendor/proc-macro2-1.0.113/Cargo.lock             |   252 +
     system/crypto/vendor/proc-macro2-1.0.113/Cargo.toml             |   105 +
     system/crypto/vendor/proc-macro2-1.0.113/Cargo.toml.orig        |    67 +
     system/crypto/vendor/proc-macro2-1.0.113/LICENSE-APACHE         |   176 +
     system/crypto/vendor/proc-macro2-1.0.113/LICENSE-MIT            |    23 +
     system/crypto/vendor/proc-macro2-1.0.113/README.md              |    94 +
     system/crypto/vendor/proc-macro2-1.0.113/build.rs               |   267 +
     system/crypto/vendor/proc-macro2-1.0.113/rust-toolchain.toml    |     2 +
     system/crypto/vendor/proc-macro2-1.0.113/src/detection.rs       |    75 +
     system/crypto/vendor/proc-macro2-1.0.113/src/extra.rs           |   151 +
     system/crypto/vendor/proc-macro2-1.0.113/src/fallback.rs        |  1307 ++
     system/crypto/vendor/proc-macro2-1.0.113/src/lib.rs             |  1528 ++
     system/crypto/vendor/proc-macro2-1.0.113/src/location.rs        |    29 +
     system/crypto/vendor/proc-macro2-1.0.113/src/marker.rs          |    17 +
     system/crypto/vendor/proc-macro2-1.0.113/src/num.rs             |    17 +
     system/crypto/vendor/proc-macro2-1.0.113/src/parse.rs           |  1024 ++
     system/crypto/vendor/proc-macro2-1.0.113/src/probe.rs           |    10 +
     .../vendor/proc-macro2-1.0.113/src/probe/proc_macro_span.rs     |    55 +
     .../proc-macro2-1.0.113/src/probe/proc_macro_span_file.rs       |    19 +
     .../proc-macro2-1.0.113/src/probe/proc_macro_span_location.rs   |    25 +
     system/crypto/vendor/proc-macro2-1.0.113/src/rcvec.rs           |   146 +
     .../vendor/proc-macro2-1.0.113/src/rustc_literal_escaper.rs     |   701 +
     system/crypto/vendor/proc-macro2-1.0.113/src/wrapper.rs         |   987 ++
     system/crypto/vendor/proc-macro2-1.0.113/tests/comments.rs      |   105 +
     system/crypto/vendor/proc-macro2-1.0.113/tests/features.rs      |    10 +
     system/crypto/vendor/proc-macro2-1.0.113/tests/marker.rs        |    97 +
     system/crypto/vendor/proc-macro2-1.0.113/tests/test.rs          |  1190 ++
     system/crypto/vendor/proc-macro2-1.0.113/tests/test_fmt.rs      |    26 +
     system/crypto/vendor/proc-macro2-1.0.113/tests/test_size.rs     |    79 +
     system/crypto/vendor/quote-1.0.47/.cargo-checksum.json          |     1 +
     system/crypto/vendor/quote-1.0.47/.cargo_vcs_info.json          |     6 +
     system/crypto/vendor/quote-1.0.47/.github/FUNDING.yml           |     1 +
     system/crypto/vendor/quote-1.0.47/.github/workflows/ci.yml      |   112 +
     system/crypto/vendor/quote-1.0.47/Cargo.lock                    |   256 +
     system/crypto/vendor/quote-1.0.47/Cargo.toml                    |    70 +
     system/crypto/vendor/quote-1.0.47/Cargo.toml.orig               |    39 +
     system/crypto/vendor/quote-1.0.47/LICENSE-APACHE                |   176 +
     system/crypto/vendor/quote-1.0.47/LICENSE-MIT                   |    23 +
     system/crypto/vendor/quote-1.0.47/README.md                     |   270 +
     system/crypto/vendor/quote-1.0.47/build.rs                      |    32 +
     system/crypto/vendor/quote-1.0.47/rust-toolchain.toml           |     2 +
     system/crypto/vendor/quote-1.0.47/src/ext.rs                    |   138 +
     system/crypto/vendor/quote-1.0.47/src/format.rs                 |   168 +
     system/crypto/vendor/quote-1.0.47/src/ident_fragment.rs         |    89 +
     system/crypto/vendor/quote-1.0.47/src/lib.rs                    |  1471 ++
     system/crypto/vendor/quote-1.0.47/src/runtime.rs                |   506 +
     system/crypto/vendor/quote-1.0.47/src/spanned.rs                |    49 +
     system/crypto/vendor/quote-1.0.47/src/to_tokens.rs              |   281 +
     system/crypto/vendor/quote-1.0.47/tests/compiletest.rs          |     7 +
     system/crypto/vendor/quote-1.0.47/tests/test.rs                 |   575 +
     .../tests/ui/does-not-have-iter-interpolated-dup.rs             |     9 +
     .../tests/ui/does-not-have-iter-interpolated-dup.stderr         |    13 +
     .../quote-1.0.47/tests/ui/does-not-have-iter-interpolated.rs    |     9 +
     .../tests/ui/does-not-have-iter-interpolated.stderr             |    13 +
     .../quote-1.0.47/tests/ui/does-not-have-iter-separated.rs       |     5 +
     .../quote-1.0.47/tests/ui/does-not-have-iter-separated.stderr   |    13 +
     .../crypto/vendor/quote-1.0.47/tests/ui/does-not-have-iter.rs   |     5 +
     .../vendor/quote-1.0.47/tests/ui/does-not-have-iter.stderr      |    13 +
     system/crypto/vendor/quote-1.0.47/tests/ui/not-quotable.rs      |     7 +
     system/crypto/vendor/quote-1.0.47/tests/ui/not-quotable.stderr  |    20 +
     system/crypto/vendor/quote-1.0.47/tests/ui/not-repeatable.rs    |     8 +
     .../crypto/vendor/quote-1.0.47/tests/ui/not-repeatable.stderr   |    34 +
     system/crypto/vendor/quote-1.0.47/tests/ui/wrong-type-span.rs   |     7 +
     .../crypto/vendor/quote-1.0.47/tests/ui/wrong-type-span.stderr  |    10 +
     system/crypto/vendor/ring-0.17.14/.cargo-checksum.json          |     1 +
     system/crypto/vendor/ring-0.17.14/.cargo_vcs_info.json          |     7 +
     system/crypto/vendor/ring-0.17.14/Cargo.lock                    |   361 +
     system/crypto/vendor/ring-0.17.14/Cargo.toml                    |   294 +
     system/crypto/vendor/ring-0.17.14/Cargo.toml.orig               |   226 +
     system/crypto/vendor/ring-0.17.14/LICENSE                       |     9 +
     system/crypto/vendor/ring-0.17.14/LICENSE-BoringSSL             |   272 +
     system/crypto/vendor/ring-0.17.14/LICENSE-other-bits            |    13 +
     system/crypto/vendor/ring-0.17.14/README.md                     |    54 +
     system/crypto/vendor/ring-0.17.14/build.rs                      |  1044 ++
     .../vendor/ring-0.17.14/crypto/chacha/asm/chacha-armv4.pl       |  1137 ++
     .../vendor/ring-0.17.14/crypto/chacha/asm/chacha-armv8.pl       |  1130 ++
     .../crypto/vendor/ring-0.17.14/crypto/chacha/asm/chacha-x86.pl  |   480 +
     .../vendor/ring-0.17.14/crypto/chacha/asm/chacha-x86_64.pl      |  1854 +++
     .../ring-0.17.14/crypto/cipher/asm/chacha20_poly1305_armv8.pl   |  1643 ++
     .../ring-0.17.14/crypto/cipher/asm/chacha20_poly1305_x86_64.pl  |  2609 ++++
     system/crypto/vendor/ring-0.17.14/crypto/constant_time_test.c   |   110 +
     system/crypto/vendor/ring-0.17.14/crypto/cpu_intel.c            |   198 +
     system/crypto/vendor/ring-0.17.14/crypto/crypto.c               |    34 +
     .../vendor/ring-0.17.14/crypto/curve25519/asm/x25519-asm-arm.S  |  2124 +++
     .../crypto/vendor/ring-0.17.14/crypto/curve25519/curve25519.c   |  1924 +++
     .../vendor/ring-0.17.14/crypto/curve25519/curve25519_64_adx.c   |    23 +
     .../vendor/ring-0.17.14/crypto/curve25519/curve25519_tables.h   |  3264 ++++
     system/crypto/vendor/ring-0.17.14/crypto/curve25519/internal.h  |   135 +
     .../crypto/vendor/ring-0.17.14/crypto/fipsmodule/aes/aes_nohw.c |   881 ++
     .../crypto/fipsmodule/aes/asm/aes-gcm-avx2-x86_64.pl            |  1038 ++
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/aesni-gcm-x86_64.pl  |  1120 ++
     .../vendor/ring-0.17.14/crypto/fipsmodule/aes/asm/aesni-x86.pl  |   973 ++
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/aesni-x86_64.pl      |  1600 ++
     .../vendor/ring-0.17.14/crypto/fipsmodule/aes/asm/aesv8-armx.pl |   587 +
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/aesv8-gcm-armv8.pl   |  1541 ++
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/bsaes-armv7.pl       |  1144 ++
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/ghash-armv4.pl       |   303 +
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/ghash-neon-armv8.pl  |   297 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/aes/asm/ghash-x86.pl  |   460 +
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/ghash-x86_64.pl      |  1266 ++
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/ghashv8-armx.pl      |   334 +
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/vpaes-armv7.pl       |   884 ++
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/vpaes-armv8.pl       |   824 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/aes/asm/vpaes-x86.pl  |   617 +
     .../ring-0.17.14/crypto/fipsmodule/aes/asm/vpaes-x86_64.pl      |  1023 ++
     .../vendor/ring-0.17.14/crypto/fipsmodule/bn/asm/armv4-mont.pl  |   739 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/bn/asm/armv8-mont.pl  |  1517 ++
     .../vendor/ring-0.17.14/crypto/fipsmodule/bn/asm/x86-mont.pl    |   334 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/bn/asm/x86_64-mont.pl |  1561 ++
     .../ring-0.17.14/crypto/fipsmodule/bn/asm/x86_64-mont5.pl       |  3352 ++++
     .../crypto/vendor/ring-0.17.14/crypto/fipsmodule/bn/internal.h  |   154 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/bn/montgomery.c       |    64 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/bn/montgomery_inv.c   |   105 +
     .../ring-0.17.14/crypto/fipsmodule/ec/asm/p256-armv8-asm.pl     |  1567 ++
     .../ring-0.17.14/crypto/fipsmodule/ec/asm/p256-x86_64-asm.pl    |  4144 +++++
     .../crypto/vendor/ring-0.17.14/crypto/fipsmodule/ec/ecp_nistz.c |    52 +
     .../crypto/vendor/ring-0.17.14/crypto/fipsmodule/ec/ecp_nistz.h |   274 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/ecp_nistz384.h     |    34 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/ecp_nistz384.inl   |   300 +
     .../crypto/vendor/ring-0.17.14/crypto/fipsmodule/ec/gfp_p256.c  |    54 +
     .../crypto/vendor/ring-0.17.14/crypto/fipsmodule/ec/gfp_p384.c  |   246 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/p256-nistz-table.h |  9502 ++++++++++++
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/p256-nistz.c       |   437 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/p256-nistz.h       |   171 +
     system/crypto/vendor/ring-0.17.14/crypto/fipsmodule/ec/p256.c   |   539 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/p256_shared.h      |    62 +
     .../vendor/ring-0.17.14/crypto/fipsmodule/ec/p256_table.h       |   297 +
     system/crypto/vendor/ring-0.17.14/crypto/fipsmodule/ec/util.h   |   258 +
     .../ring-0.17.14/crypto/fipsmodule/ecdsa/ecdsa_verify_tests.txt |  1362 ++
     .../ring-0.17.14/crypto/fipsmodule/sha/asm/sha256-armv4.pl      |   625 +
     .../ring-0.17.14/crypto/fipsmodule/sha/asm/sha512-armv4.pl      |   649 +
     .../ring-0.17.14/crypto/fipsmodule/sha/asm/sha512-armv8.pl      |   575 +
     .../ring-0.17.14/crypto/fipsmodule/sha/asm/sha512-x86_64.pl     |  1655 ++
     system/crypto/vendor/ring-0.17.14/crypto/internal.h             |   474 +
     system/crypto/vendor/ring-0.17.14/crypto/limbs/limbs.c          |   170 +
     system/crypto/vendor/ring-0.17.14/crypto/limbs/limbs.h          |    38 +
     system/crypto/vendor/ring-0.17.14/crypto/limbs/limbs.inl        |   162 +
     system/crypto/vendor/ring-0.17.14/crypto/mem.c                  |    28 +
     system/crypto/vendor/ring-0.17.14/crypto/perlasm/arm-xlate.pl   |   263 +
     .../crypto/vendor/ring-0.17.14/crypto/perlasm/x86_64-xlate.pl   |  1894 +++
     system/crypto/vendor/ring-0.17.14/crypto/perlasm/x86asm.pl      |   368 +
     system/crypto/vendor/ring-0.17.14/crypto/perlasm/x86gas.pl      |   285 +
     system/crypto/vendor/ring-0.17.14/crypto/perlasm/x86nasm.pl     |   201 +
     system/crypto/vendor/ring-0.17.14/crypto/poly1305/poly1305.c    |   246 +
     .../crypto/vendor/ring-0.17.14/crypto/poly1305/poly1305_arm.c   |   302 +
     .../vendor/ring-0.17.14/crypto/poly1305/poly1305_arm_asm.S      |  2019 +++
     system/crypto/vendor/ring-0.17.14/include/ring-core/aes.h       |    34 +
     system/crypto/vendor/ring-0.17.14/include/ring-core/asm_base.h  |   204 +
     system/crypto/vendor/ring-0.17.14/include/ring-core/base.h      |    66 +
     system/crypto/vendor/ring-0.17.14/include/ring-core/check.h     |    52 +
     system/crypto/vendor/ring-0.17.14/include/ring-core/mem.h       |    27 +
     system/crypto/vendor/ring-0.17.14/include/ring-core/target.h    |    97 +
     .../crypto/vendor/ring-0.17.14/include/ring-core/type_check.h   |    32 +
     .../vendor/ring-0.17.14/pregenerated/aes-gcm-avx2-x86_64-elf.S  |  1172 ++
     .../ring-0.17.14/pregenerated/aes-gcm-avx2-x86_64-macosx.S      |  1167 ++
     .../ring-0.17.14/pregenerated/aes-gcm-avx2-x86_64-nasm.asm      |  1423 ++
     .../vendor/ring-0.17.14/pregenerated/aes-gcm-avx2-x86_64-nasm.o |   Bin 0 -> 23969 bytes
     .../vendor/ring-0.17.14/pregenerated/aesni-gcm-x86_64-elf.S     |   883 ++
     .../vendor/ring-0.17.14/pregenerated/aesni-gcm-x86_64-macosx.S  |   868 ++
     .../vendor/ring-0.17.14/pregenerated/aesni-gcm-x86_64-nasm.asm  |  1104 ++
     .../vendor/ring-0.17.14/pregenerated/aesni-gcm-x86_64-nasm.o    |   Bin 0 -> 17871 bytes
     system/crypto/vendor/ring-0.17.14/pregenerated/aesni-x86-elf.S  |   720 +
     .../vendor/ring-0.17.14/pregenerated/aesni-x86-win32n.asm       |   709 +
     .../crypto/vendor/ring-0.17.14/pregenerated/aesni-x86-win32n.o  |   Bin 0 -> 12061 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/aesni-x86_64-elf.S  |  1072 ++
     .../vendor/ring-0.17.14/pregenerated/aesni-x86_64-macosx.S      |  1072 ++
     .../vendor/ring-0.17.14/pregenerated/aesni-x86_64-nasm.asm      |  1242 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/aesni-x86_64-nasm.o |   Bin 0 -> 19117 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/aesv8-armx-ios64.S  |   353 +
     .../vendor/ring-0.17.14/pregenerated/aesv8-armx-linux64.S       |   353 +
     .../crypto/vendor/ring-0.17.14/pregenerated/aesv8-armx-win64.S  |   357 +
     .../vendor/ring-0.17.14/pregenerated/aesv8-gcm-armv8-ios64.S    |  1554 ++
     .../vendor/ring-0.17.14/pregenerated/aesv8-gcm-armv8-linux64.S  |  1554 ++
     .../vendor/ring-0.17.14/pregenerated/aesv8-gcm-armv8-win64.S    |  1558 ++
     .../vendor/ring-0.17.14/pregenerated/armv4-mont-linux32.S       |   937 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/armv8-mont-ios64.S  |  1416 ++
     .../vendor/ring-0.17.14/pregenerated/armv8-mont-linux64.S       |  1416 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/armv8-mont-win64.S  |  1422 ++
     .../vendor/ring-0.17.14/pregenerated/bsaes-armv7-linux32.S      |   796 +
     .../vendor/ring-0.17.14/pregenerated/chacha-armv4-linux32.S     |  1449 ++
     .../vendor/ring-0.17.14/pregenerated/chacha-armv8-ios64.S       |  1966 +++
     .../vendor/ring-0.17.14/pregenerated/chacha-armv8-linux64.S     |  1966 +++
     .../vendor/ring-0.17.14/pregenerated/chacha-armv8-win64.S       |  1972 +++
     system/crypto/vendor/ring-0.17.14/pregenerated/chacha-x86-elf.S |   601 +
     .../vendor/ring-0.17.14/pregenerated/chacha-x86-win32n.asm      |   607 +
     .../crypto/vendor/ring-0.17.14/pregenerated/chacha-x86-win32n.o |   Bin 0 -> 8912 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/chacha-x86_64-elf.S |  1474 ++
     .../vendor/ring-0.17.14/pregenerated/chacha-x86_64-macosx.S     |  1468 ++
     .../vendor/ring-0.17.14/pregenerated/chacha-x86_64-nasm.asm     |  1752 +++
     .../vendor/ring-0.17.14/pregenerated/chacha-x86_64-nasm.o       |   Bin 0 -> 25548 bytes
     .../ring-0.17.14/pregenerated/chacha20_poly1305_armv8-ios64.S   |  3008 ++++
     .../ring-0.17.14/pregenerated/chacha20_poly1305_armv8-linux64.S |  3008 ++++
     .../ring-0.17.14/pregenerated/chacha20_poly1305_armv8-win64.S   |  3014 ++++
     .../ring-0.17.14/pregenerated/chacha20_poly1305_x86_64-elf.S    |  8940 +++++++++++
     .../ring-0.17.14/pregenerated/chacha20_poly1305_x86_64-macosx.S |  8898 +++++++++++
     .../ring-0.17.14/pregenerated/chacha20_poly1305_x86_64-nasm.asm |  9021 +++++++++++
     .../ring-0.17.14/pregenerated/chacha20_poly1305_x86_64-nasm.o   |   Bin 0 -> 128725 bytes
     .../vendor/ring-0.17.14/pregenerated/ghash-armv4-linux32.S      |   242 +
     .../vendor/ring-0.17.14/pregenerated/ghash-neon-armv8-ios64.S   |   333 +
     .../vendor/ring-0.17.14/pregenerated/ghash-neon-armv8-linux64.S |   333 +
     .../vendor/ring-0.17.14/pregenerated/ghash-neon-armv8-win64.S   |   339 +
     system/crypto/vendor/ring-0.17.14/pregenerated/ghash-x86-elf.S  |   274 +
     .../vendor/ring-0.17.14/pregenerated/ghash-x86-win32n.asm       |   277 +
     .../crypto/vendor/ring-0.17.14/pregenerated/ghash-x86-win32n.o  |   Bin 0 -> 4700 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/ghash-x86_64-elf.S  |  1062 ++
     .../vendor/ring-0.17.14/pregenerated/ghash-x86_64-macosx.S      |  1062 ++
     .../vendor/ring-0.17.14/pregenerated/ghash-x86_64-nasm.asm      |  1277 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/ghash-x86_64-nasm.o |   Bin 0 -> 19931 bytes
     .../vendor/ring-0.17.14/pregenerated/ghashv8-armx-ios64.S       |   149 +
     .../vendor/ring-0.17.14/pregenerated/ghashv8-armx-linux64.S     |   149 +
     .../vendor/ring-0.17.14/pregenerated/ghashv8-armx-win64.S       |   153 +
     .../vendor/ring-0.17.14/pregenerated/p256-armv8-asm-ios64.S     |  1608 ++
     .../vendor/ring-0.17.14/pregenerated/p256-armv8-asm-linux64.S   |  1608 ++
     .../vendor/ring-0.17.14/pregenerated/p256-armv8-asm-win64.S     |  1640 ++
     .../vendor/ring-0.17.14/pregenerated/p256-x86_64-asm-elf.S      |  4599 ++++++
     .../vendor/ring-0.17.14/pregenerated/p256-x86_64-asm-macosx.S   |  4513 ++++++
     .../vendor/ring-0.17.14/pregenerated/p256-x86_64-asm-nasm.asm   |  5071 ++++++
     .../vendor/ring-0.17.14/pregenerated/p256-x86_64-asm-nasm.o     |   Bin 0 -> 65253 bytes
     .../pregenerated/ring_core_generated/prefix_symbols.h           |   168 +
     .../pregenerated/ring_core_generated/prefix_symbols_asm.h       |   334 +
     .../pregenerated/ring_core_generated/prefix_symbols_nasm.inc    |   334 +
     .../vendor/ring-0.17.14/pregenerated/sha256-armv4-linux32.S     |  2678 ++++
     .../vendor/ring-0.17.14/pregenerated/sha256-armv8-ios64.S       |  1195 ++
     .../vendor/ring-0.17.14/pregenerated/sha256-armv8-linux64.S     |  1195 ++
     .../vendor/ring-0.17.14/pregenerated/sha256-armv8-win64.S       |  1199 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/sha256-x86_64-elf.S |  4170 +++++
     .../vendor/ring-0.17.14/pregenerated/sha256-x86_64-macosx.S     |  4170 +++++
     .../vendor/ring-0.17.14/pregenerated/sha256-x86_64-nasm.asm     |  4413 ++++++
     .../vendor/ring-0.17.14/pregenerated/sha256-x86_64-nasm.o       |   Bin 0 -> 49725 bytes
     .../vendor/ring-0.17.14/pregenerated/sha512-armv4-linux32.S     |  1857 +++
     .../vendor/ring-0.17.14/pregenerated/sha512-armv8-ios64.S       |  1598 ++
     .../vendor/ring-0.17.14/pregenerated/sha512-armv8-linux64.S     |  1598 ++
     .../vendor/ring-0.17.14/pregenerated/sha512-armv8-win64.S       |  1602 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/sha512-x86_64-elf.S |  2978 ++++
     .../vendor/ring-0.17.14/pregenerated/sha512-x86_64-macosx.S     |  2978 ++++
     .../vendor/ring-0.17.14/pregenerated/sha512-x86_64-nasm.asm     |  3138 ++++
     .../vendor/ring-0.17.14/pregenerated/sha512-x86_64-nasm.o       |   Bin 0 -> 34495 bytes
     .../vendor/ring-0.17.14/pregenerated/vpaes-armv7-linux32.S      |   722 +
     .../crypto/vendor/ring-0.17.14/pregenerated/vpaes-armv8-ios64.S |   744 +
     .../vendor/ring-0.17.14/pregenerated/vpaes-armv8-linux64.S      |   744 +
     .../crypto/vendor/ring-0.17.14/pregenerated/vpaes-armv8-win64.S |   766 +
     system/crypto/vendor/ring-0.17.14/pregenerated/vpaes-x86-elf.S  |   422 +
     .../vendor/ring-0.17.14/pregenerated/vpaes-x86-win32n.asm       |   408 +
     .../crypto/vendor/ring-0.17.14/pregenerated/vpaes-x86-win32n.o  |   Bin 0 -> 7654 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/vpaes-x86_64-elf.S  |   758 +
     .../vendor/ring-0.17.14/pregenerated/vpaes-x86_64-macosx.S      |   757 +
     .../vendor/ring-0.17.14/pregenerated/vpaes-x86_64-nasm.asm      |   940 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/vpaes-x86_64-nasm.o |   Bin 0 -> 13237 bytes
     system/crypto/vendor/ring-0.17.14/pregenerated/x86-mont-elf.S   |   220 +
     .../crypto/vendor/ring-0.17.14/pregenerated/x86-mont-win32n.asm |   226 +
     .../crypto/vendor/ring-0.17.14/pregenerated/x86-mont-win32n.o   |   Bin 0 -> 3713 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/x86_64-mont-elf.S   |  1237 ++
     .../vendor/ring-0.17.14/pregenerated/x86_64-mont-macosx.S       |  1235 ++
     .../vendor/ring-0.17.14/pregenerated/x86_64-mont-nasm.asm       |  1468 ++
     .../crypto/vendor/ring-0.17.14/pregenerated/x86_64-mont-nasm.o  |   Bin 0 -> 19807 bytes
     .../crypto/vendor/ring-0.17.14/pregenerated/x86_64-mont5-elf.S  |  3188 ++++
     .../vendor/ring-0.17.14/pregenerated/x86_64-mont5-macosx.S      |  3188 ++++
     .../vendor/ring-0.17.14/pregenerated/x86_64-mont5-nasm.asm      |  3401 +++++
     .../crypto/vendor/ring-0.17.14/pregenerated/x86_64-mont5-nasm.o |   Bin 0 -> 42317 bytes
     system/crypto/vendor/ring-0.17.14/src/aead.rs                   |   186 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes.rs               |   284 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes/bs.rs            |    60 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes/fallback.rs      |    44 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes/ffi.rs           |   206 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes/hw.rs            |    95 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes/vp.rs            |   139 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes_gcm.rs           |   505 +
     system/crypto/vendor/ring-0.17.14/src/aead/aes_gcm/aarch64.rs   |    95 +
     .../vendor/ring-0.17.14/src/aead/aes_gcm/aeshwclmulmovbe.rs     |   154 +
     .../vendor/ring-0.17.14/src/aead/aes_gcm/vaesclmulavx2.rs       |    86 +
     system/crypto/vendor/ring-0.17.14/src/aead/algorithm.rs         |   269 +
     system/crypto/vendor/ring-0.17.14/src/aead/chacha.rs            |   327 +
     system/crypto/vendor/ring-0.17.14/src/aead/chacha/fallback.rs   |   108 +
     system/crypto/vendor/ring-0.17.14/src/aead/chacha/ffi.rs        |    66 +
     .../ring-0.17.14/src/aead/chacha20_poly1305/integrated.rs       |   230 +
     .../vendor/ring-0.17.14/src/aead/chacha20_poly1305/mod.rs       |   167 +
     .../vendor/ring-0.17.14/src/aead/chacha20_poly1305_openssh.rs   |   212 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm.rs               |   163 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm/clmul.rs         |    73 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm/clmulavxmovbe.rs |    51 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm/fallback.rs      |   271 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm/ffi.rs           |   165 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm/neon.rs          |    52 +
     system/crypto/vendor/ring-0.17.14/src/aead/gcm/vclmulavx2.rs    |    46 +
     system/crypto/vendor/ring-0.17.14/src/aead/less_safe_key.rs     |   181 +
     system/crypto/vendor/ring-0.17.14/src/aead/nonce.rs             |    51 +
     system/crypto/vendor/ring-0.17.14/src/aead/opening_key.rs       |   143 +
     system/crypto/vendor/ring-0.17.14/src/aead/overlapping/array.rs |    60 +
     system/crypto/vendor/ring-0.17.14/src/aead/overlapping/base.rs  |   152 +
     system/crypto/vendor/ring-0.17.14/src/aead/overlapping/mod.rs   |    23 +
     .../vendor/ring-0.17.14/src/aead/overlapping/partial_block.rs   |    59 +
     system/crypto/vendor/ring-0.17.14/src/aead/poly1305.rs          |   117 +
     .../vendor/ring-0.17.14/src/aead/poly1305/ffi_arm_neon.rs       |    98 +
     .../vendor/ring-0.17.14/src/aead/poly1305/ffi_fallback.rs       |    96 +
     system/crypto/vendor/ring-0.17.14/src/aead/poly1305_test.txt    |   170 +
     system/crypto/vendor/ring-0.17.14/src/aead/quic.rs              |   187 +
     system/crypto/vendor/ring-0.17.14/src/aead/sealing_key.rs       |   104 +
     system/crypto/vendor/ring-0.17.14/src/aead/shift.rs             |    32 +
     system/crypto/vendor/ring-0.17.14/src/aead/unbound_key.rs       |    74 +
     system/crypto/vendor/ring-0.17.14/src/agreement.rs              |   311 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic.rs             |    47 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/bigint.rs      |  1068 ++
     .../vendor/ring-0.17.14/src/arithmetic/bigint/boxed_limbs.rs    |    81 +
     .../crypto/vendor/ring-0.17.14/src/arithmetic/bigint/modulus.rs |   202 +
     .../vendor/ring-0.17.14/src/arithmetic/bigint/modulusvalue.rs   |    88 +
     .../ring-0.17.14/src/arithmetic/bigint/private_exponent.rs      |    77 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/constant.rs    |    27 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/ffi.rs         |    97 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/inout.rs       |   177 +
     .../vendor/ring-0.17.14/src/arithmetic/limbs/aarch64/mod.rs     |    17 +
     .../vendor/ring-0.17.14/src/arithmetic/limbs/aarch64/mont.rs    |    59 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/limbs/mod.rs   |    16 +
     .../vendor/ring-0.17.14/src/arithmetic/limbs/x86_64/mod.rs      |    17 +
     .../vendor/ring-0.17.14/src/arithmetic/limbs/x86_64/mont.rs     |   312 +
     .../crypto/vendor/ring-0.17.14/src/arithmetic/limbs512/mod.rs   |    17 +
     .../vendor/ring-0.17.14/src/arithmetic/limbs512/storage.rs      |    60 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/montgomery.rs  |   384 +
     system/crypto/vendor/ring-0.17.14/src/arithmetic/n0.rs          |    37 +
     system/crypto/vendor/ring-0.17.14/src/bb/boolmask.rs            |    41 +
     system/crypto/vendor/ring-0.17.14/src/bb/leaky.rs               |    27 +
     system/crypto/vendor/ring-0.17.14/src/bb/mod.rs                 |   162 +
     system/crypto/vendor/ring-0.17.14/src/bb/word.rs                |    44 +
     system/crypto/vendor/ring-0.17.14/src/bits.rs                   |   135 +
     system/crypto/vendor/ring-0.17.14/src/bssl.rs                   |    59 +
     system/crypto/vendor/ring-0.17.14/src/c.rs                      |    33 +
     system/crypto/vendor/ring-0.17.14/src/cpu.rs                    |   231 +
     system/crypto/vendor/ring-0.17.14/src/cpu/arm.rs                |   192 +
     system/crypto/vendor/ring-0.17.14/src/cpu/arm/darwin.rs         |   113 +
     system/crypto/vendor/ring-0.17.14/src/cpu/arm/fuchsia.rs        |    58 +
     system/crypto/vendor/ring-0.17.14/src/cpu/arm/linux.rs          |   107 +
     system/crypto/vendor/ring-0.17.14/src/cpu/arm/windows.rs        |    38 +
     system/crypto/vendor/ring-0.17.14/src/cpu/intel.rs              |   382 +
     .../crypto/vendor/ring-0.17.14/src/data/alg-rsa-encryption.der  |   Bin 0 -> 13 bytes
     system/crypto/vendor/ring-0.17.14/src/debug.rs                  |    84 +
     .../crypto/vendor/ring-0.17.14/src/deprecated_constant_time.rs  |    22 +
     system/crypto/vendor/ring-0.17.14/src/deprecated_test.rs        |    45 +
     system/crypto/vendor/ring-0.17.14/src/digest.rs                 |   680 +
     system/crypto/vendor/ring-0.17.14/src/digest/dynstate.rs        |    98 +
     system/crypto/vendor/ring-0.17.14/src/digest/sha1.rs            |   119 +
     system/crypto/vendor/ring-0.17.14/src/digest/sha2/fallback.rs   |   372 +
     system/crypto/vendor/ring-0.17.14/src/digest/sha2/ffi.rs        |    71 +
     system/crypto/vendor/ring-0.17.14/src/digest/sha2/mod.rs        |    34 +
     system/crypto/vendor/ring-0.17.14/src/digest/sha2/sha2_32.rs    |    63 +
     system/crypto/vendor/ring-0.17.14/src/digest/sha2/sha2_64.rs    |    60 +
     system/crypto/vendor/ring-0.17.14/src/ec.rs                     |    68 +
     system/crypto/vendor/ring-0.17.14/src/ec/curve25519.rs          |    22 +
     system/crypto/vendor/ring-0.17.14/src/ec/curve25519/ed25519.rs  |    32 +
     .../src/ec/curve25519/ed25519/ed25519_pkcs8_v2_template.der     |   Bin 0 -> 19 bytes
     .../vendor/ring-0.17.14/src/ec/curve25519/ed25519/signing.rs    |   275 +
     .../ring-0.17.14/src/ec/curve25519/ed25519/verification.rs      |    85 +
     system/crypto/vendor/ring-0.17.14/src/ec/curve25519/ops.rs      |   180 +
     system/crypto/vendor/ring-0.17.14/src/ec/curve25519/scalar.rs   |    78 +
     system/crypto/vendor/ring-0.17.14/src/ec/curve25519/x25519.rs   |   249 +
     system/crypto/vendor/ring-0.17.14/src/ec/keys.rs                |    97 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b.rs             |   239 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/curve.rs       |    93 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/ecdh.rs        |   243 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/ecdsa.rs       |     3 +
     .../vendor/ring-0.17.14/src/ec/suite_b/ecdsa/digest_scalar.rs   |   119 +
     .../src/ec/suite_b/ecdsa/ecPublicKey_p256_pkcs8_v1_template.der |   Bin 0 -> 41 bytes
     .../src/ec/suite_b/ecdsa/ecPublicKey_p384_pkcs8_v1_template.der |   Bin 0 -> 40 bytes
     .../crypto/vendor/ring-0.17.14/src/ec/suite_b/ecdsa/signing.rs  |   615 +
     .../vendor/ring-0.17.14/src/ec/suite_b/ecdsa/verification.rs    |   332 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/ops.rs         |  1406 ++
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/ops/elem.rs    |   167 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/ops/p256.rs    |   334 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/ops/p384.rs    |   304 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/private_key.rs |   203 +
     system/crypto/vendor/ring-0.17.14/src/ec/suite_b/public_key.rs  |   111 +
     system/crypto/vendor/ring-0.17.14/src/error/input_too_long.rs   |    39 +
     system/crypto/vendor/ring-0.17.14/src/error/into_unspecified.rs |    33 +
     system/crypto/vendor/ring-0.17.14/src/error/key_rejected.rs     |   111 +
     system/crypto/vendor/ring-0.17.14/src/error/mod.rs              |    58 +
     system/crypto/vendor/ring-0.17.14/src/error/unspecified.rs      |    85 +
     system/crypto/vendor/ring-0.17.14/src/hkdf.rs                   |   233 +
     system/crypto/vendor/ring-0.17.14/src/hmac.rs                   |   440 +
     system/crypto/vendor/ring-0.17.14/src/io.rs                     |    31 +
     system/crypto/vendor/ring-0.17.14/src/io/der.rs                 |   301 +
     system/crypto/vendor/ring-0.17.14/src/io/der_writer.rs          |    71 +
     system/crypto/vendor/ring-0.17.14/src/io/positive.rs            |    98 +
     system/crypto/vendor/ring-0.17.14/src/io/writer.rs              |    97 +
     system/crypto/vendor/ring-0.17.14/src/lib.rs                    |   177 +
     system/crypto/vendor/ring-0.17.14/src/limb.rs                   |   662 +
     system/crypto/vendor/ring-0.17.14/src/pbkdf2.rs                 |   344 +
     system/crypto/vendor/ring-0.17.14/src/pkcs8.rs                  |   216 +
     system/crypto/vendor/ring-0.17.14/src/polyfill.rs               |   107 +
     .../crypto/vendor/ring-0.17.14/src/polyfill/array_flat_map.rs   |   127 +
     .../crypto/vendor/ring-0.17.14/src/polyfill/array_split_map.rs  |    71 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/cold_error.rs    |   101 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/cstr.rs          |   107 +
     .../vendor/ring-0.17.14/src/polyfill/leading_zeros_skipped.rs   |    78 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/notsend.rs       |    30 +
     .../vendor/ring-0.17.14/src/polyfill/once_cell/LICENSE-APACHE   |   201 +
     .../vendor/ring-0.17.14/src/polyfill/once_cell/LICENSE-MIT      |    23 +
     .../crypto/vendor/ring-0.17.14/src/polyfill/once_cell/race.rs   |    77 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/ptr.rs           |    27 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/slice.rs         |    57 +
     .../crypto/vendor/ring-0.17.14/src/polyfill/slice/as_chunks.rs  |   114 +
     .../vendor/ring-0.17.14/src/polyfill/slice/as_chunks_mut.rs     |    88 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/sliceutil.rs     |    23 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/test.rs          |    29 +
     system/crypto/vendor/ring-0.17.14/src/polyfill/unwrap_const.rs  |    29 +
     system/crypto/vendor/ring-0.17.14/src/prefixed.rs               |   118 +
     system/crypto/vendor/ring-0.17.14/src/rand.rs                   |   167 +
     system/crypto/vendor/ring-0.17.14/src/rsa.rs                    |    76 +
     system/crypto/vendor/ring-0.17.14/src/rsa/keypair.rs            |   685 +
     system/crypto/vendor/ring-0.17.14/src/rsa/keypair_components.rs |    38 +
     system/crypto/vendor/ring-0.17.14/src/rsa/padding.rs            |   177 +
     system/crypto/vendor/ring-0.17.14/src/rsa/padding/pkcs1.rs      |   177 +
     system/crypto/vendor/ring-0.17.14/src/rsa/padding/pss.rs        |   289 +
     system/crypto/vendor/ring-0.17.14/src/rsa/public_exponent.rs    |   104 +
     system/crypto/vendor/ring-0.17.14/src/rsa/public_key.rs         |   228 +
     .../crypto/vendor/ring-0.17.14/src/rsa/public_key_components.rs |    52 +
     system/crypto/vendor/ring-0.17.14/src/rsa/public_modulus.rs     |    98 +
     .../ring-0.17.14/src/rsa/signature_rsa_example_private_key.der  |   Bin 0 -> 1192 bytes
     .../ring-0.17.14/src/rsa/signature_rsa_example_public_key.der   |   Bin 0 -> 270 bytes
     system/crypto/vendor/ring-0.17.14/src/rsa/verification.rs       |   231 +
     system/crypto/vendor/ring-0.17.14/src/signature.rs              |   409 +
     system/crypto/vendor/ring-0.17.14/src/tests/bits_tests.rs       |    64 +
     system/crypto/vendor/ring-0.17.14/src/tests/mod.rs              |    17 +
     system/crypto/vendor/ring-0.17.14/src/testutil.rs               |   640 +
     system/crypto/vendor/ring-0.17.14/tests/aead_tests.rs           |   653 +
     system/crypto/vendor/ring-0.17.14/tests/agreement_tests.rs      |   218 +
     system/crypto/vendor/ring-0.17.14/tests/constant_time_tests.rs  |    78 +
     system/crypto/vendor/ring-0.17.14/tests/digest_tests.rs         |   137 +
     .../vendor/ring-0.17.14/tests/ecdsa_test_private_key_p256.p8    |   Bin 0 -> 138 bytes
     .../vendor/ring-0.17.14/tests/ecdsa_test_public_key_p256.der    |     1 +
     .../ring-0.17.14/tests/ecdsa_test_public_key_p256_debug.txt     |     1 +
     system/crypto/vendor/ring-0.17.14/tests/ecdsa_tests.rs          |   321 +
     .../vendor/ring-0.17.14/tests/ed25519_test_private_key.bin      |     1 +
     .../vendor/ring-0.17.14/tests/ed25519_test_private_key.p8       |   Bin 0 -> 83 bytes
     .../vendor/ring-0.17.14/tests/ed25519_test_public_key.bin       |     2 +
     .../vendor/ring-0.17.14/tests/ed25519_test_public_key.der       |     1 +
     system/crypto/vendor/ring-0.17.14/tests/ed25519_tests.rs        |   236 +
     system/crypto/vendor/ring-0.17.14/tests/error_tests.rs          |    12 +
     system/crypto/vendor/ring-0.17.14/tests/hkdf_tests.rs           |   131 +
     system/crypto/vendor/ring-0.17.14/tests/hmac_tests.rs           |   113 +
     system/crypto/vendor/ring-0.17.14/tests/pbkdf2_tests.rs         |    72 +
     system/crypto/vendor/ring-0.17.14/tests/quic_tests.rs           |    87 +
     system/crypto/vendor/ring-0.17.14/tests/rand_tests.rs           |    79 +
     .../vendor/ring-0.17.14/tests/rsa_test_private_key_2048.p8      |   Bin 0 -> 1218 bytes
     .../vendor/ring-0.17.14/tests/rsa_test_public_key_2048.der      |   Bin 0 -> 270 bytes
     .../ring-0.17.14/tests/rsa_test_public_key_2048_debug.txt       |     1 +
     .../vendor/ring-0.17.14/tests/rsa_test_public_modulus.bin       |   Bin 0 -> 256 bytes
     system/crypto/vendor/ring-0.17.14/tests/rsa_tests.rs            |   348 +
     system/crypto/vendor/ring-0.17.14/tests/signature_tests.rs      |    30 +
     system/crypto/vendor/ring-0.17.14/third_party/fiat/LICENSE      |    15 +
     .../ring-0.17.14/third_party/fiat/asm/fiat_curve25519_adx_mul.S |   178 +
     .../third_party/fiat/asm/fiat_curve25519_adx_square.S           |   146 +
     .../crypto/vendor/ring-0.17.14/third_party/fiat/curve25519_32.h |  1479 ++
     .../crypto/vendor/ring-0.17.14/third_party/fiat/curve25519_64.h |   916 ++
     .../vendor/ring-0.17.14/third_party/fiat/curve25519_64_adx.h    |   695 +
     .../vendor/ring-0.17.14/third_party/fiat/curve25519_64_msvc.h   |  1225 ++
     system/crypto/vendor/ring-0.17.14/third_party/fiat/p256_32.h    |  2511 +++
     system/crypto/vendor/ring-0.17.14/third_party/fiat/p256_64.h    |   957 ++
     .../crypto/vendor/ring-0.17.14/third_party/fiat/p256_64_msvc.h  |  2002 +++
     system/crypto/vendor/rustc_version-0.4.1/.cargo-checksum.json   |     1 +
     system/crypto/vendor/rustc_version-0.4.1/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/rustc_version-0.4.1/.github/FUNDING.yml    |     2 +
     system/crypto/vendor/rustc_version-0.4.1/.github/dependabot.yml |    12 +
     .../vendor/rustc_version-0.4.1/.github/workflows/rust.yml       |    70 +
     system/crypto/vendor/rustc_version-0.4.1/Cargo.toml             |    44 +
     system/crypto/vendor/rustc_version-0.4.1/Cargo.toml.orig        |    17 +
     system/crypto/vendor/rustc_version-0.4.1/LICENSE-APACHE         |   201 +
     system/crypto/vendor/rustc_version-0.4.1/LICENSE-MIT            |    25 +
     system/crypto/vendor/rustc_version-0.4.1/README.md              |    81 +
     system/crypto/vendor/rustc_version-0.4.1/deny.toml              |     2 +
     system/crypto/vendor/rustc_version-0.4.1/src/lib.rs             |   424 +
     system/crypto/vendor/rustc_version-0.4.1/tests/all.rs           |   456 +
     system/crypto/vendor/rustls-0.23.49/.cargo-checksum.json        |     1 +
     system/crypto/vendor/rustls-0.23.49/.cargo_vcs_info.json        |     6 +
     system/crypto/vendor/rustls-0.23.49/.clippy.toml                |     6 +
     system/crypto/vendor/rustls-0.23.49/Cargo.lock                  |  1150 ++
     system/crypto/vendor/rustls-0.23.49/Cargo.toml                  |   234 +
     system/crypto/vendor/rustls-0.23.49/Cargo.toml.orig             |   135 +
     system/crypto/vendor/rustls-0.23.49/LICENSE-APACHE              |   201 +
     system/crypto/vendor/rustls-0.23.49/LICENSE-ISC                 |    15 +
     system/crypto/vendor/rustls-0.23.49/LICENSE-MIT                 |    25 +
     system/crypto/vendor/rustls-0.23.49/README.md                   |   222 +
     system/crypto/vendor/rustls-0.23.49/benches/benchmarks.rs       |    18 +
     system/crypto/vendor/rustls-0.23.49/build.rs                    |    13 +
     .../crypto/vendor/rustls-0.23.49/examples/internal/test_ca.rs   |   352 +
     system/crypto/vendor/rustls-0.23.49/src/bs_debug.rs             |    80 +
     system/crypto/vendor/rustls-0.23.49/src/builder.rs              |   290 +
     system/crypto/vendor/rustls-0.23.49/src/check.rs                |    70 +
     system/crypto/vendor/rustls-0.23.49/src/client/builder.rs       |   192 +
     system/crypto/vendor/rustls-0.23.49/src/client/client_conn.rs   |  1224 ++
     system/crypto/vendor/rustls-0.23.49/src/client/common.rs        |   121 +
     system/crypto/vendor/rustls-0.23.49/src/client/ech.rs           |  1365 ++
     system/crypto/vendor/rustls-0.23.49/src/client/handy.rs         |   527 +
     system/crypto/vendor/rustls-0.23.49/src/client/hs.rs            |  1169 ++
     system/crypto/vendor/rustls-0.23.49/src/client/test.rs          |   892 ++
     system/crypto/vendor/rustls-0.23.49/src/client/tls12.rs         |  1389 ++
     system/crypto/vendor/rustls-0.23.49/src/client/tls13.rs         |  1811 +++
     system/crypto/vendor/rustls-0.23.49/src/common_state.rs         |  1152 ++
     system/crypto/vendor/rustls-0.23.49/src/compress.rs             |   725 +
     system/crypto/vendor/rustls-0.23.49/src/conn.rs                 |  1343 ++
     system/crypto/vendor/rustls-0.23.49/src/conn/kernel.rs          |   268 +
     system/crypto/vendor/rustls-0.23.49/src/conn/unbuffered.rs      |   624 +
     .../crypto/vendor/rustls-0.23.49/src/crypto/aws_lc_rs/hpke.rs   |  1216 ++
     system/crypto/vendor/rustls-0.23.49/src/crypto/aws_lc_rs/mod.rs |   349 +
     .../vendor/rustls-0.23.49/src/crypto/aws_lc_rs/pq/hybrid.rs     |   205 +
     .../vendor/rustls-0.23.49/src/crypto/aws_lc_rs/pq/mlkem.rs      |   108 +
     .../crypto/vendor/rustls-0.23.49/src/crypto/aws_lc_rs/pq/mod.rs |    80 +
     .../crypto/vendor/rustls-0.23.49/src/crypto/aws_lc_rs/sign.rs   |  1016 ++
     .../vendor/rustls-0.23.49/src/crypto/aws_lc_rs/ticketer.rs      |   411 +
     .../crypto/vendor/rustls-0.23.49/src/crypto/aws_lc_rs/tls12.rs  |   465 +
     .../crypto/vendor/rustls-0.23.49/src/crypto/aws_lc_rs/tls13.rs  |   425 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/cipher.rs        |   364 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/hash.rs          |    81 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/hmac.rs          |    73 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/hpke.rs          |   145 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/mod.rs           |   793 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/hash.rs     |    60 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/hmac.rs     |    48 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/kx.rs       |   188 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/mod.rs      |   205 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/quic.rs     |   533 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/sign.rs     |   826 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/ticketer.rs |   366 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/tls12.rs    |   406 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/ring/tls13.rs    |   336 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/signer.rs        |   233 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/tls12.rs         |   167 +
     system/crypto/vendor/rustls-0.23.49/src/crypto/tls13.rs         |   403 +
     system/crypto/vendor/rustls-0.23.49/src/enums.rs                |   693 +
     system/crypto/vendor/rustls-0.23.49/src/error.rs                |  1394 ++
     system/crypto/vendor/rustls-0.23.49/src/hash_hs.rs              |   347 +
     system/crypto/vendor/rustls-0.23.49/src/key_log.rs              |    61 +
     system/crypto/vendor/rustls-0.23.49/src/key_log_file.rs         |   200 +
     system/crypto/vendor/rustls-0.23.49/src/lib.rs                  |   717 +
     system/crypto/vendor/rustls-0.23.49/src/limited_cache.rs        |   270 +
     system/crypto/vendor/rustls-0.23.49/src/lock.rs                 |    89 +
     system/crypto/vendor/rustls-0.23.49/src/manual/defaults.rs      |    59 +
     system/crypto/vendor/rustls-0.23.49/src/manual/features.rs      |   100 +
     system/crypto/vendor/rustls-0.23.49/src/manual/fips.rs          |    63 +
     system/crypto/vendor/rustls-0.23.49/src/manual/howto.rs         |   124 +
     system/crypto/vendor/rustls-0.23.49/src/manual/implvulns.rs     |   104 +
     system/crypto/vendor/rustls-0.23.49/src/manual/mod.rs           |    34 +
     system/crypto/vendor/rustls-0.23.49/src/manual/tlsvulns.rs      |   175 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/alert.rs           |    26 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/base.rs            |   258 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/ccs.rs             |    23 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/codec.rs           |   404 +
     .../crypto/vendor/rustls-0.23.49/src/msgs/deframer/buffers.rs   |   296 +
     .../crypto/vendor/rustls-0.23.49/src/msgs/deframer/handshake.rs |   525 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/deframer/mod.rs    |   238 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/enums.rs           |   553 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/ffdhe_groups.rs    |   323 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/fragmenter.rs      |   232 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/handshake.rs       |  3266 ++++
     system/crypto/vendor/rustls-0.23.49/src/msgs/handshake_test.rs  |  1052 ++
     system/crypto/vendor/rustls-0.23.49/src/msgs/macros.rs          |   329 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/message/inbound.rs |   170 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/message/mod.rs     |   262 +
     .../crypto/vendor/rustls-0.23.49/src/msgs/message/outbound.rs   |   422 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/message_test.rs    |   143 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/mod.rs             |    74 +
     system/crypto/vendor/rustls-0.23.49/src/msgs/persist.rs         |   568 +
     system/crypto/vendor/rustls-0.23.49/src/polyfill.rs             |     9 +
     system/crypto/vendor/rustls-0.23.49/src/quic.rs                 |  1091 ++
     system/crypto/vendor/rustls-0.23.49/src/rand.rs                 |    34 +
     system/crypto/vendor/rustls-0.23.49/src/record_layer.rs         |   358 +
     system/crypto/vendor/rustls-0.23.49/src/server/builder.rs       |   133 +
     system/crypto/vendor/rustls-0.23.49/src/server/common.rs        |    35 +
     system/crypto/vendor/rustls-0.23.49/src/server/handy.rs         |   369 +
     system/crypto/vendor/rustls-0.23.49/src/server/hs.rs            |   796 +
     system/crypto/vendor/rustls-0.23.49/src/server/server_conn.rs   |  1324 ++
     system/crypto/vendor/rustls-0.23.49/src/server/test.rs          |   615 +
     system/crypto/vendor/rustls-0.23.49/src/server/tls12.rs         |  1004 ++
     system/crypto/vendor/rustls-0.23.49/src/server/tls13.rs         |  1587 ++
     system/crypto/vendor/rustls-0.23.49/src/stream.rs               |   306 +
     system/crypto/vendor/rustls-0.23.49/src/suites.rs               |   275 +
     system/crypto/vendor/rustls-0.23.49/src/test_macros.rs          |    73 +
     system/crypto/vendor/rustls-0.23.49/src/ticketer.rs             |   365 +
     system/crypto/vendor/rustls-0.23.49/src/time_provider.rs        |    30 +
     system/crypto/vendor/rustls-0.23.49/src/tls12/mod.rs            |   380 +
     system/crypto/vendor/rustls-0.23.49/src/tls13/key_schedule.rs   |  1311 ++
     system/crypto/vendor/rustls-0.23.49/src/tls13/mod.rs            |   125 +
     system/crypto/vendor/rustls-0.23.49/src/vecbuf.rs               |   377 +
     system/crypto/vendor/rustls-0.23.49/src/verify.rs               |   383 +
     system/crypto/vendor/rustls-0.23.49/src/verifybench.rs          |   243 +
     system/crypto/vendor/rustls-0.23.49/src/versions.rs             |    97 +
     system/crypto/vendor/rustls-0.23.49/src/webpki/anchors.rs       |   143 +
     .../crypto/vendor/rustls-0.23.49/src/webpki/client_verifier.rs  |   669 +
     system/crypto/vendor/rustls-0.23.49/src/webpki/mod.rs           |   314 +
     .../crypto/vendor/rustls-0.23.49/src/webpki/server_verifier.rs  |   452 +
     system/crypto/vendor/rustls-0.23.49/src/webpki/verify.rs        |   293 +
     system/crypto/vendor/rustls-0.23.49/src/x509.rs                 |   147 +
     .../crypto/vendor/rustls-pki-types-1.16.0/.cargo-checksum.json  |     1 +
     .../crypto/vendor/rustls-pki-types-1.16.0/.cargo_vcs_info.json  |     6 +
     system/crypto/vendor/rustls-pki-types-1.16.0/Cargo.lock         |   668 +
     system/crypto/vendor/rustls-pki-types-1.16.0/Cargo.toml         |    89 +
     system/crypto/vendor/rustls-pki-types-1.16.0/Cargo.toml.orig    |    60 +
     system/crypto/vendor/rustls-pki-types-1.16.0/LICENSE-APACHE     |   201 +
     system/crypto/vendor/rustls-pki-types-1.16.0/LICENSE-MIT        |    25 +
     system/crypto/vendor/rustls-pki-types-1.16.0/README.md          |    53 +
     system/crypto/vendor/rustls-pki-types-1.16.0/src/alg_id.rs      |   395 +
     system/crypto/vendor/rustls-pki-types-1.16.0/src/base64.rs      |   750 +
     system/crypto/vendor/rustls-pki-types-1.16.0/src/data/README.md |    21 +
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ecdsa-p256.der  |     1 +
     .../rustls-pki-types-1.16.0/src/data/alg-ecdsa-p256k1.der       |   Bin 0 -> 16 bytes
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ecdsa-p384.der  |   Bin 0 -> 16 bytes
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ecdsa-p521.der  |   Bin 0 -> 16 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-ecdsa-sha256.der       |     1 +
     .../rustls-pki-types-1.16.0/src/data/alg-ecdsa-sha384.der       |     1 +
     .../rustls-pki-types-1.16.0/src/data/alg-ecdsa-sha512.der       |     1 +
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ed25519.der     |     1 +
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ed448.der       |     1 +
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ml-dsa-44.der   |     1 +
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ml-dsa-65.der   |     1 +
     .../vendor/rustls-pki-types-1.16.0/src/data/alg-ml-dsa-87.der   |     1 +
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-encryption.der     |   Bin 0 -> 13 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-pkcs1-sha256.der   |   Bin 0 -> 13 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-pkcs1-sha384.der   |   Bin 0 -> 13 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-pkcs1-sha512.der   |   Bin 0 -> 13 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-pss-sha256.der     |   Bin 0 -> 65 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-pss-sha384.der     |   Bin 0 -> 65 bytes
     .../rustls-pki-types-1.16.0/src/data/alg-rsa-pss-sha512.der     |   Bin 0 -> 65 bytes
     system/crypto/vendor/rustls-pki-types-1.16.0/src/lib.rs         |  1172 ++
     system/crypto/vendor/rustls-pki-types-1.16.0/src/pem.rs         |   564 +
     system/crypto/vendor/rustls-pki-types-1.16.0/src/server_name.rs |  1302 ++
     .../crypto/vendor/rustls-webpki-0.103.17/.cargo-checksum.json   |     1 +
     .../crypto/vendor/rustls-webpki-0.103.17/.cargo_vcs_info.json   |     6 +
     system/crypto/vendor/rustls-webpki-0.103.17/Cargo.lock          |   837 +
     system/crypto/vendor/rustls-webpki-0.103.17/Cargo.toml          |   172 +
     system/crypto/vendor/rustls-webpki-0.103.17/Cargo.toml.orig     |   124 +
     system/crypto/vendor/rustls-webpki-0.103.17/LICENSE             |    19 +
     system/crypto/vendor/rustls-webpki-0.103.17/README.md           |    79 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/alg_tests.rs    |   648 +
     .../crypto/vendor/rustls-webpki-0.103.17/src/aws_lc_rs_algs.rs  |   346 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/cert.rs         |   759 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/crl/mod.rs      |   374 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/crl/types.rs    |  1287 ++
     .../src/data/alg-rsa-pkcs1-sha256-absent-params.der             |     1 +
     .../src/data/alg-rsa-pkcs1-sha384-absent-params.der             |     1 +
     .../src/data/alg-rsa-pkcs1-sha512-absent-params.der             |     1 +
     .../src/data/distrusted/EMDVTLSCAG3B.spki.der                   |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMDVTLSCAG3C.spki.der                   |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMEVTLSCAG3B.spki.der                   |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMEVTLSCAG3C.spki.der                   |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMOVCSCAG3B.spki.der                    |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMOVCSCAG3C.spki.der                    |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMOVTLSCAG3B.spki.der                   |   Bin 0 -> 118 bytes
     .../src/data/distrusted/EMOVTLSCAG3C.spki.der                   |   Bin 0 -> 118 bytes
     system/crypto/vendor/rustls-webpki-0.103.17/src/der.rs          |   908 ++
     system/crypto/vendor/rustls-webpki-0.103.17/src/end_entity.rs   |   254 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/error.rs        |   466 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/lib.rs          |   224 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/ring_algs.rs    |   303 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/rpk_entity.rs   |    84 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/sct.rs          |   361 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/signed_data.rs  |   269 +
     .../vendor/rustls-webpki-0.103.17/src/subject_name/dns_name.rs  |  1059 ++
     .../rustls-webpki-0.103.17/src/subject_name/ip_address.rs       |   706 +
     .../vendor/rustls-webpki-0.103.17/src/subject_name/mod.rs       |   472 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/time.rs         |   283 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/trust_anchor.rs |   149 +
     system/crypto/vendor/rustls-webpki-0.103.17/src/verify_cert.rs  |  1536 ++
     system/crypto/vendor/rustls-webpki-0.103.17/src/x509.rs         |   134 +
     system/crypto/vendor/semver-1.0.28/.cargo-checksum.json         |     1 +
     system/crypto/vendor/semver-1.0.28/.cargo_vcs_info.json         |     6 +
     system/crypto/vendor/semver-1.0.28/.github/FUNDING.yml          |     1 +
     system/crypto/vendor/semver-1.0.28/.github/workflows/ci.yml     |   141 +
     system/crypto/vendor/semver-1.0.28/Cargo.lock                   |   450 +
     system/crypto/vendor/semver-1.0.28/Cargo.toml                   |    93 +
     system/crypto/vendor/semver-1.0.28/Cargo.toml.orig              |    45 +
     system/crypto/vendor/semver-1.0.28/LICENSE-APACHE               |   176 +
     system/crypto/vendor/semver-1.0.28/LICENSE-MIT                  |    23 +
     system/crypto/vendor/semver-1.0.28/README.md                    |    82 +
     system/crypto/vendor/semver-1.0.28/benches/parse.rs             |    21 +
     system/crypto/vendor/semver-1.0.28/src/display.rs               |   162 +
     system/crypto/vendor/semver-1.0.28/src/error.rs                 |   126 +
     system/crypto/vendor/semver-1.0.28/src/eval.rs                  |   175 +
     system/crypto/vendor/semver-1.0.28/src/identifier.rs            |   412 +
     system/crypto/vendor/semver-1.0.28/src/impls.rs                 |   160 +
     system/crypto/vendor/semver-1.0.28/src/lib.rs                   |   569 +
     system/crypto/vendor/semver-1.0.28/src/parse.rs                 |   404 +
     system/crypto/vendor/semver-1.0.28/src/serde.rs                 |   109 +
     system/crypto/vendor/semver-1.0.28/tests/node/mod.rs            |    43 +
     system/crypto/vendor/semver-1.0.28/tests/test_autotrait.rs      |    14 +
     system/crypto/vendor/semver-1.0.28/tests/test_identifier.rs     |    51 +
     system/crypto/vendor/semver-1.0.28/tests/test_version.rs        |   251 +
     system/crypto/vendor/semver-1.0.28/tests/test_version_req.rs    |   480 +
     system/crypto/vendor/semver-1.0.28/tests/util/mod.rs            |    54 +
     system/crypto/vendor/sha2-0.11.3/.cargo-checksum.json           |     1 +
     system/crypto/vendor/sha2-0.11.3/.cargo_vcs_info.json           |     6 +
     system/crypto/vendor/sha2-0.11.3/CHANGELOG.md                   |   257 +
     system/crypto/vendor/sha2-0.11.3/Cargo.lock                     |   105 +
     system/crypto/vendor/sha2-0.11.3/Cargo.toml                     |    91 +
     system/crypto/vendor/sha2-0.11.3/Cargo.toml.orig                |    45 +
     system/crypto/vendor/sha2-0.11.3/LICENSE-APACHE                 |   201 +
     system/crypto/vendor/sha2-0.11.3/LICENSE-MIT                    |    28 +
     system/crypto/vendor/sha2-0.11.3/README.md                      |   146 +
     system/crypto/vendor/sha2-0.11.3/benches/mod.rs                 |    22 +
     system/crypto/vendor/sha2-0.11.3/src/block_api.rs               |   261 +
     system/crypto/vendor/sha2-0.11.3/src/consts.rs                  |    80 +
     system/crypto/vendor/sha2-0.11.3/src/lib.rs                     |    69 +
     system/crypto/vendor/sha2-0.11.3/src/sha256.rs                  |    96 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/aarch64_sha2.rs     |   123 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/loongarch64_asm.rs  |   230 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/riscv_zknh.rs       |    17 +
     .../crypto/vendor/sha2-0.11.3/src/sha256/riscv_zknh/compact.rs  |    80 +
     .../crypto/vendor/sha2-0.11.3/src/sha256/riscv_zknh/unroll.rs   |   172 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/soft.rs             |    39 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/soft/compact.rs     |    71 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/soft/unroll.rs      |   146 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/wasm32_simd128.rs   |   195 +
     system/crypto/vendor/sha2-0.11.3/src/sha256/x86_sha.rs          |   108 +
     system/crypto/vendor/sha2-0.11.3/src/sha512.rs                  |    93 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/aarch64_sha3.rs     |   202 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/loongarch64_asm.rs  |   245 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/riscv_zknh.rs       |    50 +
     .../crypto/vendor/sha2-0.11.3/src/sha512/riscv_zknh/compact.rs  |    80 +
     .../crypto/vendor/sha2-0.11.3/src/sha512/riscv_zknh/unroll.rs   |   199 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/soft.rs             |    39 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/soft/compact.rs     |    71 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/soft/unroll.rs      |   153 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/wasm32_simd128.rs   |   177 +
     system/crypto/vendor/sha2-0.11.3/src/sha512/x86_avx2.rs         |   358 +
     system/crypto/vendor/sha2-0.11.3/tests/data/sha224_kat.blb      |   Bin 0 -> 179 bytes
     .../vendor/sha2-0.11.3/tests/data/sha224_serialization.bin      |   Bin 0 -> 104 bytes
     system/crypto/vendor/sha2-0.11.3/tests/data/sha256_kat.blb      |   Bin 0 -> 191 bytes
     .../vendor/sha2-0.11.3/tests/data/sha256_serialization.bin      |   Bin 0 -> 104 bytes
     system/crypto/vendor/sha2-0.11.3/tests/data/sha384_kat.blb      |   Bin 0 -> 239 bytes
     .../vendor/sha2-0.11.3/tests/data/sha384_serialization.bin      |   Bin 0 -> 208 bytes
     system/crypto/vendor/sha2-0.11.3/tests/data/sha512_224_kat.blb  |   Bin 0 -> 179 bytes
     .../vendor/sha2-0.11.3/tests/data/sha512_224_serialization.bin  |   Bin 0 -> 208 bytes
     system/crypto/vendor/sha2-0.11.3/tests/data/sha512_256_kat.blb  |   Bin 0 -> 191 bytes
     .../vendor/sha2-0.11.3/tests/data/sha512_256_serialization.bin  |   Bin 0 -> 208 bytes
     system/crypto/vendor/sha2-0.11.3/tests/data/sha512_kat.blb      |   Bin 0 -> 290 bytes
     .../vendor/sha2-0.11.3/tests/data/sha512_serialization.bin      |   Bin 0 -> 208 bytes
     system/crypto/vendor/sha2-0.11.3/tests/mod.rs                   |    43 +
     system/crypto/vendor/shlex-2.0.1/.cargo-checksum.json           |     1 +
     system/crypto/vendor/shlex-2.0.1/.cargo_vcs_info.json           |     6 +
     system/crypto/vendor/shlex-2.0.1/.github/workflows/test.yml     |    57 +
     system/crypto/vendor/shlex-2.0.1/CHANGELOG.md                   |    43 +
     system/crypto/vendor/shlex-2.0.1/Cargo.lock                     |     5 +
     system/crypto/vendor/shlex-2.0.1/Cargo.toml                     |    51 +
     system/crypto/vendor/shlex-2.0.1/Cargo.toml.orig                |    27 +
     system/crypto/vendor/shlex-2.0.1/LICENSE-APACHE                 |    13 +
     system/crypto/vendor/shlex-2.0.1/LICENSE-MIT                    |    21 +
     system/crypto/vendor/shlex-2.0.1/README.md                      |    39 +
     system/crypto/vendor/shlex-2.0.1/src/bytes.rs                   |   516 +
     system/crypto/vendor/shlex-2.0.1/src/lib.rs                     |   324 +
     system/crypto/vendor/shlex-2.0.1/src/quoting_warning.md         |   365 +
     system/crypto/vendor/signature-3.0.0/.cargo-checksum.json       |     1 +
     system/crypto/vendor/signature-3.0.0/.cargo_vcs_info.json       |     6 +
     system/crypto/vendor/signature-3.0.0/CHANGELOG.md               |   282 +
     system/crypto/vendor/signature-3.0.0/Cargo.lock                 |    50 +
     system/crypto/vendor/signature-3.0.0/Cargo.toml                 |    99 +
     system/crypto/vendor/signature-3.0.0/Cargo.toml.orig            |    27 +
     system/crypto/vendor/signature-3.0.0/LICENSE-APACHE             |   201 +
     system/crypto/vendor/signature-3.0.0/LICENSE-MIT                |    25 +
     system/crypto/vendor/signature-3.0.0/README.md                  |    85 +
     system/crypto/vendor/signature-3.0.0/src/encoding.rs            |    31 +
     system/crypto/vendor/signature-3.0.0/src/error.rs               |   101 +
     system/crypto/vendor/signature-3.0.0/src/hazmat.rs              |   114 +
     system/crypto/vendor/signature-3.0.0/src/keypair.rs             |    29 +
     system/crypto/vendor/signature-3.0.0/src/lib.rs                 |    53 +
     system/crypto/vendor/signature-3.0.0/src/signer.rs              |   351 +
     system/crypto/vendor/signature-3.0.0/src/verifier.rs            |   119 +
     system/crypto/vendor/subtle-2.6.1/.cargo-checksum.json          |     1 +
     system/crypto/vendor/subtle-2.6.1/.cargo_vcs_info.json          |     6 +
     system/crypto/vendor/subtle-2.6.1/.github/workflows/test.yml    |    64 +
     system/crypto/vendor/subtle-2.6.1/CHANGELOG.md                  |    74 +
     system/crypto/vendor/subtle-2.6.1/CONTRIBUTING.md               |    33 +
     system/crypto/vendor/subtle-2.6.1/Cargo.toml                    |    70 +
     system/crypto/vendor/subtle-2.6.1/Cargo.toml.orig               |    39 +
     system/crypto/vendor/subtle-2.6.1/LICENSE                       |    29 +
     system/crypto/vendor/subtle-2.6.1/README.md                     |    74 +
     system/crypto/vendor/subtle-2.6.1/src/lib.rs                    |  1008 ++
     system/crypto/vendor/subtle-2.6.1/tests/mod.rs                  |   432 +
     system/crypto/vendor/syn-2.0.119/.cargo-checksum.json           |     1 +
     system/crypto/vendor/syn-2.0.119/.cargo_vcs_info.json           |     6 +
     system/crypto/vendor/syn-2.0.119/Cargo.lock                     |  1912 +++
     system/crypto/vendor/syn-2.0.119/Cargo.toml                     |   272 +
     system/crypto/vendor/syn-2.0.119/Cargo.toml.orig                |    95 +
     system/crypto/vendor/syn-2.0.119/LICENSE-APACHE                 |   176 +
     system/crypto/vendor/syn-2.0.119/LICENSE-MIT                    |    23 +
     system/crypto/vendor/syn-2.0.119/README.md                      |   282 +
     system/crypto/vendor/syn-2.0.119/benches/file.rs                |    59 +
     system/crypto/vendor/syn-2.0.119/benches/rust.rs                |   189 +
     system/crypto/vendor/syn-2.0.119/src/attr.rs                    |   841 +
     system/crypto/vendor/syn-2.0.119/src/bigint.rs                  |    68 +
     system/crypto/vendor/syn-2.0.119/src/buffer.rs                  |   437 +
     system/crypto/vendor/syn-2.0.119/src/classify.rs                |   311 +
     system/crypto/vendor/syn-2.0.119/src/custom_keyword.rs          |   260 +
     system/crypto/vendor/syn-2.0.119/src/custom_punctuation.rs      |   305 +
     system/crypto/vendor/syn-2.0.119/src/data.rs                    |   425 +
     system/crypto/vendor/syn-2.0.119/src/derive.rs                  |   260 +
     system/crypto/vendor/syn-2.0.119/src/discouraged.rs             |   225 +
     system/crypto/vendor/syn-2.0.119/src/drops.rs                   |    58 +
     system/crypto/vendor/syn-2.0.119/src/error.rs                   |   473 +
     system/crypto/vendor/syn-2.0.119/src/export.rs                  |    73 +
     system/crypto/vendor/syn-2.0.119/src/expr.rs                    |  4179 +++++
     system/crypto/vendor/syn-2.0.119/src/ext.rs                     |   180 +
     system/crypto/vendor/syn-2.0.119/src/file.rs                    |   128 +
     system/crypto/vendor/syn-2.0.119/src/fixup.rs                   |   773 +
     system/crypto/vendor/syn-2.0.119/src/gen/clone.rs               |  2267 +++
     system/crypto/vendor/syn-2.0.119/src/gen/debug.rs               |  3238 ++++
     system/crypto/vendor/syn-2.0.119/src/gen/eq.rs                  |  2308 +++
     system/crypto/vendor/syn-2.0.119/src/gen/fold.rs                |  3906 +++++
     system/crypto/vendor/syn-2.0.119/src/gen/hash.rs                |  2878 ++++
     system/crypto/vendor/syn-2.0.119/src/gen/token.css              |   737 +
     system/crypto/vendor/syn-2.0.119/src/gen/visit.rs               |  3941 +++++
     system/crypto/vendor/syn-2.0.119/src/gen/visit_mut.rs           |  3761 +++++
     system/crypto/vendor/syn-2.0.119/src/generics.rs                |  1485 ++
     system/crypto/vendor/syn-2.0.119/src/group.rs                   |   294 +
     system/crypto/vendor/syn-2.0.119/src/ident.rs                   |   109 +
     system/crypto/vendor/syn-2.0.119/src/item.rs                    |  3539 +++++
     system/crypto/vendor/syn-2.0.119/src/lib.rs                     |  1016 ++
     system/crypto/vendor/syn-2.0.119/src/lifetime.rs                |   155 +
     system/crypto/vendor/syn-2.0.119/src/lit.rs                     |  1928 +++
     system/crypto/vendor/syn-2.0.119/src/lookahead.rs               |   350 +
     system/crypto/vendor/syn-2.0.119/src/mac.rs                     |   225 +
     system/crypto/vendor/syn-2.0.119/src/macros.rs                  |   182 +
     system/crypto/vendor/syn-2.0.119/src/meta.rs                    |   427 +
     system/crypto/vendor/syn-2.0.119/src/op.rs                      |   219 +
     system/crypto/vendor/syn-2.0.119/src/parse.rs                   |  1420 ++
     system/crypto/vendor/syn-2.0.119/src/parse_macro_input.rs       |   128 +
     system/crypto/vendor/syn-2.0.119/src/parse_quote.rs             |   244 +
     system/crypto/vendor/syn-2.0.119/src/pat.rs                     |   960 ++
     system/crypto/vendor/syn-2.0.119/src/path.rs                    |   965 ++
     system/crypto/vendor/syn-2.0.119/src/precedence.rs              |   210 +
     system/crypto/vendor/syn-2.0.119/src/print.rs                   |    16 +
     system/crypto/vendor/syn-2.0.119/src/punctuated.rs              |  1170 ++
     system/crypto/vendor/syn-2.0.119/src/restriction.rs             |   180 +
     system/crypto/vendor/syn-2.0.119/src/scan_expr.rs               |   270 +
     system/crypto/vendor/syn-2.0.119/src/sealed.rs                  |     4 +
     system/crypto/vendor/syn-2.0.119/src/span.rs                    |    63 +
     system/crypto/vendor/syn-2.0.119/src/spanned.rs                 |   118 +
     system/crypto/vendor/syn-2.0.119/src/stmt.rs                    |   504 +
     system/crypto/vendor/syn-2.0.119/src/thread.rs                  |    60 +
     system/crypto/vendor/syn-2.0.119/src/token.rs                   |  1104 ++
     system/crypto/vendor/syn-2.0.119/src/tt.rs                      |    97 +
     system/crypto/vendor/syn-2.0.119/src/ty.rs                      |  1286 ++
     system/crypto/vendor/syn-2.0.119/src/verbatim.rs                |    32 +
     system/crypto/vendor/syn-2.0.119/src/whitespace.rs              |    65 +
     system/crypto/vendor/syn-2.0.119/tests/common/eq.rs             |   926 ++
     system/crypto/vendor/syn-2.0.119/tests/common/mod.rs            |     6 +
     system/crypto/vendor/syn-2.0.119/tests/common/parse.rs          |    51 +
     system/crypto/vendor/syn-2.0.119/tests/common/visit.rs          |   119 +
     system/crypto/vendor/syn-2.0.119/tests/debug/gen.rs             |  5238 +++++++
     system/crypto/vendor/syn-2.0.119/tests/debug/mod.rs             |   147 +
     system/crypto/vendor/syn-2.0.119/tests/macros/mod.rs            |     7 +
     system/crypto/vendor/syn-2.0.119/tests/regression.rs            |     5 +
     system/crypto/vendor/syn-2.0.119/tests/regression/issue1108.rs  |     5 +
     system/crypto/vendor/syn-2.0.119/tests/regression/issue1235.rs  |    32 +
     system/crypto/vendor/syn-2.0.119/tests/repo/mod.rs              |  1023 ++
     system/crypto/vendor/syn-2.0.119/tests/repo/progress.rs         |    37 +
     system/crypto/vendor/syn-2.0.119/tests/snapshot/mod.rs          |    68 +
     system/crypto/vendor/syn-2.0.119/tests/test_asyncness.rs        |    49 +
     system/crypto/vendor/syn-2.0.119/tests/test_attribute.rs        |   231 +
     system/crypto/vendor/syn-2.0.119/tests/test_derive_input.rs     |   785 +
     system/crypto/vendor/syn-2.0.119/tests/test_expr.rs             |  1702 +++
     system/crypto/vendor/syn-2.0.119/tests/test_generics.rs         |   356 +
     system/crypto/vendor/syn-2.0.119/tests/test_grouping.rs         |    59 +
     system/crypto/vendor/syn-2.0.119/tests/test_ident.rs            |    87 +
     system/crypto/vendor/syn-2.0.119/tests/test_item.rs             |   371 +
     system/crypto/vendor/syn-2.0.119/tests/test_lit.rs              |   335 +
     system/crypto/vendor/syn-2.0.119/tests/test_meta.rs             |   180 +
     system/crypto/vendor/syn-2.0.119/tests/test_parse_buffer.rs     |   104 +
     system/crypto/vendor/syn-2.0.119/tests/test_parse_quote.rs      |   172 +
     system/crypto/vendor/syn-2.0.119/tests/test_parse_stream.rs     |   187 +
     system/crypto/vendor/syn-2.0.119/tests/test_pat.rs              |   158 +
     system/crypto/vendor/syn-2.0.119/tests/test_path.rs             |   116 +
     system/crypto/vendor/syn-2.0.119/tests/test_precedence.rs       |   556 +
     system/crypto/vendor/syn-2.0.119/tests/test_punctuated.rs       |    92 +
     system/crypto/vendor/syn-2.0.119/tests/test_receiver.rs         |   327 +
     system/crypto/vendor/syn-2.0.119/tests/test_round_trip.rs       |   225 +
     system/crypto/vendor/syn-2.0.119/tests/test_shebang.rs          |    73 +
     system/crypto/vendor/syn-2.0.119/tests/test_size.rs             |    54 +
     system/crypto/vendor/syn-2.0.119/tests/test_stmt.rs             |   337 +
     system/crypto/vendor/syn-2.0.119/tests/test_token_trees.rs      |    38 +
     system/crypto/vendor/syn-2.0.119/tests/test_ty.rs               |   471 +
     system/crypto/vendor/syn-2.0.119/tests/test_unparenthesize.rs   |    70 +
     system/crypto/vendor/syn-2.0.119/tests/test_visibility.rs       |   191 +
     system/crypto/vendor/syn-2.0.119/tests/zzz_stable.rs            |    33 +
     system/crypto/vendor/typenum-1.20.1/.cargo-checksum.json        |     1 +
     system/crypto/vendor/typenum-1.20.1/.cargo_vcs_info.json        |     6 +
     system/crypto/vendor/typenum-1.20.1/CHANGELOG.md                |   143 +
     system/crypto/vendor/typenum-1.20.1/Cargo.lock                  |   212 +
     system/crypto/vendor/typenum-1.20.1/Cargo.toml                  |    75 +
     system/crypto/vendor/typenum-1.20.1/Cargo.toml.orig             |    44 +
     system/crypto/vendor/typenum-1.20.1/LICENSE                     |     1 +
     system/crypto/vendor/typenum-1.20.1/LICENSE-APACHE              |   201 +
     system/crypto/vendor/typenum-1.20.1/LICENSE-MIT                 |    21 +
     system/crypto/vendor/typenum-1.20.1/README.md                   |    67 +
     system/crypto/vendor/typenum-1.20.1/src/array.rs                |   396 +
     system/crypto/vendor/typenum-1.20.1/src/bit.rs                  |   347 +
     system/crypto/vendor/typenum-1.20.1/src/gen.rs                  |     4 +
     system/crypto/vendor/typenum-1.20.1/src/gen/consts.rs           |  6567 ++++++++
     .../vendor/typenum-1.20.1/src/gen/generic_const_mappings.rs     |  4758 ++++++
     system/crypto/vendor/typenum-1.20.1/src/gen/op.rs               |  1030 ++
     system/crypto/vendor/typenum-1.20.1/src/int.rs                  |  1528 ++
     system/crypto/vendor/typenum-1.20.1/src/lib.rs                  |   173 +
     system/crypto/vendor/typenum-1.20.1/src/marker_traits.rs        |   189 +
     system/crypto/vendor/typenum-1.20.1/src/operator_aliases.rs     |   115 +
     system/crypto/vendor/typenum-1.20.1/src/private.rs              |   592 +
     system/crypto/vendor/typenum-1.20.1/src/tuple.rs                |   158 +
     system/crypto/vendor/typenum-1.20.1/src/type_operators.rs       |   626 +
     system/crypto/vendor/typenum-1.20.1/src/uint.rs                 |  2871 ++++
     system/crypto/vendor/typenum-1.20.1/tests/generated.rs          | 21247 ++++++++++++++++++++++++++
     system/crypto/vendor/unicode-ident-1.0.27/.cargo-checksum.json  |     1 +
     system/crypto/vendor/unicode-ident-1.0.27/.cargo_vcs_info.json  |     6 +
     system/crypto/vendor/unicode-ident-1.0.27/.github/FUNDING.yml   |     1 +
     .../crypto/vendor/unicode-ident-1.0.27/.github/workflows/ci.yml |   110 +
     system/crypto/vendor/unicode-ident-1.0.27/Cargo.lock            |   559 +
     system/crypto/vendor/unicode-ident-1.0.27/Cargo.toml            |    84 +
     system/crypto/vendor/unicode-ident-1.0.27/Cargo.toml.orig       |    42 +
     system/crypto/vendor/unicode-ident-1.0.27/LICENSE-APACHE        |   176 +
     system/crypto/vendor/unicode-ident-1.0.27/LICENSE-MIT           |    23 +
     system/crypto/vendor/unicode-ident-1.0.27/LICENSE-UNICODE       |    39 +
     system/crypto/vendor/unicode-ident-1.0.27/README.md             |   280 +
     system/crypto/vendor/unicode-ident-1.0.27/benches/xid.rs        |   126 +
     system/crypto/vendor/unicode-ident-1.0.27/src/lib.rs            |   292 +
     system/crypto/vendor/unicode-ident-1.0.27/src/tables.rs         |   684 +
     system/crypto/vendor/unicode-ident-1.0.27/tests/compare.rs      |    68 +
     system/crypto/vendor/unicode-ident-1.0.27/tests/fst/mod.rs      |    11 +
     .../vendor/unicode-ident-1.0.27/tests/fst/xid_continue.fst      |   Bin 0 -> 78779 bytes
     .../crypto/vendor/unicode-ident-1.0.27/tests/fst/xid_start.fst  |   Bin 0 -> 69927 bytes
     system/crypto/vendor/unicode-ident-1.0.27/tests/roaring/mod.rs  |    23 +
     system/crypto/vendor/unicode-ident-1.0.27/tests/static_size.rs  |    95 +
     system/crypto/vendor/unicode-ident-1.0.27/tests/tables/mod.rs   |     7 +
     .../crypto/vendor/unicode-ident-1.0.27/tests/tables/tables.rs   |   367 +
     system/crypto/vendor/unicode-ident-1.0.27/tests/trie/mod.rs     |     7 +
     system/crypto/vendor/unicode-ident-1.0.27/tests/trie/trie.rs    |   467 +
     system/crypto/vendor/universal-hash-0.6.1/.cargo-checksum.json  |     1 +
     system/crypto/vendor/universal-hash-0.6.1/.cargo_vcs_info.json  |     6 +
     system/crypto/vendor/universal-hash-0.6.1/CHANGELOG.md          |    83 +
     system/crypto/vendor/universal-hash-0.6.1/Cargo.lock            |    50 +
     system/crypto/vendor/universal-hash-0.6.1/Cargo.toml            |    89 +
     system/crypto/vendor/universal-hash-0.6.1/Cargo.toml.orig       |    23 +
     system/crypto/vendor/universal-hash-0.6.1/LICENSE-APACHE        |   201 +
     system/crypto/vendor/universal-hash-0.6.1/LICENSE-MIT           |    25 +
     system/crypto/vendor/universal-hash-0.6.1/README.md             |    45 +
     system/crypto/vendor/universal-hash-0.6.1/src/lib.rs            |   157 +
     system/crypto/vendor/untrusted-0.9.0/.cargo-checksum.json       |     1 +
     system/crypto/vendor/untrusted-0.9.0/.cargo_vcs_info.json       |     5 +
     system/crypto/vendor/untrusted-0.9.0/.github/workflows/ci.yml   |   212 +
     system/crypto/vendor/untrusted-0.9.0/Cargo.toml                 |    28 +
     system/crypto/vendor/untrusted-0.9.0/Cargo.toml.orig            |    17 +
     system/crypto/vendor/untrusted-0.9.0/LICENSE.txt                |    13 +
     system/crypto/vendor/untrusted-0.9.0/README.md                  |   109 +
     system/crypto/vendor/untrusted-0.9.0/deny.toml                  |    20 +
     system/crypto/vendor/untrusted-0.9.0/mk/cargo.sh                |   153 +
     system/crypto/vendor/untrusted-0.9.0/mk/install-build-tools.sh  |    95 +
     system/crypto/vendor/untrusted-0.9.0/mk/llvm-snapshot.gpg.key   |    54 +
     system/crypto/vendor/untrusted-0.9.0/mk/runner                  |    21 +
     system/crypto/vendor/untrusted-0.9.0/rustfmt.toml               |     5 +
     system/crypto/vendor/untrusted-0.9.0/src/input.rs               |   101 +
     system/crypto/vendor/untrusted-0.9.0/src/lib.rs                 |   121 +
     system/crypto/vendor/untrusted-0.9.0/src/no_panic.rs            |    40 +
     system/crypto/vendor/untrusted-0.9.0/src/reader.rs              |   140 +
     system/crypto/vendor/untrusted-0.9.0/tests/tests.rs             |   134 +
     .../wasi-0.11.1+wasi-snapshot-preview1/.cargo-checksum.json     |     1 +
     .../wasi-0.11.1+wasi-snapshot-preview1/.cargo_vcs_info.json     |     6 +
     .../.github/workflows/main.yml                                  |    44 +
     .../vendor/wasi-0.11.1+wasi-snapshot-preview1/.gitmodules       |     3 +
     .../wasi-0.11.1+wasi-snapshot-preview1/CODE_OF_CONDUCT.md       |    49 +
     .../vendor/wasi-0.11.1+wasi-snapshot-preview1/CONTRIBUTING.md   |     8 +
     .../crypto/vendor/wasi-0.11.1+wasi-snapshot-preview1/Cargo.lock |    23 +
     .../crypto/vendor/wasi-0.11.1+wasi-snapshot-preview1/Cargo.toml |    59 +
     .../vendor/wasi-0.11.1+wasi-snapshot-preview1/Cargo.toml.orig   |    29 +
     .../vendor/wasi-0.11.1+wasi-snapshot-preview1/LICENSE-APACHE    |   201 +
     .../LICENSE-Apache-2.0_WITH_LLVM-exception                      |   220 +
     .../vendor/wasi-0.11.1+wasi-snapshot-preview1/LICENSE-MIT       |    23 +
     .../wasi-0.11.1+wasi-snapshot-preview1/ORG_CODE_OF_CONDUCT.md   |   143 +
     .../crypto/vendor/wasi-0.11.1+wasi-snapshot-preview1/README.md  |    94 +
     .../vendor/wasi-0.11.1+wasi-snapshot-preview1/SECURITY.md       |    29 +
     .../crypto/vendor/wasi-0.11.1+wasi-snapshot-preview1/src/lib.rs |    47 +
     .../wasi-0.11.1+wasi-snapshot-preview1/src/lib_generated.rs     |  2366 +++
     system/crypto/vendor/zeroize-1.9.2/.cargo-checksum.json         |     1 +
     system/crypto/vendor/zeroize-1.9.2/.cargo_vcs_info.json         |     6 +
     system/crypto/vendor/zeroize-1.9.2/CHANGELOG.md                 |   330 +
     system/crypto/vendor/zeroize-1.9.2/Cargo.lock                   |   589 +
     system/crypto/vendor/zeroize-1.9.2/Cargo.toml                   |   130 +
     system/crypto/vendor/zeroize-1.9.2/Cargo.toml.orig              |    44 +
     system/crypto/vendor/zeroize-1.9.2/LICENSE-APACHE               |   202 +
     system/crypto/vendor/zeroize-1.9.2/LICENSE-MIT                  |    25 +
     system/crypto/vendor/zeroize-1.9.2/README.md                    |    96 +
     system/crypto/vendor/zeroize-1.9.2/benches/zeroize.rs           |    33 +
     system/crypto/vendor/zeroize-1.9.2/src/aarch64.rs               |    30 +
     system/crypto/vendor/zeroize-1.9.2/src/barrier.rs               |    89 +
     system/crypto/vendor/zeroize-1.9.2/src/bulk.rs                  |   114 +
     system/crypto/vendor/zeroize-1.9.2/src/lib.rs                   |   827 +
     system/crypto/vendor/zeroize-1.9.2/src/stack.rs                 |    52 +
     system/crypto/vendor/zeroize-1.9.2/src/x86.rs                   |    25 +
     system/crypto/vendor/zeroize-1.9.2/tests/alloc.rs               |    93 +
     system/crypto/vendor/zeroize-1.9.2/tests/zeroize.rs             |   316 +
     system/crypto/vendor/zeroize-1.9.2/tests/zeroize_derive.rs      |   372 +
     system/dos/src/bin/hours.rs                                     |    58 +
     system/dos/src/bin/keys.rs                                      |    55 +
     system/dos/src/bin/tones.rs                                     |   185 +
     system/font/draw.rs                                             |   285 +
     system/font/font.rs                                             |   189 +-
     system/font/truetype.rs                                         |   370 +
     system/kept.rs                                                  |    84 +
     system/kernel/Cargo.lock                                        |   127 +
     system/kernel/Cargo.toml                                        |     2 +
     system/kernel/link.ld                                           |     3 +-
     system/kernel/src/acpi.rs                                       |   117 +
     system/kernel/src/arch.rs                                       |   151 +-
     system/kernel/src/blk.rs                                        |    20 +-
     system/kernel/src/clock.rs                                      |    99 +
     system/kernel/src/desktop.rs                                    |  1300 +-
     system/kernel/src/dev.rs                                        |    10 +-
     system/kernel/src/driven.rs                                     |    92 +
     system/kernel/src/driven/words.rs                               |   101 +
     system/kernel/src/exec.rs                                       |   219 +-
     system/kernel/src/filter.rs                                     |   134 +
     system/kernel/src/fs.rs                                         |   738 +-
     system/kernel/src/gfx.rs                                        |    66 +-
     system/kernel/src/lazy.rs                                       |   149 +
     system/kernel/src/lock.rs                                       |    76 +
     system/kernel/src/main.rs                                       |   368 +-
     system/kernel/src/mem.rs                                        |   438 +-
     system/kernel/src/name.rs                                       |    37 +
     system/kernel/src/net/card.rs                                   |    56 +
     system/kernel/src/net/inet.rs                                   |   433 +
     system/kernel/src/net/mod.rs                                    |   170 +
     system/kernel/src/net/tcp.rs                                    |   255 +
     system/kernel/src/net/wire.rs                                   |   206 +
     system/kernel/src/notes.rs                                      |   234 +
     system/kernel/src/ps2.rs                                        |   155 +-
     system/kernel/src/random.rs                                     |   130 +
     system/kernel/src/rooms.rs                                      |   187 +
     system/kernel/src/save/format.rs                                |    23 +-
     system/kernel/src/save/mod.rs                                   |   148 +-
     system/kernel/src/settings.rs                                   |   147 +
     system/kernel/src/settings/text.rs                              |    56 +
     system/kernel/src/signal.rs                                     |    92 +
     system/kernel/src/snd.rs                                        |   218 +
     system/kernel/src/snd/mix.rs                                    |   142 +
     system/kernel/src/sock.rs                                       |   214 +-
     system/kernel/src/sys.rs                                        |  1436 +-
     system/kernel/src/sys32.rs                                      |    31 +
     system/kernel/src/task.rs                                       |   680 +-
     system/kernel/src/term.rs                                       |   194 +-
     system/kernel/src/tty.rs                                        |   256 +-
     system/kernel/src/virtio.rs                                     |     3 +-
     system/kernel/src/wait.rs                                       |    44 +-
     system/keys.rs                                                  |   119 +
     system/linux32/Cargo.lock                                       |     7 +
     system/linux32/Cargo.toml                                       |    11 +
     system/linux32/src/bin/attack32.rs                              |    71 +
     system/linux32/src/bin/hello-linux32.rs                         |    49 +
     system/linux32/src/lib.rs                                       |    50 +
     system/list.rs                                                  |    64 +
     system/loader/src/main.rs                                       |   254 +-
     system/samples/build.rs                                         |    33 +-
     system/samples/src/bin/copies.rs                                |    50 +
     system/samples/src/bin/hello-windows.rs                         |    10 +-
     system/samples/src/bin/letters.rs                               |    73 +
     system/samples/src/bin/memory.rs                                |    39 +
     system/samples/src/bin/names.rs                                 |   214 +
     system/samples/src/bin/pad.rs                                   |   307 +
     system/samples/src/bin/random.rs                                |    37 +
     system/samples/src/bin/sizes.rs                                 |   562 +
     system/samples/src/bin/sockets.rs                               |   257 +
     system/samples/src/bin/sounds.rs                                |   371 +
     system/samples/src/bin/times.rs                                 |   149 +
     system/services/README.md                                       |    16 +
     system/userland/Cargo.lock                                      |   463 +
     system/userland/Cargo.toml                                      |     5 +
     system/userland/src/begin.rs                                    |    44 +
     system/userland/src/bin/as-person.rs                            |    28 +
     system/userland/src/bin/asks.rs                                 |   479 +
     system/userland/src/bin/beep.rs                                 |    33 +
     system/userland/src/bin/clip.rs                                 |    25 +
     system/userland/src/bin/dosrun/main.rs                          |    65 +-
     system/userland/src/bin/dosrun/speaker.rs                       |   133 +
     system/userland/src/bin/fetch/http.rs                           |   171 +
     system/userland/src/bin/fetch/main.rs                           |   129 +
     system/userland/src/bin/file-box/ask.rs                         |    78 +
     system/userland/src/bin/file-box/main.rs                        |    46 +
     system/userland/src/bin/files.rs                                |   580 +
     system/userland/src/bin/filters.rs                              |   387 +
     system/userland/src/bin/get-brave/index.rs                      |    70 +
     system/userland/src/bin/get-brave/main.rs                       |   262 +
     system/userland/src/bin/hello-x.rs                              |   297 +
     system/userland/src/bin/jobs.rs                                 |   486 +
     system/userland/src/bin/knows.rs                                |    62 +
     system/userland/src/bin/limits.rs                               |   287 +
     system/userland/src/bin/locals.rs                               |    18 +-
     system/userland/src/bin/nets.rs                                 |   360 +
     system/userland/src/bin/open/main.rs                            |    68 +
     system/userland/src/bin/open/what.rs                            |    34 +
     system/userland/src/bin/pages.rs                                |   231 +
     system/userland/src/bin/rings.rs                                |   662 +
     system/userland/src/bin/rooms.rs                                |   628 +
     system/userland/src/bin/seals.rs                                |   246 +
     system/userland/src/bin/serves.rs                               |   120 +
     system/userland/src/bin/services/add.rs                         |    56 +
     system/userland/src/bin/services/main.rs                        |   628 +
     system/userland/src/bin/services/read.rs                        |   388 +
     system/userland/src/bin/services/watch.rs                       |   560 +
     system/userland/src/bin/shell.rs                                |   324 +-
     system/userland/src/bin/stuck.rs                                |    88 +
     system/userland/src/bin/terms.rs                                |   343 +
     system/userland/src/bin/to-do.rs                                |    29 +
     system/userland/src/bin/unpack/boxes.rs                         |   297 +
     system/userland/src/bin/unpack/main.rs                          |   632 +
     system/userland/src/bin/unpack/squash.rs                        |   245 +
     system/userland/src/bin/viewer.rs                               |   129 +
     system/userland/src/bin/waits.rs                                |    81 +
     system/userland/src/bin/winrun/base.rs                          |    12 +-
     system/userland/src/bin/winrun/clip.rs                          |   129 +
     system/userland/src/bin/winrun/crt.rs                           |   167 +-
     system/userland/src/bin/winrun/extra.rs                         |    49 +-
     system/userland/src/bin/winrun/fonts.rs                         |   347 +
     system/userland/src/bin/winrun/gui.rs                           |   363 +-
     system/userland/src/bin/winrun/kernel.rs                        |   198 +-
     system/userland/src/bin/winrun/main.rs                          |    20 +-
     system/userland/src/bin/winrun/net.rs                           |   563 +
     system/userland/src/bin/winrun/outlines.rs                      |   189 +
     system/userland/src/bin/winrun/res.rs                           |   127 +-
     system/userland/src/bin/winrun/seh.rs                           |     2 +-
     system/userland/src/bin/winrun/sound.rs                         |   365 +
     system/userland/src/bin/winrun/time.rs                          |   140 +
     system/userland/src/bin/xserver/clip.rs                         |   341 +
     system/userland/src/bin/xserver/draw.rs                         |   502 +
     system/userland/src/bin/xserver/input.rs                        |   604 +
     system/userland/src/bin/xserver/main.rs                         |   126 +
     system/userland/src/bin/xserver/present.rs                      |    39 +
     system/userland/src/bin/xserver/proto.rs                        |   143 +
     system/userland/src/bin/xserver/randr.rs                        |    57 +
     system/userland/src/bin/xserver/tree.rs                         |  1163 ++
     system/userland/src/bin/xserver/xi.rs                           |   167 +
     system/userland/src/bin/xserver/xkb.rs                          |   209 +
     system/userland/src/kit/canvas.rs                               |    96 +
     system/userland/src/kit/look.rs                                 |    21 +
     system/userland/src/kit/mod.rs                                  |    44 +
     system/userland/src/kit/ui.rs                                   |   590 +
     system/userland/src/lib.rs                                      |   144 +-
     system/userland/src/picture/bmp.rs                              |    92 +
     system/userland/src/picture/gif.rs                              |    93 +
     system/userland/src/picture/jpeg.rs                             |   448 +
     system/userland/src/picture/mod.rs                              |    53 +
     system/userland/src/picture/png.rs                              |   141 +
     system/userland/src/picture/show.rs                             |    99 +
     system/userland/src/squeeze.rs                                  |   717 +
     system/userland/src/text.rs                                     |   109 +
     system/userland/src/typefaces.rs                                |   201 +
     system/zone.rs                                                  |   156 +
     tests/acpi_tables.rs                                            |   201 +
     tests/apps.rs                                                   |   534 +
     tests/axiom.rs                                                  |  9059 ++++++++++-
     tests/axiom/day.rs                                              |   601 +
     tests/axiom/get_brave.rs                                        |   373 +
     tests/axiom/narrow.rs                                           |   247 +
     tests/common/made_font.rs                                       |   146 +
     tests/common/mod.rs                                             |   439 +-
     tests/common/signer.rs                                          |    27 +
     tests/common/tls.rs                                             |    57 +
     tests/crypto.rs                                                 |   371 +
     tests/docs.rs                                                   |   275 +
     tests/driven.rs                                                 |    77 +
     tests/fetch.rs                                                  |   153 +
     tests/file_box.rs                                               |   121 +
     tests/files_list.rs                                             |   105 +
     tests/filter.rs                                                 |   151 +
     tests/font.rs                                                   |   743 +
     tests/get_brave.rs                                              |    76 +
     tests/iso.rs                                                    |    73 +-
     tests/kept.rs                                                   |   131 +
     tests/keys.rs                                                   |   207 +
     tests/kit.rs                                                    |   578 +
     tests/locks.rs                                                  |   106 +
     tests/names.rs                                                  |    48 +
     tests/network.rs                                                |   467 +
     tests/notes.rs                                                  |   225 +
     tests/open.rs                                                   |    44 +
     tests/outside.rs                                                |     5 +-
     tests/outside/linux/timeout.expect                              |     2 +-
     tests/packets.rs                                                |   433 +
     tests/pictures.rs                                               |   618 +
     tests/rooms.rs                                                  |   141 +
     tests/services.rs                                               |  1952 +++
     tests/settings.rs                                               |   119 +
     tests/signed.rs                                                 |    87 +
     tests/sound.rs                                                  |   274 +
     tests/squeeze.rs                                                |   670 +
     tests/xserver.rs                                                |  3452 +++++
     2642 files changed, 935256 insertions(+), 2894 deletions(-)

## Libraries from Ubuntu

Brave needs these libraries of a system, so they are on the disc, unmodified. Each package is named with its version. Their licences are on the disc, in `/usr/share/doc` and `/usr/share/common-licenses`.
Their source, as Ubuntu publishes it, is the file `axiom-0002-2027-01-02-ada442b-sources.tar` of the release `build-0002`: https://github.com/barriellaw/AXIOMOS/releases/tag/build-0002

    fonts-dejavu-core 2.37-8
    libasound2-data 1.2.11-1ubuntu0.6
    libasound2-plugins 1.2.7.1-1ubuntu5
    libasound2t64 1.2.11-1ubuntu0.6
    libatk-bridge2.0-0t64 2.52.0-1build1
    libatk1.0-0t64 2.52.0-1build1
    libatspi2.0-0t64 2.52.0-1build1
    libavahi-client3 0.8-13ubuntu6.3
    libavahi-common3 0.8-13ubuntu6.3
    libblkid1 2.39.3-9ubuntu6.7
    libbrotli1 1.1.0-2ubuntu0.1
    libbsd0 0.12.1-1build1.1
    libbz2-1.0 1.0.8-5.1ubuntu0.1
    libc6 2.39-0ubuntu8.14
    libcairo-gobject2 1.18.0-3build1
    libcairo2 1.18.0-3build1
    libcap2 1:2.66-5ubuntu2.4
    libcom-err2 1.47.0-2.4~exp1ubuntu4.1
    libcups2t64 2.4.7-1.2ubuntu7.17
    libdatrie1 0.2.13-3build1
    libdbus-1-3 1.14.10-4ubuntu4.2
    libdrm2 2.4.125-1ubuntu0.1~24.04.2
    libepoxy0 1.5.10-1build1
    libexpat1 2.6.1-2ubuntu0.10
    libffi8 3.4.6-1build1
    libfontconfig1 2.15.0-1.1ubuntu2
    libfreetype6 2.13.2+dfsg-1ubuntu0.2
    libfribidi0 1.0.13-3build1
    libgbm1 25.2.8-0ubuntu0.24.04.5
    libgcc-s1 14.2.0-4ubuntu2~24.04.2
    libgcrypt20 1.10.3-2ubuntu0.2
    libgdk-pixbuf-2.0-0 2.42.10+dfsg-3ubuntu3.4
    libglib2.0-0t64 2.80.0-6ubuntu3.10
    libgmp10 2:6.3.0+dfsg-2ubuntu6.1
    libgnutls30t64 3.8.3-1.1ubuntu3.6
    libgpg-error0 1.47-3build2.1
    libgraphite2-3 1.3.14-2ubuntu0.24.04.1
    libgssapi-krb5-2 1.20.1-6ubuntu2.13
    libgtk-3-0t64 3.24.41-4ubuntu1.3
    libgtk-3-common 3.24.41-4ubuntu1.3
    libharfbuzz0b 8.3.0-2ubuntu0.1
    libhogweed6t64 3.9.1-2.2build1.1
    libidn2-0 2.3.7-2build1.1
    libjpeg-turbo8 2.1.5-2ubuntu2
    libk5crypto3 1.20.1-6ubuntu2.13
    libkeyutils1 1.6.3-3build1
    libkrb5-3 1.20.1-6ubuntu2.13
    libkrb5support0 1.20.1-6ubuntu2.13
    liblz4-1 1.9.4-1build1.1
    liblzma5 5.6.1+really5.4.5-1ubuntu0.4
    libmd0 1.1.0-2build1.1
    libmount1 2.39.3-9ubuntu6.7
    libnettle8t64 3.9.1-2.2build1.1
    libnspr4 2:4.35-1.1build1
    libnss3 2:3.98-1ubuntu0.3
    libp11-kit0 0.25.3-4ubuntu2.2
    libpango-1.0-0 1.52.1+ds-1ubuntu0.24.04.1
    libpangocairo-1.0-0 1.52.1+ds-1ubuntu0.24.04.1
    libpangoft2-1.0-0 1.52.1+ds-1ubuntu0.24.04.1
    libpcre2-8-0 10.42-4ubuntu2.2
    libpixman-1-0 0.42.2-1build1
    libpng16-16t64 1.6.43-5ubuntu0.7
    libselinux1 3.5-2ubuntu2.1
    libsqlite3-0 3.45.1-1ubuntu2.15
    libsystemd0 255.4-1ubuntu8.19
    libtasn1-6 4.19.0-3ubuntu0.24.04.2
    libthai0 0.1.29-2build1
    libudev1 255.4-1ubuntu8.19
    libunistring5 1.1-2build1.1
    libwayland-client0 1.22.0-2.1build1
    libwayland-cursor0 1.22.0-2.1build1
    libwayland-egl1 1.22.0-2.1build1
    libx11-6 2:1.8.7-1ubuntu0.1
    libx11-data 2:1.8.7-1ubuntu0.1
    libx11-xcb1 2:1.8.7-1ubuntu0.1
    libxau6 1:1.0.9-1build6
    libxcb-render0 1.15-1ubuntu2
    libxcb-shm0 1.15-1ubuntu2
    libxcb1 1.15-1ubuntu2
    libxcomposite1 1:0.4.5-1build3
    libxcursor1 1:1.2.1-1build1
    libxdamage1 1:1.1.6-1build1
    libxdmcp6 1:1.1.3-0ubuntu6
    libxext6 2:1.3.4-1build2
    libxfixes3 1:6.0.0-2build1
    libxi6 2:1.8.1-1ubuntu0.2
    libxinerama1 2:1.1.4-3build1
    libxkbcommon0 1.6.0-1build1
    libxrandr2 2:1.5.2-2build1
    libxrender1 1:0.9.10-1.1ubuntu0.1
    libzstd1 1.5.5+dfsg2-2ubuntu0.1
    shared-mime-info 2.4-4
    zlib1g 1:1.3.dfsg-3.1ubuntu2.3

## The file

- Name: axiom-0002-2027-01-02-ada442b.iso
- Size: 96337920 bytes
- SHA-256: c94932ab136628d4fd032de571114c6447aa0f037e64f2344036b2694e2947e7
- SHA-256 of axiom-0002-2027-01-02-ada442b-sources.tar: b4b029ea8ef4a9563d80be3528c1dab7261ab30f060b58962d7b581f3a93e4ab

All 775 tests passed on this commit. AXIOM started from this disc and ran a Linux, a Windows and a DOS program before the build was saved.
