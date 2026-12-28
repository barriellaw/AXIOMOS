//! The same as `known.rs` for sealing, signatures and passwords. The kernel has neither.
//!
//! The published examples of RFC 8032 contain secret keys. The whole world knows them, and nothing may ever trust them.
use super::{Cost, Purpose, Secret, known::{Check, TEXT, hex, is}, number, open, pair, password, random::{Random, Source}, records, same, seal, sign, sum, verify};
use alloc::vec::Vec;
use argon2::{Algorithm, Argon2, AssociatedData, ParamsBuilder, Version};
use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, KeyInit};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

pub const ALL: &[(&str, Check)] = &[("sealing_as_published", sealing_as_published), ("signatures_as_published", signatures_as_published), ("passwords_as_published", passwords_as_published),
    ("seals_as_others_do", seals_as_others_do), ("signs_as_others_do", signs_as_others_do), ("passwords_as_others_do", passwords_as_others_do),
    ("sealed_twice_differs", sealed_twice_differs), ("what_it_is_about_counts", what_it_is_about_counts), ("a_signature_for_one_purpose_is_wrong_for_every_other", purposes),
    ("weak_keys_are_refused", weak_keys_are_refused), ("damaged_never_opens", damaged_never_opens), ("nonsense_does_no_harm", nonsense_does_no_harm), ("without_random_numbers_nothing_is_made", without_random_numbers),
    ("impossible_costs", impossible_costs), ("same_is_the_same", same_is_the_same)];

/// RFC 8439, 2.8.2, by the library itself: `seal` uses its sister with the longer nonce.
fn sealing_as_published() -> Result<(), &'static str> {
    const KEY: [u8; 32] = hex("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f");
    const NONCE: [u8; 12] = hex("070000004041424344454647");
    const ABOUT: [u8; 12] = hex("50515253c0c1c2c3c4c5c6c7");
    const HIDDEN: [u8; 114] = hex("d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d63dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b3692ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc3ff4def08e4b7a9de576d26586cec64b6116");
    const TAG: [u8; 16] = hex("1ae10b594f09e26a7e902ecbd0600691");
    let by = ChaCha20Poly1305::new((&KEY).into());
    let make = |nonce: &[u8; 12], about: &[u8]| { let mut b = *TEXT; let tag: [u8; 16] = by.encrypt_inout_detached(nonce.into(), about, b.as_mut_slice().into()).unwrap().into(); (b, tag) };
    is(make(&NONCE, &ABOUT) == (HIDDEN, TAG), "a text")?;
    let (mut nonce, mut about) = (NONCE, ABOUT);
    nonce[3] ^= 1;
    about[11] ^= 0x80;
    is(make(&nonce, &ABOUT).0 != HIDDEN && make(&NONCE, &about) != (HIDDEN, TAG), "one bit changed")
}

/// RFC 8032, 7.1, the first three: secret key, public key, message, signature.
type Signed = ([u8; 32], [u8; 32], &'static [u8], [u8; 64]);
const SIGNED: [Signed; 3] = [
        (hex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60"), hex("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"), &hex::<0>(""), hex("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b")),
        (hex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb"), hex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c"), &hex::<1>("72"), hex("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00")),
        (hex("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7"), hex("fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025"), &hex::<2>("af82"), hex("6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a"))];
fn signatures_as_published() -> Result<(), &'static str> {
    for (secret, public, message, signature) in SIGNED {
        let key = SigningKey::from_bytes(&secret);
        is(key.verifying_key().to_bytes() == public, "a public key")?;
        is(key.sign(message).to_bytes() == signature, "a signature")?;
        let right = |s: [u8; 64], m: &[u8]| VerifyingKey::from_bytes(&public).unwrap().verify_strict(m, &Signature::from_bytes(&s)).is_ok();
        is(right(signature, message) && !right(signature, b"another"), "checking one")?;
        for bit in [0, 255, 256, 500] { let mut s = signature; s[bit / 8] ^= 1 << (bit % 8); is(!right(s, message), "one bit changed")?; }
    }
    Ok(())
}

