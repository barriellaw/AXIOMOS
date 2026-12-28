#!/usr/bin/env python3
"""Gets the roots that Mozilla trusts for websites, and writes mozilla/, limited and README.md anew.

    python3 -I system/certs/renew.py

Run by hand, with the network and `openssl`; the build never runs it. Read `git diff` and what it prints before you commit:
whoever is in this list can vouch for every website.
"""
import base64, csv, datetime, hashlib, io, pathlib, re, shutil, subprocess, sys, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
REPORT = "https://ccadb.my.salesforce-sites.com/mozilla/IncludedCACertificateReportPEMCSV"
OTHER = "https://curl.se/ca/cacert.pem"  # made by others from Mozilla's own source code, to compare with
PEM = re.compile("-----BEGIN CERTIFICATE-----([A-Za-z0-9+/=\\s]+)-----END CERTIFICATE-----")

def get(address):
    with urllib.request.urlopen(address, timeout=60) as r: return r.read().decode("utf-8")
def ders(text): return [base64.b64decode("".join(b.split()), validate=True) for b in PEM.findall(text)]
def openssl(der, *what): return subprocess.run(["openssl", "x509", "-inform", "DER", "-noout", *what], input=der, capture_output=True, check=True).stdout.decode().strip()

found, today = [], datetime.datetime.now(datetime.timezone.utc)
for row in csv.DictReader(io.StringIO(get(REPORT))):
    if "Websites" not in row["Trust Bits"].split(";"): continue
    name = " ".join((row["Common Name or Certificate Name"] or row["Certificate Issuer Organization"]).split())
    der, = ders(row["PEM Info"])
    sum256 = hashlib.sha256(der).hexdigest()
    if sum256 != row["SHA-256 Fingerprint"].lower(): sys.exit(f"{name}: the certificate isn't the one its own line names")
    if datetime.datetime.strptime(row["Valid To [GMT]"], "%Y.%m.%d").replace(tzinfo=datetime.timezone.utc) < today: sys.exit(f"{name}: out of date, and still in the list")
    why = []
    if row["Distrust for TLS After Date"]: why.append("nothing issued after " + row["Distrust for TLS After Date"].replace(".", "-"))
    if row["Mozilla Applied Constraints"]: why.append("only for " + " ".join(row["Mozilla Applied Constraints"].split()))
    found.append((openssl(der, "-subject_hash"), sum256, der, name, ", ".join(why)))
found.sort(key=lambda f: f[:2])
if len(found) < 50 or len({f[1] for f in found}) != len(found): sys.exit(f"{len(found)} roots: that can't be right")

new, hashes, limited, table, everything = HERE / "mozilla.new", {}, [], [], b""
shutil.rmtree(new, ignore_errors=True)
new.mkdir()
for hash_, sum256, der, name, why in found:
    n = hashes[hash_] = hashes.get(hash_, -1) + 1
    at, b = f"{hash_}.{n}", base64.b64encode(der).decode()
    pem = "-----BEGIN CERTIFICATE-----\n" + "".join(b[i:i + 64] + "\n" for i in range(0, len(b), 64)) + "-----END CERTIFICATE-----\n"
    (new / at).write_text(pem)
    everything += pem.encode()
    if why: limited.append(f"{at} {why}: {name}\n")
    table.append(f"| `{at}` | {name.replace('|', '/')} | `{sum256[:16]}` |\n")
shutil.rmtree(HERE / "mozilla", ignore_errors=True)
new.rename(HERE / "mozilla")
(HERE / "limited").write_text("".join(limited))

readme = HERE / "README.md"
head = readme.read_text().split("<!-- renew.py writes what follows -->")[0]
readme.write_text(f"""{head}<!-- renew.py writes what follows -->

- Taken on: {today:%Y-%m-%d}
- From: {REPORT}
- Roots: {len(found)}
- Limited, so not for AXIOM's own programs: {len(limited)}
- SHA-256 of all files, in the order of their names: {hashlib.sha256(everything).hexdigest()}

| File | Name | Its SHA-256 begins with |
|---|---|---|
{''.join(table)}""")

theirs, ours = {hashlib.sha256(d).hexdigest(): d for d in ders(get(OTHER))}, {f[1]: f[3] for f in found}
print(f"{len(found)} roots, {len(limited)} of them limited. {OTHER} has {len(theirs)}.")
for s in ours.keys() - theirs.keys(): print(f"only here:  {s[:16]} {ours[s]}")
for s in theirs.keys() - ours.keys(): print(f"only there: {s[:16]} {openssl(theirs[s], '-subject', '-enddate')}")
