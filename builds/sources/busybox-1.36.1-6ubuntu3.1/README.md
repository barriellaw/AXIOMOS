# Source of the BusyBox on AXIOM's discs

The discs hold an unmodified copy of BusyBox 1:1.36.1-6ubuntu3.1, the program in Ubuntu's package `busybox-static`.
BusyBox is under the GNU General Public License, version 2. This folder holds its complete source as
Ubuntu publishes it; the licence is the file `LICENSE` inside `busybox_*.orig.tar.bz2`.

That program, and AXIOM's own Linux programs, also contain parts of the GNU C Library, which is under
the GNU Lesser General Public License, version 2.1 or later. Its source isn't stored here. BusyBox was
built with glibc (= 2.39-0ubuntu8.2): https://launchpad.net/ubuntu/+source/glibc