/// RFC 9106, 5.3. It has four lanes, a secret and a text beside it, none of which `password` uses: so this asks the library itself.
fn passwords_as_published() -> Result<(), &'static str> {
    const TAG: [u8; 32] = hex("0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659");
    let make = |word: [u8; 32]| {
        let p = ParamsBuilder::new().m_cost(32).t_cost(3).p_cost(4).data(AssociatedData::new(&[4; 12]).unwrap()).output_len(32).build().unwrap();
        let mut out = [0; 32];
        Argon2::new_with_secret(&[3; 8], Algorithm::Argon2id, Version::V0x13, p).unwrap().hash_password_into(&word, &[2; 16], &mut out).unwrap();
        out
    };
    is(make([1; 32]) == TAG, "a password")?;
    let mut other = [1; 32];
    other[31] ^= 1;
    is(make(other) != TAG, "one bit changed")
}

/// draft-irtf-cfrg-xchacha-03, A.3.1, through `seal`: the numbers it asks for are the nonce of the example.
const KEY: [u8; 32] = hex("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f");
const NONCE: [u8; 24] = hex("404142434445464748494a4b4c4d4e4f5051525354555657");
const ABOUT: [u8; 12] = hex("50515253c0c1c2c3c4c5c6c7");
fn fixed(b: &mut [u8]) -> Option<()> { b.copy_from_slice(&NONCE); Some(()) }
fn seals_as_others_do() -> Result<(), &'static str> {
    const HIDDEN: [u8; 114] = hex("bd6d179d3e83d43b9576579493c0e939572a1700252bfaccbed2902c21396cbb731c7f1b0b4aa6440bf3a82f4eda7e39ae64c6708c54c216cb96b72e1213b4522f8c9ba40db5d945b11b69b982c1bb9e3f3fac2bc369488f76b2383565d3fff921f9664c97637da9768812f615c68b13b52e");
    const TAG: [u8; 16] = hex("c0875924c1c7987947deafd8780acf49");
    let s = seal(&KEY, &ABOUT, TEXT, &mut fixed).ok_or("nothing was sealed")?;
    is(s.len() == 24 + 114 + 16 && s[..24] == NONCE && s[24..138] == HIDDEN && s[138..] == TAG, "a text")?;
    is(open(&KEY, &ABOUT, &s).as_deref() == Some(&TEXT[..]), "opening it")
}

/// Made with OpenSSL 4.1.1 from the first secret key of RFC 8032 and the 39 bytes `AXSIG1`, 3, SHA-256 of `abc`:
/// `openssl pkeyutl -sign -rawin -keyform DER -inkey key.der -in message`. The number: `sha256sum` of the public key.
fn signs_as_others_do() -> Result<(), &'static str> {
    const RECORD: [u8; 79] = 
        hex("41585349473121fe31dfa154a261033bc585db964c2d89096f184ba0bbc063629eaa615af9e2525f28288bebc9332391149ec09e767f630cc9c66ba32a5d84eb9f6de025a4dffb985c228350f26d07");
    let (secret, sum) = (Secret::new(&SIGNED[0].0), sum(&[b"abc"]));
    is(secret.public() == SIGNED[0].1 && *secret.bytes() == SIGNED[0].0, "the key")?;
    is(number(&secret.public()) == RECORD[6..14], "the key's number")?;
    is(sign(&secret, Purpose::App, &sum) == RECORD, "a record")?;
    is(verify(&secret.public(), Purpose::App, &sum, &RECORD), "checking it")
}

