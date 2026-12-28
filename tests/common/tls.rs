//! Certificates and servers for the tests of secure connections. OpenSSL makes them, which shares no code with what AXIOM uses, and each
//! run makes its own: no secret key is ever kept. Only options that OpenSSL 3.0 has: GitHub's computers aren't the newest.
use super::temp;
use std::{fs, io::{BufRead, BufReader}, path::{Path, PathBuf}, process::{Child, Command, Stdio}};

pub const P256: &[&str] = &["-algorithm", "EC", "-pkeyopt", "ec_paramgen_curve:P-256"];
pub const RSA: &[&str] = &["-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:2048"];
pub const ED25519: &[&str] = &["-algorithm", "ED25519"];
/// What a certificate may be used for.
pub const MAY_SIGN: &str = "basicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\nsubjectKeyIdentifier=hash\n";
pub fn server(name: &str) -> String { format!("basicConstraints=critical,CA:FALSE\nextendedKeyUsage=serverAuth\nsubjectAltName=DNS:{name}\n") }

/// A folder with keys and certificates: `NAME.key` and `NAME.pem`. It goes when the test does.
pub struct Folder(pub PathBuf);
impl Drop for Folder { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
impl Folder {
    pub fn new(name: &str) -> Folder { let d = temp(name); let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap(); Folder(d) }
    pub fn at(&self, name: &str) -> PathBuf { self.0.join(name) }
    fn openssl(&self, args: &[&str]) {
        let o = Command::new("openssl").args(args).current_dir(&self.0).env("OPENSSL_CONF", self.at("conf")).output().unwrap();
        assert!(o.status.success(), "openssl {args:?}\n{}", String::from_utf8_lossy(&o.stderr));
    }
    /// A key and its certificate, good for 30 days from now, signed by `by` or by itself.
    pub fn make(&self, name: &str, kind: &[&str], by: Option<&str>, may: &str) {
        let f = |end: &str| format!("{name}.{end}");
        fs::write(self.at("conf"), "[req]\ndistinguished_name=dn\n[dn]\n").unwrap();
        fs::write(self.at(&f("ext")), may).unwrap();
        self.openssl(&[&["genpkey", "-out", &f("key")], kind].concat());
        self.openssl(&["req", "-new", "-key", &f("key"), "-subj", &format!("/CN=AXIOM test {name}"), "-out", &f("csr")]);
        let (cert, key) = (format!("{}.pem", by.unwrap_or("")), format!("{}.key", by.unwrap_or(name)));
        let signer: Vec<&str> = if by.is_some() { vec!["-CA", &cert, "-CAkey", &key] } else { vec!["-signkey", &key] };
        let serial = format!("{}", 1 + fs::read_dir(&self.0).unwrap().count());
        self.openssl(&[&["x509", "-req", "-in", &f("csr"), "-days", "30", "-set_serial", &serial, "-extfile", &f("ext"), "-out", &f("pem")][..], &signer].concat());
    }
    /// A web server that shows the certificate `name`, and gives out the files in the folder as they are: each holds a whole answer.
    pub fn serve(&self, name: &str, more: &[&str]) -> Server {
        let mut c = Command::new("openssl").args(["s_server", "-accept", "127.0.0.1:0", "-HTTP", "-cert", &format!("{name}.pem"), "-key", &format!("{name}.key")]).args(more)
            .current_dir(&self.0).env("OPENSSL_CONF", self.at("conf")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let mut out = BufReader::new(c.stdout.take().unwrap());
        let port = loop {
            let mut l = String::new();
            assert!(out.read_line(&mut l).unwrap() > 0, "openssl s_server {name} {more:?} didn't start");
            if let Some(p) = l.trim().strip_prefix("ACCEPT ").and_then(|a| a.rsplit(':').next()?.parse().ok()) { break p; }
        };
        std::thread::spawn(move || { let _ = std::io::copy(&mut out, &mut std::io::sink()); });
        Server { c, port }
    }
}
pub struct Server { c: Child, pub port: u16 }
impl Drop for Server { fn drop(&mut self) { let _ = self.c.kill(); let _ = self.c.wait(); } }
/// Whether this computer can make them.
pub fn openssl() -> bool {
    let ok = Command::new("openssl").arg("version").output().is_ok_and(|o| o.status.success());
    if !ok { super::skip("OpenSSL isn't on this computer"); }
    ok
}
pub fn text(p: &Path) -> String { fs::read_to_string(p).unwrap() }
