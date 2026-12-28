# AXIOM's own services

One file for each, called `<name>.service`. `build.rs` puts every one of them at `/axiom/services.d/`, and
`/axiom/services` starts them. There is none yet: each spec adds its own when it is built.

```
name = "backup"
says = "Copies your files to your backup disk"
if-off = "Your files are safe, but no new copies are being made."
run = "/axiom/backup --service"
socket = "/run/axiom/backup"
```

`if-off` is needed here: people read it when AXIOM gives the service up. The program stays in the foreground, and
gets the socket as file 3, already listening. `services check FILE` says what is wrong with a file, and
`docs/specs/63-services.md` has every line there can be.