/// Made with OpenSSL 4.1.1: `openssl kdf -keylen 32 -kdfopt pass:'correct horse battery staple' -kdfopt hexsalt:000102...0f -kdfopt lanes:1
/// -kdfopt threads:1 -kdfopt memcost:KB -kdfopt iter:ROUNDS ARGON2ID`.
const SALT: [u8; 16] = hex("000102030405060708090a0b0c0d0e0f");
const WORDS: &[u8] = b"correct horse battery staple";
fn passwords_as_others_do() -> Result<(), &'static str> {
    const SMALL: [u8; 32] = hex("92dc5d67019623868bde079275e522f4b7e8213d3414ed85cbc2ac8a41117288");
    const UNEVEN: [u8; 32] = hex("bb257268b5fc986a5b2b11f269fef51d27cbd234a60f16619cd475d2ad70ecd7");
    const LARGER: [u8; 32] = hex("590d7ddd37a1ed86417a3614be47c9f782828a38902390018d39bb6556fee029");
    is(password(WORDS, &SALT, Cost { kb: 64, rounds: 1 }) == Some(SMALL), "the smallest cost")?;
    is(password(WORDS, &SALT, Cost { kb: 1024, rounds: 3 }) == Some(LARGER), "a larger one")?;
    // The method works in fours of KB, and takes the figure itself in as well.
    is(password(WORDS, &SALT, Cost { kb: 67, rounds: 2 }) == Some(UNEVEN), "one that isn't a multiple of 4 KB")?;
    let mut salt = SALT;
    salt[15] ^= 1;
    let others = [password(WORDS, &salt, Cost { kb: 64, rounds: 1 }), password(&WORDS[1..], &SALT, Cost { kb: 64, rounds: 1 }), password(WORDS, &SALT, Cost { kb: 64, rounds: 2 }), password(WORDS, &SALT, Cost { kb: 65, rounds: 1 })];
    is(others.iter().all(|o| o.is_some_and(|o| o != SMALL)), "something changed made no difference")?;
    is(password(b"", &SALT, Cost { kb: 64, rounds: 1 }).is_some(), "an empty password")
}

/// Numbers for these checks, always the same ones.
fn numbers(seed: u8) -> impl FnMut(&mut [u8]) -> Option<()> { let mut r = Random::new(); r.mix(Source::Known, &[seed; 9]); move |b| { r.fill(0, b); Some(()) } }

fn sealed_twice_differs() -> Result<(), &'static str> {
    let mut n = numbers(1);
    let (a, b) = (seal(&KEY, b"", TEXT, &mut n).ok_or("nothing was sealed")?, seal(&KEY, b"", TEXT, &mut n).ok_or("nothing was sealed")?);
    is(a[..24] != b[..24] && a[24..] != b[24..], "the same came twice")?;
    for len in [0, 1, 63, 64, 65, 5000] {
        let text: Vec<u8> = (0..len).map(|i| i as u8).collect();
        let s = seal(&KEY, b"", &text, &mut n).ok_or("a length wasn't sealed")?;
        is(s.len() == len + 40 && open(&KEY, b"", &s) == Some(text), "a length went wrong")?;
    }
    Ok(())
}
fn what_it_is_about_counts() -> Result<(), &'static str> {
    let s = seal(&KEY, b"backup 7", TEXT, &mut numbers(2)).ok_or("nothing was sealed")?;
    is(open(&KEY, b"backup 7", &s).is_some(), "it doesn't open")?;
    for other in [&b"backup 8"[..], b"backup 7 ", b"backup ", b""] { is(open(&KEY, other, &s).is_none(), "it opened as something else")?; }
    let mut key = KEY;
    key[31] ^= 1;
    is(open(&key, b"backup 7", &s).is_none(), "it opened with another key")
}

