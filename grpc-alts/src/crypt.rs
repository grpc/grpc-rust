/*
 *
 * Copyright 2026 gRPC authors.
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to
 * deal in the Software without restriction, including without limitation the
 * rights to use, copy, modify, merge, publish, distribute, sublicense, and/or
 * sell copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 * FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS
 * IN THE SOFTWARE.
 *
 */

//! The `ALTSRP_GCM_AES128_REKEY` record protocol crypter.
//!
//! Each direction of a connection uses AES-128-GCM with a 96-bit little-endian
//! counter as the nonce. The AES key is re-derived (via HKDF-expand with
//! HMAC-SHA256) every 2^16 records from a 32-byte KDF key and bytes 2..8 of the
//! counter, and the nonce is XORed with a 12-byte mask. The most significant
//! bit of the counter distinguishes server-to-client records from
//! client-to-server records so the two directions never share a nonce.

use aws_lc_rs::aead;
use aws_lc_rs::hmac;

/// Length of the AES-GCM authentication tag appended to every record.
const TAG_LEN: usize = 16;
/// Length of the AEAD nonce and the record counter.
const NONCE_LEN: usize = 12;
/// Length of the HKDF key used to derive the AES-GCM keys.
const KDF_KEY_LEN: usize = 32;
/// Length of the key material the handshake must produce.
pub const KEY_LEN: usize = KDF_KEY_LEN + NONCE_LEN;
/// The AES-GCM key is derived from `counter[KDF_COUNTER_OFFSET..][..KDF_COUNTER_LEN]`,
/// i.e., the key changes every 2^16 records.
const KDF_COUNTER_OFFSET: usize = 2;
const KDF_COUNTER_LEN: usize = 6;
/// The counter is considered to have overflowed after 2^64 records.
const COUNTER_OVERFLOW_LEN: usize = 8;
/// Length of the AES-128 key.
const AES_KEY_LEN: usize = 16;

/// The direction a [`Crypter`] protects records for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    ClientToServer,
    ServerToClient,
}

/// A 96-bit little-endian record counter.
#[derive(Clone)]
struct Counter {
    value: [u8; NONCE_LEN],
    invalid: bool,
}

impl Counter {
    fn new(direction: Direction) -> Self {
        let mut value = [0; NONCE_LEN];
        if direction == Direction::ServerToClient {
            value[NONCE_LEN - 1] = 0x80;
        }
        Self {
            value,
            invalid: false,
        }
    }

    /// Returns the current value and advances the counter.
    fn next(&mut self) -> Result<[u8; NONCE_LEN], CryptError> {
        if self.invalid {
            return Err(CryptError::CounterOverflow);
        }
        let current = self.value;
        let mut i = 0;
        while i < COUNTER_OVERFLOW_LEN {
            self.value[i] = self.value[i].wrapping_add(1);
            if self.value[i] != 0 {
                break;
            }
            i += 1;
        }
        if i == COUNTER_OVERFLOW_LEN {
            // The current value is still usable, but no further values are.
            self.invalid = true;
        }
        Ok(current)
    }
}

/// Errors produced while protecting or unprotecting records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptError {
    /// The record counter overflowed; the connection may no longer be used.
    CounterOverflow,
    /// The record failed authentication.
    AuthenticationFailure,
    /// The ciphertext is too short to contain a tag.
    TooShort,
}

impl std::fmt::Display for CryptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CryptError::CounterOverflow => write!(f, "ALTS record counter overflowed"),
            CryptError::AuthenticationFailure => write!(f, "ALTS record failed authentication"),
            CryptError::TooShort => write!(f, "ALTS record too short"),
        }
    }
}

impl std::error::Error for CryptError {}

/// AES-128-GCM with nonce-based rekeying, as used by `ALTSRP_GCM_AES128_REKEY`.
///
/// The AES key is `HKDF-expand(kdf_key, nonce[2..8])[..16]` and the AEAD nonce
/// is `nonce ^ nonce_mask`.
struct RekeyingAead {
    kdf_key: hmac::Key,
    nonce_mask: [u8; NONCE_LEN],
    kdf_counter: [u8; KDF_COUNTER_LEN],
    aead: Option<aead::LessSafeKey>,
}

