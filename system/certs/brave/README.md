# Whose word counts for Brave

`get-brave` (spec 46) fetches the official Brave from Brave's own server when a person asks for it. AXIOM has no Brave, only what is in this folder:

- `keys.gpg`: the public keys with which Brave signs its list of packages for Debian and Ubuntu. On AXIOM's disk it is `/axiom/brave.keys`.
- `address`: where that list is. On the disk it is `/axiom/brave.address`.

**The keys come from** https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg, which Brave names at https://brave.com/linux/.
Taken on 2027-01-01, SHA-256 `c85e85aa3d1783ffaa649ee8dbbc22af7f87192d304602d37e3018226b394788`.

| Fingerprint | Ends |
|---|---|
| `DBF1A116C220B8C7164F98230686B78420038257`, which signs today | 2032-12-24 |
| `47D32A74E9A9E013A4B4926C68D513D36A73CD96` | 2035-03-15 |
| `B2A3DCA350E67256740DF904DE4EC67BE4B0DCA0` | 2035-07-27 |

**To renew them:** fetch that file again, and compare what `gpg --show-keys --with-fingerprint keys.gpg` says with the table and with what Brave's website says. Then change
the file, the sum and the table. `cargo test --test signed -- --ignored` asks Brave's server whether one of them still signs the list.

AXIOM doesn't look at the day on which a key ends: its clock can be wrong, and a list of keys is renewed here. Take a key out when Brave stops using it.