const PURPOSES: [Purpose; 8] = [Purpose::System, Purpose::AppList, Purpose::App, Purpose::Company, Purpose::Backup, Purpose::Keys, Purpose::Latest, Purpose::Proof];
fn purposes() -> Result<(), &'static str> {
    let (mut n, sum) = (numbers(3), sum(&[b"a file"]));
    let ((one, public), (_, other)) = (pair(&mut n).ok_or("no key")?, pair(&mut n).ok_or("no key")?);
    is(public != other && one.public() == public, "two keys are one")?;
    for (i, signed) in PURPOSES.into_iter().enumerate() {
        let r = sign(&one, signed, &sum);
        is(r[14] == i as u8 + 1, "a purpose has another number")?;
        for wanted in PURPOSES {
            is(verify(&public, wanted, &sum, &r) == (wanted == signed), "it was taken for another purpose")?;
            // Whoever changes the purpose in the record hasn't changed what was signed.
            let mut lie = r;
            lie[14] = wanted as u8;
            is(verify(&public, wanted, &sum, &lie) == (wanted == signed), "the record's own word was believed")?;
        }
        is(!verify(&other, signed, &sum, &r), "another key did")?;
        // A record that names another key, made right for it.
        let mut lie = r;
        lie[6..14].copy_from_slice(&number(&other));
        is(!verify(&other, signed, &sum, &lie) && !verify(&public, signed, &sum, &lie), "another key's number did")?;
        is(!verify(&public, signed, &super::sum(&[b"a filf"]), &r), "another file did")?;
    }
    Ok(())
}
/// Signatures that whoever checks less strictly takes: with a weak key, which fits every message, with a weak first half, and with a
/// second half that is too large, so that there are two for one message.
fn weak_keys_are_refused() -> Result<(), &'static str> {
    const ONE: [u8; 32] = hex("0100000000000000000000000000000000000000000000000000000000000000");
    // The curve's base point: with it as first half and 1 as second, the weak key fits every message too.
    const BASE: [u8; 32] = hex("5866666666666666666666666666666666666666666666666666666666666666");
    // Worked out once from the first secret key of RFC 8032 and `signs_as_others_do`'s message: S = k * a, and S + L.
    const WEAK_HALF: [u8; 64] = hex("010000000000000000000000000000000000000000000000000000000000000021db83d1f5c9e1a1509dfecb7cd72a6e3317d4a405685f3ddf8258cffce34e0f");
    const TOO_LARGE: [u8; 64] = hex("3bc585db964c2d89096f184ba0bbc063629eaa615af9e2525f28288bebc933237ee8931db9d991bbe265be0e82243c99eb9f6de025a4dffb985c228350f26d17");
    let (sum, public) = (sum(&[b"abc"]), SIGNED[0].1);
    let both = |a: [u8; 32], b: [u8; 32]| { let mut s = [0; 64]; s[..32].copy_from_slice(&a); s[32..].copy_from_slice(&b); s };
    let mut said = [0; 39];
    said[..6].copy_from_slice(b"AXSIG1");
    said[6] = Purpose::App as u8;
    said[7..].copy_from_slice(&sum);
    for (key, s, careless) in [(ONE, both(ONE, [0; 32]), true), (ONE, both(BASE, ONE), true), (public, WEAK_HALF, true), (public, TOO_LARGE, false)] {
        // The library's ordinary check takes three of them: so these are examples, and only the strict check keeps them out.
        is(ed25519_dalek::Verifier::verify(&VerifyingKey::from_bytes(&key).unwrap(), &said, &Signature::from_bytes(&s)).is_ok() == careless, "this is no example")?;
        let mut r = [0; 79];
        r[..6].copy_from_slice(b"AXSIG1");
        r[6..14].copy_from_slice(&number(&key));
        r[14] = Purpose::App as u8;
        r[15..].copy_from_slice(&s);
        is(!verify(&key, Purpose::App, &sum, &r), "a weak one was taken")?;
    }
    Ok(())
}

