//! Sealing, signatures and passwords. The kernel doesn't have them: the feature `full` switches them on.
//!
//! Whatever needs random numbers is handed a function that fills bytes, and makes nothing when that says `None` or leaves only zeros. In the kernel
//! that is `random::for_keys`, never `random::fill`, which also answers before there are enough; in a program `getrandom` without flags.
use super::sum;
use alloc::vec::Vec;
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::{AeadInOut, KeyInit, XChaCha20Poly1305};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

type Fill<'a> = &'a mut dyn FnMut(&mut [u8]) -> Option<()>;
const NONCE: usize = 24;
const TAG: usize = 16;

/// Hides `text` so that only this key opens it: nonce, hidden text, tag. `about` isn't kept, and has to be the same when opening: what
/// the sealed thing is for. `None`: no random numbers, or no memory.
pub fn seal(key: &[u8; 32], about: &[u8], text: &[u8], random: Fill) -> Option<Vec<u8>> {
    let (mut out, mut nonce) = (Vec::new(), [0; NONCE]);
    out.try_reserve_exact(text.len().checked_add(NONCE + TAG)?).ok()?;
    random(&mut nonce)?;
    if nonce == [0; NONCE] { return None; }
    out.extend_from_slice(&nonce);
    out.extend_from_slice(text);
    let tag = XChaCha20Poly1305::new(key.into()).encrypt_inout_detached((&nonce).into(), about, (&mut out[NONCE..]).into());
    // Longer than the method allows, 256 GB: the text in there isn't hidden yet.
    let Ok(tag) = tag else { out.zeroize(); return None };
    out.extend_from_slice(&tag);
    Some(out)
}
/// What was sealed, if nobody changed a bit of it and key and `about` are right. Never says which of them was wrong. `None` also means that there
/// was no memory for it: look before calling something large damaged. Whoever gets a key or a password out of it gives it to `wipe` afterwards.
pub fn open(key: &[u8; 32], about: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let (nonce, rest) = sealed.split_first_chunk::<NONCE>()?;
    let (hidden, tag) = rest.split_last_chunk::<TAG>()?;
    let mut out = Vec::new();
    out.try_reserve_exact(hidden.len()).ok()?;
    out.extend_from_slice(hidden);
    XChaCha20Poly1305::new(key.into()).decrypt_inout_detached(nonce.into(), about, out.as_mut_slice().into(), tag.into()).ok()?;
    Some(out)
}

/// What a signature is for. One for one purpose is wrong for every other.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Purpose { System = 1, AppList, App, /** Rules for a company. */ Company, Backup, /** A list of keys (82). */ Keys, /** Which version is the newest (53). */ Latest, /** That a key works (82). */ Proof }
/// The secret half of a key. It is wiped when it is let go.
pub struct Secret(SigningKey);
impl Secret {
    pub fn new(b: &[u8; 32]) -> Secret { Secret(SigningKey::from_bytes(b)) }
    /// To keep it somewhere. Never log or print this.
    pub fn bytes(&self) -> &[u8; 32] { self.0.as_bytes() }
    pub fn public(&self) -> [u8; 32] { self.0.verifying_key().to_bytes() }
}
/// A new key: its secret half and its public one.
pub fn pair(random: Fill) -> Option<(Secret, [u8; 32])> {
    let mut b = [0; 32];
    let came = random(&mut b).filter(|_| b != [0; 32]);
    let secret = Secret::new(&b);
    b.zeroize();
    came?;
    let public = secret.public();
    Some((secret, public))
}
/// What names a key in a record.
pub fn number(public: &[u8; 32]) -> [u8; 8] { let mut n = [0; 8]; n.copy_from_slice(&sum(&[public])[..8]); n }

/// A record in a `.axsig` file: `MARK`, the key's number, the purpose, the signature.
pub const RECORD: usize = 79;
const MARK: &[u8; 6] = b"AXSIG1";
const MOST: usize = 32;
/// What is signed: never the file alone, so that no signature made for something else fits.
fn signed(what: Purpose, sum: &[u8; 32]) -> [u8; 39] { let mut m = [0; 39]; m[..6].copy_from_slice(MARK); m[6] = what as u8; m[7..].copy_from_slice(sum); m }
/// Signs the SHA-256 of something.
pub fn sign(secret: &Secret, what: Purpose, sum: &[u8; 32]) -> [u8; RECORD] {
    let mut r = [0; RECORD];
    r[..6].copy_from_slice(MARK);
    r[6..14].copy_from_slice(&number(&secret.public()));
    r[14] = what as u8;
    r[15..].copy_from_slice(&secret.0.sign(&signed(what, sum)).to_bytes());
    r
}
/// Whether this key signed this sum for `what`, which the caller knows: the record's own word for it is never believed. Who trusts the
/// key, and how many must have signed, is for the caller to say (82).
pub fn verify(public: &[u8; 32], what: Purpose, sum: &[u8; 32], record: &[u8; RECORD]) -> bool {
    let Some(s) = record.last_chunk::<64>() else { return false };
    if record[..6] != *MARK || record[6..14] != number(public) || record[14] != what as u8 { return false; }
    // The strict way: with a weak key one signature would fit many messages.
    VerifyingKey::from_bytes(public).is_ok_and(|k| k.verify_strict(&signed(what, sum), &Signature::from_bytes(s)).is_ok())
}
/// The records in a `.axsig` file: 1 to 32 whole ones, or it is refused as a whole. The same key may be in it more than once, even the same
/// record: whoever wants several signatures counts keys, not records.
pub fn records(axsig: &[u8]) -> Option<&[[u8; RECORD]]> { let (all, rest) = axsig.as_chunks(); (rest.is_empty() && (1..=MOST).contains(&all.len())).then_some(all) }

/// What one try at a password costs: memory, and how often all of it is gone through.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cost { pub kb: u32, pub rounds: u32 }
/// Makes a key from a password, slowly on purpose. `None`: a cost that isn't allowed. The cost may come from a damaged or
/// hostile disk (52), so memory times rounds has a limit too. **Look first whether `kb` is free:** AXIOM, like Linux, only notices that there
/// isn't enough when a program uses it, and then closes the program. In the kernel ask `mem::tight`: it stops when memory runs out.
///
/// `None` is never a wrong password: that shows when the key opens nothing. Give the key to `wipe` when it isn't needed any more. What is stored to check a
/// password against must never be a key as well: whoever needs both uses two salts.
pub fn password(text: &[u8], salt: &[u8; 16], cost: Cost) -> Option<[u8; 32]> {
    const MOST_KB: u32 = 4 << 20;
    if !(64..=MOST_KB).contains(&cost.kb) || !(1..=64).contains(&cost.rounds) || cost.kb as u64 * cost.rounds as u64 > MOST_KB as u64 { return None; }
    let how = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(cost.kb, cost.rounds, 1, Some(32)).ok()?);
    // Our own memory, not the library's: that gives it back as it is, and its last piece is enough to work out the key.
    let (mut out, mut work) = ([0; 32], Vec::new());
    work.try_reserve_exact(cost.kb as usize).ok()?;
    work.resize(cost.kb as usize, Block::new());
    let made = how.hash_password_into_with_memory(text, salt, &mut out, work.as_mut_slice());
    work.iter_mut().for_each(Block::zeroize);
    made.ok()?;
    Some(out)
}
/// Whether two sums or keys are alike. It takes equally long either way, so that nobody can find one byte by byte.
pub fn same(a: &[u8; 32], b: &[u8; 32]) -> bool { a.ct_eq(b).into() }
