# Saved builds of AXIOM

Written by `save-build.sh`; changes made here by hand are lost.

## Recommended: build 0002

**[axiom-0002-2027-01-02-ada442b.iso](0002-2027-01-02-ada442b/axiom-0002-2027-01-02-ada442b.iso)** ([details](0002-2027-01-02-ada442b/details.md)). `latest` always leads to the newest build.

AXIOM keeps its files in a file on your computer. Make that once, from the small one beside the disc. It can grow to 2.5 GB, and takes up only what is used:

    install -m 600 axiom-0002-2027-01-02-ada442b-files.start axiom-files.img
    truncate -s 2560M axiom-files.img

Then start AXIOM with QEMU and its OVMF firmware:

    qemu-system-x86_64 -machine q35 -accel kvm -accel tcg -cpu max -m 2560 -vga std -bios /usr/share/ovmf/OVMF.fd -nic user,model=virtio-net-pci -device virtio-rng-pci -cdrom axiom-0002-2027-01-02-ada442b.iso -drive file=axiom-files.img,format=raw,if=virtio,werror=report

At the first start AXIOM offers to install the web browser Brave, which it gets from brave.com. That is what the 2,560 MB of memory are for; without Brave, 1,024 are enough.

Programs in AXIOM can reach the Internet, your home network and services on this computer. With `-nic none` instead, they can't. Without `-drive` and what follows it, new files are lost when AXIOM is turned off.

With this repository and Rust, `cargo run -- --cd builds/0002-2027-01-02-ada442b/axiom-0002-2027-01-02-ada442b.iso` does all of that.

## All builds

| Build | Made | Commit | Latest change |
|---|---|---|---|
| [0002](0002-2027-01-02-ada442b/details.md) **recommended** | 2027-01-02 15:22 UTC | ada442b | Merge spec-08-stage-1: a small 32-bit Linux program runs |
| [0001](0001-2026-12-26-92c5063/details.md) | 2026-12-26 17:10 UTC | 92c5063 | feat: save every build as an ISO file that starts, with what changed |

`sources` holds the source code of BusyBox, which is on the discs. The source of the other packages on a disc is with its release on GitHub: its details say where.