/// Every bit of a sealed text and of a record, and every shorter length.
fn damaged_never_opens() -> Result<(), &'static str> {
    let (mut n, sum) = (numbers(4), sum(&[b"a file"]));
    let mut s = seal(&KEY, b"x", b"a short text", &mut n).ok_or("nothing was sealed")?;
    for bit in 0..s.len() * 8 { s[bit / 8] ^= 1 << (bit % 8); is(open(&KEY, b"x", &s).is_none(), "a damaged one opened")?; s[bit / 8] ^= 1 << (bit % 8); }
    for len in 0..s.len() { is(open(&KEY, b"x", &s[..len]).is_none(), "a shorter one opened")?; }
    is(open(&KEY, b"x", &s).is_some(), "the whole one doesn't open")?;
    s.push(0);
    is(open(&KEY, b"x", &s).is_none(), "a longer one opened")?;
    let (key, public) = pair(&mut n).ok_or("no key")?;
    let mut r = sign(&key, Purpose::Backup, &sum);
    for bit in 0..r.len() * 8 { r[bit / 8] ^= 1 << (bit % 8); is(!verify(&public, Purpose::Backup, &sum, &r), "a damaged record was right")?; r[bit / 8] ^= 1 << (bit % 8); }
    is(verify(&public, Purpose::Backup, &sum, &r), "the whole one is wrong")?;
    // A file of records: whole ones only, from 1 to 32.
    let many: Vec<u8> = r.iter().copied().cycle().take(79 * 33 + 1).collect();
    for len in 0..=many.len() { is(records(&many[..len]).map(|r| r.len()) == (len % 79 == 0 && (1..=32).contains(&(len / 79))).then_some(len / 79), "a file of records was read wrong")?; }
    is(records(&many[..79 * 2]).unwrap().iter().all(|one| *one == r), "a record came out changed")
}
fn nonsense_does_no_harm() -> Result<(), &'static str> {
    let (mut n, sum) = (numbers(5), sum(&[b"a file"]));
    let mut b = [0; 400];
    for i in 0..100_000usize {
        n(&mut b);
        let len = b[0] as usize + b[1] as usize / 2;
        is(open(&KEY, &b[2..10], &b[..len]).is_none(), "nonsense opened")?;
        if let Some(all) = records(&b[..len / 79 * 79]) { for r in all { is(!verify(&KEY, Purpose::App, &sum, r), "nonsense was signed")?; } }
        // Looks right up to the signature, with a public key that is nonsense too.
        if i % 50 == 0 {
            let public: [u8; 32] = b[100..132].try_into().unwrap();
            let mut r: [u8; 79] = b[200..279].try_into().unwrap();
            r[..6].copy_from_slice(b"AXSIG1");
            r[6..14].copy_from_slice(&number(&public));
            r[14] = Purpose::App as u8;
            is(!verify(&public, Purpose::App, &sum, &r), "nonsense was signed")?;
        }
    }
    Ok(())
}
fn without_random_numbers() -> Result<(), &'static str> {
    is(seal(&KEY, b"", TEXT, &mut |_| None).is_none(), "it sealed without random numbers")?;
    is(pair(&mut |_| None).is_none(), "it made a key without random numbers")?;
    // One that says yes and fills nothing.
    is(seal(&KEY, b"", TEXT, &mut |_| Some(())).is_none() && pair(&mut |_| Some(())).is_none(), "it took zeros for random numbers")
}
fn impossible_costs() -> Result<(), &'static str> {
    const MOST: u32 = 4 << 20;
    for (kb, rounds) in [(0, 1), (63, 1), (64, 0), (64, 65), (MOST + 1, 1), (u32::MAX, 1), (MOST, 2), (MOST / 2 + 1, 2), (MOST / 64 + 1, 64), (u32::MAX, u32::MAX), (1 << 31, 2), (0, 0)] {
        is(password(WORDS, &SALT, Cost { kb, rounds }).is_none(), "an impossible cost was taken")?;
    }
    is(password(WORDS, &SALT, Cost { kb: 64, rounds: 64 }).is_some(), "64 rounds weren't taken")
}
fn same_is_the_same() -> Result<(), &'static str> {
    is(same(&KEY, &KEY), "one isn't like itself")?;
    for bit in 0..256 { let mut other = KEY; other[bit / 8] ^= 1 << (bit % 8); is(!same(&KEY, &other) && !same(&other, &KEY), "two that differ are the same")?; }
    Ok(())
}