impl RekeyingAead {
    fn new(key: &[u8; KEY_LEN]) -> Self {
        let mut nonce_mask = [0; NONCE_LEN];
        nonce_mask.copy_from_slice(&key[KDF_KEY_LEN..]);
        Self {
            kdf_key: hmac::Key::new(hmac::HMAC_SHA256, &key[..KDF_KEY_LEN]),
            nonce_mask,
            kdf_counter: [0; KDF_COUNTER_LEN],
            aead: None,
        }
    }

    /// Prepares for an operation with `nonce`, returning the AEAD key and the
    /// masked nonce to use.
    fn prepare(&mut self, nonce: &[u8; NONCE_LEN]) -> (&aead::LessSafeKey, aead::Nonce) {
        let kdf_counter = &nonce[KDF_COUNTER_OFFSET..KDF_COUNTER_OFFSET + KDF_COUNTER_LEN];
        if self.aead.is_none() || self.kdf_counter != kdf_counter {
            self.kdf_counter.copy_from_slice(kdf_counter);
            // HKDF-expand for a single output block: HMAC(prk, info || 0x01).
            let mut ctx = hmac::Context::with_key(&self.kdf_key);
            ctx.update(kdf_counter);
            ctx.update(&[0x01]);
            let tag = ctx.sign();
            let unbound = aead::UnboundKey::new(&aead::AES_128_GCM, &tag.as_ref()[..AES_KEY_LEN])
                .expect("AES-128 key has the correct length");
            self.aead = Some(aead::LessSafeKey::new(unbound));
        }
        let mut masked = [0; NONCE_LEN];
        for (i, b) in masked.iter_mut().enumerate() {
            *b = nonce[i] ^ self.nonce_mask[i];
        }
        (
            self.aead.as_ref().unwrap(),
            aead::Nonce::assume_unique_for_key(masked),
        )
    }

    /// Encrypts `in_out` in place and returns the tag.
    fn seal(&mut self, nonce: &[u8; NONCE_LEN], aad: &[u8], in_out: &mut [u8]) -> [u8; TAG_LEN] {
        let (key, nonce) = self.prepare(nonce);
        let tag = key
            .seal_in_place_separate_tag(nonce, aead::Aad::from(aad), in_out)
            .expect("AES-GCM input is within size limits");
        let mut out = [0; TAG_LEN];
        out.copy_from_slice(tag.as_ref());
        out
    }

    /// Decrypts `in_out` (ciphertext followed by tag) in place and returns the
    /// length of the plaintext at the start of `in_out`.
    fn open(
        &mut self,
        nonce: &[u8; NONCE_LEN],
        aad: &[u8],
        in_out: &mut [u8],
    ) -> Result<usize, CryptError> {
        if in_out.len() < TAG_LEN {
            return Err(CryptError::TooShort);
        }
        let (key, nonce) = self.prepare(nonce);
        key.open_in_place(nonce, aead::Aad::from(aad), in_out)
            .map(|plaintext| plaintext.len())
            .map_err(|_| CryptError::AuthenticationFailure)
    }
}

/// Protects the records sent in one direction of an ALTS connection.
pub struct Crypter {
    aead: RekeyingAead,
    counter: Counter,
}

impl Crypter {
    /// Creates a crypter for records flowing in `direction`.
    pub fn new(key: &[u8; KEY_LEN], direction: Direction) -> Self {
        Self {
            aead: RekeyingAead::new(key),
            counter: Counter::new(direction),
        }
    }

    /// Returns the number of overhead bytes added when encrypting a record.
    pub fn overhead(&self) -> usize {
        TAG_LEN
    }

