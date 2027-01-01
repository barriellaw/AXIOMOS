//! AXIOM's cryptography (spec 49): the only place that names the libraries for it. Everything else calls these few functions, whose
//! names say what they are for, and never picks a method. For the kernel and for programs.
//!
//! Nothing here asks a clock or a device, makes a system call, or panics because of what it is given. One exception: under `web`, which
//! the kernel never has, a library asks the system for random numbers.
#![no_std]
#![forbid(unsafe_code)]
#[cfg(any(feature = "full", feature = "web"))]
extern crate alloc;
pub mod known;
#[cfg(feature = "full")]
pub mod known_secrets;
pub mod random;
#[cfg(feature = "full")]
mod secrets;
#[cfg(feature = "full")]
pub use secrets::*;
#[cfg(feature = "web")]
pub mod signed;
#[cfg(feature = "web")]
pub mod web;
use chacha20::{ChaCha20, cipher::{KeyIvInit, StreamCipher}};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

/// The SHA-256 of all parts, one after the other.
pub fn sum(parts: &[&[u8]]) -> [u8; 32] { let mut s = Sum::new(); for p in parts { s.add(p); } s.end() }
/// The same for what doesn't fit in memory at once.
pub struct Sum(Sha256);
impl Sum {
    pub fn new() -> Sum { Sum(Sha256::new()) }
    pub fn add(&mut self, part: &[u8]) { self.0.update(part) }
    pub fn end(self) -> [u8; 32] { self.0.finalize().into() }
}
impl Default for Sum { fn default() -> Sum { Sum::new() } }

/// Overwrites what was secret, so that the compiler can't leave it out.
pub fn wipe(b: &mut [u8]) { b.zeroize() }

/// Fills `out` with what ChaCha20 makes from a key and a nonce, from its first block on.
fn stream(key: &[u8; 32], nonce: &[u8; 12], out: &mut [u8]) {
    out.fill(0);
    ChaCha20::new(key.into(), nonce.into()).apply_keystream(out);
}
