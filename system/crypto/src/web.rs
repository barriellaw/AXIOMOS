//! Secure connections to websites (spec 49, stage 4). For programs only: `ring`, which this stands on, has assembly and C, and asks the
//! system for random numbers itself. The connection, the time and whom to trust come from the caller.
//!
//! There is no way round the check, and there may never be one: a program that can be told to skip it will be.
extern crate std;
use rustls::{CertificateError, ClientConfig, ClientConnection, Error, RootCertStore, StreamOwned, client::Resumption, crypto, pki_types::{CertificateDer, ServerName, UnixTime, pem::PemObject}, time_provider::TimeProvider, version::{TLS12, TLS13}};
use std::{io::{self, ErrorKind, Read, Write}, string::ToString, sync::Arc, time::Duration};

/// Who may vouch for websites.
#[derive(Clone)]
pub struct Trust(Arc<RootCertStore>);
impl Trust {
    /// From certificates in PEM, one after the other. `None`: there is none, or one that can't be read. Part of a list isn't the list.
    pub fn read(pem: &[u8]) -> Option<Trust> {
        let mut all = RootCertStore::empty();
        for c in CertificateDer::pem_slice_iter(pem) { all.add(c.ok()?).ok()?; }
        (!all.is_empty()).then(|| Trust(Arc::new(all)))
    }
    pub fn count(&self) -> usize { self.0.len() }
}

/// Why it can't be sure who is on the other side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why { /** nobody it trusts vouches for them */ Stranger, /** it is somebody else's certificate */ Name, /** too early or too late, by the caller's clock */ Time, /** damaged, or meant for something else */ Broken }
/// Why there is no connection.
#[derive(Debug)]
pub enum No { Unsure(Why), /** something answered, but not with TLS 1.2 or 1.3 */ Speech, /** what the connection itself said */ Line(io::Error) }

fn why(e: &CertificateError) -> Why {
    use CertificateError::*;
    match e {
        UnknownIssuer => Why::Stranger,
        // Made by whoever runs the server and allowed to sign: what `openssl req -x509` makes.
        Other(o) if o.0.downcast_ref() == Some(&webpki::Error::CaUsedAsEndEntity) => Why::Stranger,
        NotValidForName | NotValidForNameContext { .. } => Why::Name,
        Expired | ExpiredContext { .. } | NotValidYet | NotValidYetContext { .. } => Why::Time,
        _ => Why::Broken,
    }
}
impl From<io::Error> for No {
    fn from(e: io::Error) -> No {
        match e.get_ref().and_then(|e| e.downcast_ref::<Error>()) {
            Some(Error::InvalidCertificate(c)) => No::Unsure(why(c)),
            Some(Error::NoCertificatesPresented) => No::Unsure(Why::Broken),
            Some(_) => No::Speech,
            None if e.kind() == ErrorKind::UnexpectedEof => No::Speech,
            None => No::Line(e),
        }
    }
}

#[derive(Debug)]
struct Clock(u64);
impl TimeProvider for Clock { fn current_time(&self) -> Option<UnixTime> { Some(UnixTime::since_unix_epoch(Duration::from_secs(self.0))) } }

/// A connection to `name`, over `line`, after it is sure that it is `name`: somebody in `trust` vouches for it at the time `now`, in
/// seconds since 1970. Nothing the caller wants to say has gone out before that.
pub fn web<S: Read + Write>(name: &str, trust: &Trust, now: u64, mut line: S) -> Result<Web<S>, No> {
    let name = ServerName::try_from(name.to_string()).map_err(|_| No::Unsure(Why::Name))?;
    // Outdated, says rustls, because it can't agree on keys in a way that holds against quantum computers: spec 49, "Open questions".
    #[allow(deprecated)]
    let ring = crypto::ring::default_provider();
    let mut how = ClientConfig::builder_with_details(Arc::new(ring), Arc::new(Clock(now))).with_protocol_versions(&[&TLS13, &TLS12]).map_err(|_| No::Speech)?
        .with_root_certificates(trust.0.clone()).with_no_client_auth();
    how.resumption = Resumption::disabled();
    let mut c = ClientConnection::new(Arc::new(how), name).map_err(|_| No::Speech)?;
    while c.is_handshaking() { c.complete_io(&mut line)?; }
    Ok(Web(StreamOwned::new(c, line)))
}
/// Reading gives 0 only when the other side said that this was all. If the line just ends, that is `UnexpectedEof`: somebody may have cut it.
pub struct Web<S: Read + Write>(StreamOwned<ClientConnection, S>);
impl<S: Read + Write> Read for Web<S> { fn read(&mut self, b: &mut [u8]) -> io::Result<usize> { self.0.read(b) } }
impl<S: Read + Write> Write for Web<S> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> { self.0.write(b) }
    fn flush(&mut self) -> io::Result<()> { self.0.flush() }
}