    /// Encrypts `in_out[..plaintext_len]` in place, writing the protected
    /// record (ciphertext and authentication tag) into `in_out`.
    ///
    /// # Panics
    ///
    /// Panics if `in_out.len() != plaintext_len + self.overhead()`.
    pub fn encrypt(&mut self, in_out: &mut [u8], plaintext_len: usize) -> Result<(), CryptError> {
        let total = plaintext_len
            .checked_add(TAG_LEN)
            .expect("plaintext_len overflow");
        assert_eq!(in_out.len(), total);
        let nonce = self.counter.next()?;
        let (data, tag_out) = in_out.split_at_mut(plaintext_len);
        let tag = self.aead.seal(&nonce, &[], data);
        tag_out.copy_from_slice(&tag);
        Ok(())
    }

    /// Decrypts `in_out`, which contains the protected record, in place.
    /// Returns the length of the plaintext at the start of `in_out`.
    pub fn decrypt(&mut self, in_out: &mut [u8]) -> Result<usize, CryptError> {
        let nonce = self.counter.next()?;
        self.aead.open(&nonce, &[], in_out)
    }

    #[cfg(test)]
    pub fn set_counter_before_overflow(&mut self) {
        self.counter.value[..COUNTER_OVERFLOW_LEN].fill(0xff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(s: &str) -> Vec<u8> {
        assert!(s.len() % 2 == 0);
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    struct TestVector {
        comment: &'static str,
        key: &'static str,
        nonce: &'static str,
        aad: &'static str,
        plaintext: &'static str,
        ciphertext: &'static str,
    }

    // The NIST-derived vectors also used by grpc-java's AesGcmHkdfAeadCrypterTest,
    // originally from:
    //   https://web.archive.org/web/20150324012526/http://csrc.nist.gov/groups/ST/toolkit/BCM/documents/proposedmodes/gcm/gcm-revised-spec.pdf
    //
    // Key expanded by setting
    // expandedKey = (key||(key ^ {0x01, .., 0x01})||key ^ {0x02,..,0x02}))[0:44].
    const TEST_VECTORS: &[TestVector] = &[
        TestVector {
            comment: "Derived from NIST test vector 1",
            key: "0000000000000000000000000000000001010101010101010101010101010101020202020202020202020202",
            nonce: "000000000000000000000000",
            aad: "",
            plaintext: "",
            ciphertext: "85e873e002f6ebdc4060954eb8675508",
        },
        TestVector {
            comment: "Derived from NIST test vector 2",
            key: "0000000000000000000000000000000001010101010101010101010101010101020202020202020202020202",
            nonce: "000000000000000000000000",
            aad: "",
            plaintext: "00000000000000000000000000000000",
            ciphertext: "51e9a8cb23ca2512c8256afff8e72d681aca19a1148ac115e83df4888cc00d11",
        },
        TestVector {
            comment: "Derived from NIST test vector 3",
            key: "feffe9928665731c6d6a8f9467308308fffee8938764721d6c6b8e9566318209fcfdeb908467711e6f688d96",
            nonce: "cafebabefacedbaddecaf888",
            aad: "",
            plaintext: "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b391aafd255",
            ciphertext: "1018ed5a1402a86516d6576d70b2ffccca261b94df88b58f53b64dfba435d18b2f6e3b7869f9353d4ac8cf09afb1663daa7b4017e6fc2c177c0c087c0df1162129952213cee1bc6e9c8495dd705e1f3d",
        },
        TestVector {
            comment: "Derived from NIST test vector 4",
            key: "feffe9928665731c6d6a8f9467308308fffee8938764721d6c6b8e9566318209fcfdeb908467711e6f688d96",
            nonce: "cafebabefacedbaddecaf888",
            aad: "feedfacedeadbeeffeedfacedeadbeefabaddad2",
            plaintext: "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
            ciphertext: "1018ed5a1402a86516d6576d70b2ffccca261b94df88b58f53b64dfba435d18b2f6e3b7869f9353d4ac8cf09afb1663daa7b4017e6fc2c177c0c087c4764565d077e9124001ddb27fc0848c5",
        },
        TestVector {
            comment: "Derived from adapted NIST test vector 4 for KDF counter boundary (flip nonce bit 15)",
            key: "feffe9928665731c6d6a8f9467308308fffee8938764721d6c6b8e9566318209fcfdeb908467711e6f688d96",
            nonce: "ca7ebabefacedbaddecaf888",
            aad: "feedfacedeadbeeffeedfacedeadbeefabaddad2",
            plaintext: "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
            ciphertext: "e650d3c0fb879327f2d03287fa93cd07342b136215adbca00c3bd5099ec41832b1d18e0423ed26bb12c6cd09debb29230a94c0cee15903656f85edb6fc509b1b28216382172ecbcc31e1e9b1",
        },
        TestVector {
            comment: "Derived from adapted NIST test vector 4 for KDF counter boundary (flip nonce bit 16)",
            key: "feffe9928665731c6d6a8f9467308308fffee8938764721d6c6b8e9566318209fcfdeb908467711e6f688d96",
            nonce: "cafebbbefacedbaddecaf888",
            aad: "feedfacedeadbeeffeedfacedeadbeefabaddad2",
            plaintext: "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
            ciphertext: "c0121e6c954d0767f96630c33450999791b2da2ad05c4190169ccad9ac86ff1c721e3d82f2ad22ab463bab4a0754b7dd68ca4de7ea2531b625eda01f89312b2ab957d5c7f8568dd95fcdcd1f",
        },
        TestVector {
            comment: "Derived from adapted NIST test vector 4 for KDF counter boundary (flip nonce bit 63)",
            key: "feffe9928665731c6d6a8f9467308308fffee8938764721d6c6b8e9566318209fcfdeb908467711e6f688d96",
            nonce: "cafebabefacedb2ddecaf888",
            aad: "feedfacedeadbeeffeedfacedeadbeefabaddad2",
            plaintext: "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
            ciphertext: "8af37ea5684a4d81d4fd817261fd9743099e7e6a025eaacf8e54b124fb5743149e05cb89f4a49467fe2e5e5965f29a19f99416b0016b54585d12553783ba59e9f782e82e097c336bf7989f08",
        },
        TestVector {
            comment: "Derived from adapted NIST test vector 4 for KDF counter boundary (flip nonce bit 64)",
            key: "feffe9928665731c6d6a8f9467308308fffee8938764721d6c6b8e9566318209fcfdeb908467711e6f688d96",
            nonce: "cafebabefacedbaddfcaf888",
            aad: "feedfacedeadbeeffeedfacedeadbeefabaddad2",
            plaintext: "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39",
            ciphertext: "fbd528448d0346bfa878634864d407a35a039de9db2f1feb8e965b3ae9356ce6289441d77f8f0df294891f37ea438b223e3bf2bdc53d4c5a74fb680bb312a8dec6f7252cbcd7f5799750ad78",
        },
    ];

    fn key_from(hex: &str) -> [u8; KEY_LEN] {
        unhex(hex).try_into().unwrap()
    }

    #[test]
    fn rekeying_aead_test_vectors_encrypt() {
        for v in TEST_VECTORS {
            let mut aead = RekeyingAead::new(&key_from(v.key));
            let nonce: [u8; NONCE_LEN] = unhex(v.nonce).try_into().unwrap();
            let mut buf = unhex(v.plaintext);
            let tag = aead.seal(&nonce, &unhex(v.aad), &mut buf);
            buf.extend_from_slice(&tag);
            assert_eq!(buf, unhex(v.ciphertext), "{}", v.comment);
        }
    }

    #[test]
    fn rekeying_aead_test_vectors_decrypt() {
        for v in TEST_VECTORS {
            let mut aead = RekeyingAead::new(&key_from(v.key));
            let nonce: [u8; NONCE_LEN] = unhex(v.nonce).try_into().unwrap();
            let mut buf = unhex(v.ciphertext);
            let len = aead.open(&nonce, &unhex(v.aad), &mut buf).unwrap();
            assert_eq!(&buf[..len], &unhex(v.plaintext)[..], "{}", v.comment);
        }
    }

    #[test]
    fn rekeying_aead_reuses_and_rederives_keys() {
        // Run all vectors through a single instance so the cached key is both
        // reused and re-derived as the KDF counter changes.
        let mut aeads: Vec<(String, RekeyingAead)> = Vec::new();
        for v in TEST_VECTORS {
            let aead = match aeads.iter_mut().find(|(k, _)| k == v.key) {
                Some((_, aead)) => aead,
                None => {
                    aeads.push((v.key.to_string(), RekeyingAead::new(&key_from(v.key))));
                    &mut aeads.last_mut().unwrap().1
                }
            };
            let nonce: [u8; NONCE_LEN] = unhex(v.nonce).try_into().unwrap();
            let mut buf = unhex(v.plaintext);
            let tag = aead.seal(&nonce, &unhex(v.aad), &mut buf);
            buf.extend_from_slice(&tag);
            assert_eq!(buf, unhex(v.ciphertext), "{}", v.comment);
        }
    }

    #[test]
    fn rekeying_aead_rejects_tampering() {
        let v = &TEST_VECTORS[3];
        let mut aead = RekeyingAead::new(&key_from(v.key));
        let nonce: [u8; NONCE_LEN] = unhex(v.nonce).try_into().unwrap();
        let mut buf = unhex(v.ciphertext);
        buf[0] ^= 1;
        assert_eq!(
            aead.open(&nonce, &unhex(v.aad), &mut buf),
            Err(CryptError::AuthenticationFailure)
        );
        let mut short = vec![0; TAG_LEN - 1];
        assert_eq!(
            aead.open(&nonce, &[], &mut short),
            Err(CryptError::TooShort)
        );
    }

    #[test]
    fn counter_initial_values() {
        let mut c = Counter::new(Direction::ClientToServer);
        assert_eq!(c.next().unwrap(), [0; 12]);
        assert_eq!(c.next().unwrap(), [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

        let mut s = Counter::new(Direction::ServerToClient);
        assert_eq!(s.next().unwrap(), [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80]);
        assert_eq!(s.next().unwrap(), [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x80]);
    }

    #[test]
    fn counter_carries() {
        let mut c = Counter::new(Direction::ClientToServer);
        c.value[0] = 0xff;
        c.value[1] = 0xff;
        c.next().unwrap();
        assert_eq!(c.value, [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn counter_overflow() {
        let mut c = Counter::new(Direction::ServerToClient);
        c.value[..COUNTER_OVERFLOW_LEN].fill(0xff);
        // The last value is still usable.
        assert_eq!(
            c.next().unwrap(),
            [
                0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0x80
            ]
        );
        assert_eq!(c.next(), Err(CryptError::CounterOverflow));
        assert_eq!(c.next(), Err(CryptError::CounterOverflow));
    }

    #[test]
    fn crypter_roundtrip() {
        let key = [7u8; KEY_LEN];
        let mut client_out = Crypter::new(&key, Direction::ClientToServer);
        let mut server_in = Crypter::new(&key, Direction::ClientToServer);
        let mut server_out = Crypter::new(&key, Direction::ServerToClient);
        let mut client_in = Crypter::new(&key, Direction::ServerToClient);

        for i in 0..3u8 {
            let msg = vec![i; 100 + i as usize];

            let mut buf = msg.clone();
            buf.resize(msg.len() + client_out.overhead(), 0);
            client_out.encrypt(&mut buf, msg.len()).unwrap();
            let len = server_in.decrypt(&mut buf).unwrap();
            assert_eq!(&buf[..len], &msg[..]);

            let mut buf = msg.clone();
            buf.resize(msg.len() + server_out.overhead(), 0);
            server_out.encrypt(&mut buf, msg.len()).unwrap();
            let len = client_in.decrypt(&mut buf).unwrap();
            assert_eq!(&buf[..len], &msg[..]);
        }
    }

    #[test]
    fn crypter_rejects_wrong_direction() {
        let key = [7u8; KEY_LEN];
        let mut client_out = Crypter::new(&key, Direction::ClientToServer);
        let mut client_in = Crypter::new(&key, Direction::ServerToClient);
        let mut buf = b"hello".to_vec();
        let plaintext_len = buf.len();
        buf.resize(plaintext_len + client_out.overhead(), 0);
        client_out.encrypt(&mut buf, plaintext_len).unwrap();
        // A reflected record must not be accepted.
        assert_eq!(
            client_in.decrypt(&mut buf),
            Err(CryptError::AuthenticationFailure)
        );
    }
}
