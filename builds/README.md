# Saved builds of AXIOM

Written by `save-build.sh`; changes made here by hand are lost.

## Recommended: build 0001

**[axiom-0001-2026-12-26-92c5063.iso](0001-2026-12-26-92c5063/axiom-0001-2026-12-26-92c5063.iso)** ([details](0001-2026-12-26-92c5063/details.md)). `latest` always leads to the newest build.

Start it with QEMU and its OVMF firmware:

    qemu-system-x86_64 -machine q35 -m 1024 -vga std -bios /usr/share/ovmf/OVMF.fd -cdrom axiom-0001-2026-12-26-92c5063.iso

New files are lost when it is turned off. With this repository and Rust, `cargo run -- --cd builds/0001-2026-12-26-92c5063/axiom-0001-2026-12-26-92c5063.iso` keeps them.

## All builds

| Build | Made | Commit | Latest change |
|---|---|---|---|
| [0001](0001-2026-12-26-92c5063/details.md) **recommended** | 2026-12-26 17:10 UTC | 92c5063 | feat: save every build as an ISO file that starts, with what changed |

`sources` holds the source code of BusyBox, which is on the discs.
