//! End-to-end crypto of the Plumed remote microphone (hybrid ECDH P-384 +
//! ML-KEM-1024, HKDF-SHA256, AES-256-GCM), byte-compatible with the phone page
//! (`PhoneMic_server/server/static/crypto.js`).
//! Keep `PhoneMic_server/protocol_details.md` in sync with any change here.
//!
//! - The hello proof is `HKDF(salt, ECDH x || QR pairing secret, info =
//!   "hello-proof" || desktop pub || phone pub || SHA-256(phone ML-KEM key))`:
//!   only a phone that read the QR code can compute it (the relay never sees
//!   the URL fragment), and it commits to the phone's ML-KEM key, so the relay
//!   can neither pose as a phone nor swap that key.
//! - The desktop encapsulates to that key and sends the ciphertext in clear.
//! - Each direction then has its own chain, bound to the whole handshake:
//!   `chain_0 = HKDF(salt, ECDH x || ML-KEM secret || pairing secret, info =
//!   direction || SHA-256(desktop pub || phone pub || ML-KEM key || ciphertext))`
//!   `chain_{n+1} = HKDF(chain_n, "<salt>|<direction>|chain|<n>")` and
//!   `key_n = HKDF(chain_n, "<salt>|<direction>|<n>")`, with the
//!   directions `phone-to-desktop` and `desktop-to-phone`. A packet can never
//!   be reflected back to its sender, and the keys stay secret as long as
//!   either P-384 or ML-KEM-1024 holds.
//! - The epoch moves forward every `REKEY_INTERVAL` (see `SessionKeys`), so a
//!   key read later (memory, the phone's IndexedDB) does not reopen older audio.
//!
//! The JS side duplicates this on purpose (a browser cannot run Rust). Both are
//! pinned by `PhoneMic_server/protocol/test-vectors.json`, generated with
//! Node `crypto` and the page's own ML-KEM: if either side changes, these
//! tests must fail.

use super::protocol::BOUND_LIFETIME;
use aws_lc_rs::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use aws_lc_rs::agreement::{agree, PrivateKey, UnparsedPublicKey, ECDH_P384};
use aws_lc_rs::kem::{EncapsulationKey, ML_KEM_1024};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use aws_lc_rs::{digest, hkdf};
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use plumed_relay_protocol::{Role, HKDF_SALT};
use std::time::{Duration, Instant};

const PHONE_TO_DESKTOP: &str = "phone-to-desktop";
const DESKTOP_TO_PHONE: &str = "desktop-to-phone";
const HELLO_PROOF: &[u8] = b"hello-proof";
/// Random bytes of the pairing secret carried by the QR code.
pub const PAIRING_SECRET_LEN: usize = 32;
/// Uncompressed P-384 point: `0x04 || x(48) || y(48)`.
const PUBLIC_KEY_LEN: usize = 97;
/// ML-KEM-1024 encapsulation key, sent by the phone in its hello.
const KEM_KEY_LEN: usize = 1568;
const EPOCH_LEN: usize = 4;
const IV_LEN: usize = 12;
const TAG_LEN: usize = 16;
/// The sender moves to the next epoch on the first packet it seals once its
/// epoch is this old. Mirrored by `REKEY_INTERVAL_MS` in crypto.js.
pub const REKEY_INTERVAL: Duration = Duration::from_secs(5 * 60);
/// Epochs a packet may be ahead of the last one accepted (144): the sender
/// advances at most once per `REKEY_INTERVAL`, so a bound phone never gets
/// further, and a forged epoch costs at most this many HKDF steps.
const MAX_EPOCH_AHEAD: u32 = (BOUND_LIFETIME.as_secs() / REKEY_INTERVAL.as_secs()) as u32;
/// Hex characters shown for the pairing fingerprint (64 bits).
const FINGERPRINT_HEX: usize = 16;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CryptoError {
    #[error("invalid peer public key")]
    BadPublicKey,
    #[error("invalid ML-KEM key")]
    BadKemKey,
    #[error("key agreement failed")]
    Agreement,
    #[error("audio packet failed authentication")]
    Decrypt,
    #[error("encryption failed")]
    Seal,
}

/// Our ECDH key for one pairing, consumed by `agree`.
pub struct KeyPair {
    private: PrivateKey,
    public: Vec<u8>,
}

impl KeyPair {
    pub fn generate() -> Result<Self, CryptoError> {
        let private = PrivateKey::generate(&ECDH_P384).map_err(|_| CryptoError::Agreement)?;
        Self::from_private(private)
    }

    /// A fixed key, for the test vectors.
    #[cfg(test)]
    pub(crate) fn from_scalar(scalar: &[u8]) -> Self {
        Self::from_private(PrivateKey::from_private_key(&ECDH_P384, scalar).unwrap()).unwrap()
    }

    fn from_private(private: PrivateKey) -> Result<Self, CryptoError> {
        let public = private
            .compute_public_key()
            .map_err(|_| CryptoError::Agreement)?
            .as_ref()
            .to_vec();
        Ok(Self { private, public })
    }

    pub fn public_raw(&self) -> &[u8] {
        &self.public
    }

    /// The 97-byte point in standard base64 (132 characters), as in hellos.
    pub fn public_b64(&self) -> String {
        B64.encode(&self.public)
    }

    /// The point in base64url without padding (130 characters), for the QR link.
    pub fn public_b64url(&self) -> String {
        B64URL.encode(&self.public)
    }

    /// ECDH with the peer's raw point (through `decode_public_key`, or read
    /// from the QR code), seen from `us`. Fails when the point is not on the curve.
    pub fn agree(
        self,
        peer_raw: &[u8],
        pairing_secret: &[u8],
        us: Role,
    ) -> Result<Agreed, CryptoError> {
        let peer = UnparsedPublicKey::new(&ECDH_P384, peer_raw);
        let shared_x = agree(&self.private, peer, CryptoError::Agreement, |x| {
            Ok(x.to_vec())
        })?;
        let (desktop, phone) = match us {
            Role::Desktop => (self.public, peer_raw.to_vec()),
            Role::Phone => (peer_raw.to_vec(), self.public),
        };
        Ok(Agreed {
            shared_x,
            secret: pairing_secret.to_vec(),
            desktop,
            phone,
            us,
        })
    }
}

/// Both ends after ECDH, before the ML-KEM exchange completes.
pub struct Agreed {
    /// ECDH x coordinate, 48 bytes.
    shared_x: Vec<u8>,
    secret: Vec<u8>,
    desktop: Vec<u8>,
    phone: Vec<u8>,
    us: Role,
}

impl Agreed {
    /// What the hello must carry: proves the QR secret and commits to the
    /// phone's ML-KEM key `kem_key`.
    pub fn hello_proof(&self, kem_key: &[u8]) -> HelloProof {
        let ikm = [self.shared_x.as_slice(), &self.secret].concat();
        HelloProof(hkdf32(
            HKDF_SALT.as_bytes(),
            &ikm,
            &[HELLO_PROOF, &self.desktop, &self.phone, &sha256(&[kem_key])],
        ))
    }

    /// The session keys once both ends know the phone's `kem_key`, the
    /// desktop's `ciphertext` and the ML-KEM shared secret.
    pub fn session_keys(
        &self,
        kem_key: &[u8],
        ciphertext: &[u8],
        kem_secret: &[u8],
    ) -> Result<SessionKeys, CryptoError> {
        let transcript = sha256(&[&self.desktop, &self.phone, kem_key, ciphertext]);
        let ikm = [self.shared_x.as_slice(), kem_secret, &self.secret].concat();
        let chain = |direction: &'static str| {
            let first = hkdf32(
                HKDF_SALT.as_bytes(),
                &ikm,
                &[direction.as_bytes(), &transcript],
            );
            Chain::new(direction, 0, first)
        };
        let (send, recv) = match self.us {
            Role::Desktop => (DESKTOP_TO_PHONE, PHONE_TO_DESKTOP),
            Role::Phone => (PHONE_TO_DESKTOP, DESKTOP_TO_PHONE),
        };
        Ok(SessionKeys {
            send: chain(send)?,
            since: Instant::now(),
            recv: chain(recv)?,
        })
    }
}

/// What the hello must carry (base64url in its `proof` field).
pub struct HelloProof([u8; 32]);

impl HelloProof {
    /// As the phone sends it (the page computes it in JS).
    #[cfg(test)]
    pub fn b64url(&self) -> String {
        B64URL.encode(self.0)
    }

    /// Constant-time comparison with the `proof` of a hello.
    pub fn matches(&self, claimed_b64url: &str) -> bool {
        match B64URL.decode(claimed_b64url) {
            Ok(claimed) if claimed.len() == self.0.len() => {
                claimed
                    .iter()
                    .zip(self.0)
                    .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                    == 0
            }
            _ => false,
        }
    }
}

/// The desktop's half of ML-KEM-1024: encapsulates to the phone's key and
/// returns `(ciphertext, shared secret)`. Refuses a key of the wrong length or
/// whose coefficients are not reduced modulo q (FIPS 203 input check).
pub fn encapsulate(kem_key: &[u8]) -> Result<(Vec<u8>, Vec<u8>), CryptoError> {
    let key = EncapsulationKey::new(&ML_KEM_1024, kem_key).map_err(|_| CryptoError::BadKemKey)?;
    let (ciphertext, secret) = key.encapsulate().map_err(|_| CryptoError::BadKemKey)?;
    Ok((ciphertext.as_ref().to_vec(), secret.as_ref().to_vec()))
}

/// A fresh random pairing secret for a QR code.
pub fn pairing_secret() -> Result<[u8; PAIRING_SECRET_LEN], CryptoError> {
    let mut secret = [0u8; PAIRING_SECRET_LEN];
    SystemRandom::new()
        .fill(&mut secret)
        .map_err(|_| CryptoError::Agreement)?;
    Ok(secret)
}

/// Standard base64 of exactly `len` bytes. The text length is checked
/// first, so a hostile hello never gets decoded beyond it.
fn decode_exact(b64: &str, len: usize) -> Option<Vec<u8>> {
    match b64.len() == len.div_ceil(3) * 4 {
        true => B64.decode(b64).ok().filter(|raw| raw.len() == len),
        false => None,
    }
}

/// Mirrors `importPublicKey`: 132 base64 characters, 97 bytes, 0x04 prefix.
/// Curve membership is checked later by aws-lc during the agreement.
pub fn decode_public_key(b64: &str) -> Result<Vec<u8>, CryptoError> {
    match decode_exact(b64, PUBLIC_KEY_LEN) {
        Some(raw) if raw[0] == 0x04 => Ok(raw),
        _ => Err(CryptoError::BadPublicKey),
    }
}

/// The phone's ML-KEM-1024 key from its hello: 2092 base64 characters, 1568
/// bytes. Its coefficients are checked by `encapsulate`.
pub fn decode_kem_key(b64: &str) -> Result<Vec<u8>, CryptoError> {
    decode_exact(b64, KEM_KEY_LEN).ok_or(CryptoError::BadKemKey)
}

/// HKDF-SHA256 to 32 bytes.
fn hkdf32(salt: &[u8], ikm: &[u8], info: &[&[u8]]) -> [u8; 32] {
    let mut out = [0u8; 32];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt)
        .extract(ikm)
        .expand(info, &AES_256_GCM)
        .and_then(|okm| okm.fill(&mut out))
        .expect("32 bytes is a valid HKDF-SHA256 output length");
    out
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut ctx = digest::Context::new(&digest::SHA256);
    for part in parts {
        ctx.update(part);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(ctx.finish().as_ref());
    out
}

/// `chain_{n+1} = HKDF(salt = empty, chain_n, info = "<salt>|<direction>|chain|<n>")`.
fn next_chain(direction: &str, chain: &[u8], epoch: u32) -> [u8; 32] {
    let info = format!("{HKDF_SALT}|{direction}|chain|{epoch}");
    hkdf32(&[], chain, &[info.as_bytes()])
}

/// `key_n = HKDF(salt = empty, chain_n, info = "<salt>|<direction>|<n>")`.
fn epoch_key(direction: &str, chain: &[u8], epoch: u32) -> [u8; 32] {
    let info = format!("{HKDF_SALT}|{direction}|{epoch}");
    hkdf32(&[], chain, &[info.as_bytes()])
}

/// One direction at one epoch. Moving forward leaves `chain_n` and `key_n`
/// behind: whoever later reads the current chain cannot go back to them.
pub struct Chain {
    direction: &'static str,
    epoch: u32,
    chain: [u8; 32],
    key: SessionKey,
}

impl Chain {
    fn new(direction: &'static str, epoch: u32, chain: [u8; 32]) -> Result<Self, CryptoError> {
        let key = SessionKey::new(&epoch_key(direction, &chain, epoch), epoch)?;
        Ok(Self {
            direction,
            epoch,
            chain,
            key,
        })
    }

    /// The same direction at `epoch`, not before ours.
    fn forward_to(&self, epoch: u32) -> Result<Self, CryptoError> {
        let chain =
            (self.epoch..epoch).fold(self.chain, |chain, n| next_chain(self.direction, &chain, n));
        Self::new(self.direction, epoch, chain)
    }
}

/// A packet that authenticated, and the epoch it moves the receiver to
/// (`None`: the current one) once it is accepted in order.
pub struct Opened {
    pub plain: Vec<u8>,
    pub ahead: Option<Chain>,
}

/// The two directions of a session: one chain to seal, one to open.
///
/// No message announces a rekey. The sender moves to the next epoch on the
/// first packet it seals once its epoch is `REKEY_INTERVAL` old (one step at
/// most per packet); resent packets keep their ciphertext. Sequence numbers
/// and epochs thus grow together, so the receiver drops any epoch older than
/// the one of the last packet it accepted in order, and derives at most
/// `MAX_EPOCH_AHEAD` epochs ahead of it.
pub struct SessionKeys {
    send: Chain,
    /// When `send` reached its epoch.
    since: Instant,
    recv: Chain,
}

impl SessionKeys {
    /// `epoch(4) || IV(12) || ciphertext || tag(16)` for the peer, with a random IV.
    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        self.seal_at(plain, Instant::now())
    }

    pub(crate) fn seal_at(&mut self, plain: &[u8], now: Instant) -> Result<Vec<u8>, CryptoError> {
        if now.saturating_duration_since(self.since) >= REKEY_INTERVAL {
            let epoch = self.send.epoch.checked_add(1).ok_or(CryptoError::Seal)?;
            self.send = self.send.forward_to(epoch)?;
            self.since = now;
        }
        self.send.key.seal(plain)
    }

    /// Opens a packet of the peer sealed at our receiving epoch or up to
    /// `MAX_EPOCH_AHEAD` later. Changes nothing: see `accept`.
    pub fn open(&self, packet: &[u8]) -> Result<Opened, CryptoError> {
        let (epoch, _, _) = split_packet(packet).ok_or(CryptoError::Decrypt)?;
        let epoch = u32::from_be_bytes(epoch);
        match epoch.checked_sub(self.recv.epoch) {
            Some(0) => Ok(Opened {
                plain: self.recv.key.decrypt(packet)?,
                ahead: None,
            }),
            Some(ahead) if ahead <= MAX_EPOCH_AHEAD => {
                let at = self.recv.forward_to(epoch)?;
                Ok(Opened {
                    plain: at.key.decrypt(packet)?,
                    ahead: Some(at),
                })
            }
            // Older than the last packet accepted, or too far ahead
            _ => Err(CryptoError::Decrypt),
        }
    }

    /// The packet `open` returned this for was accepted in order: older
    /// epochs no longer open.
    pub fn accept(&mut self, ahead: Option<Chain>) {
        if let Some(at) = ahead.filter(|at| at.epoch > self.recv.epoch) {
            self.recv = at;
        }
    }
}

/// One AES-256-GCM key and the epoch it belongs to.
struct SessionKey {
    key: LessSafeKey,
    epoch: u32,
}

impl SessionKey {
    fn new(key: &[u8], epoch: u32) -> Result<Self, CryptoError> {
        let unbound = UnboundKey::new(&AES_256_GCM, key).map_err(|_| CryptoError::Agreement)?;
        Ok(Self {
            key: LessSafeKey::new(unbound),
            epoch,
        })
    }

    /// Decrypts `epoch(4) || IV(12) || ciphertext || tag(16)`, the epoch
    /// bytes being the AAD.
    fn decrypt(&self, packet: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let (epoch, iv, sealed) = split_packet(packet).ok_or(CryptoError::Decrypt)?;
        if u32::from_be_bytes(epoch) != self.epoch {
            return Err(CryptoError::Decrypt);
        }
        let nonce = Nonce::try_assume_unique_for_key(iv).map_err(|_| CryptoError::Decrypt)?;
        let mut buf = sealed.to_vec();
        let plain_len = self
            .key
            .open_in_place(nonce, Aad::from(epoch), &mut buf)
            .map_err(|_| CryptoError::Decrypt)?
            .len();
        buf.truncate(plain_len);
        Ok(buf)
    }

    /// `epoch(4) || IV(12) || ciphertext || tag(16)` with a random IV.
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let mut iv = [0u8; IV_LEN];
        SystemRandom::new()
            .fill(&mut iv)
            .map_err(|_| CryptoError::Seal)?;
        let epoch = self.epoch.to_be_bytes();
        let mut buf = plain.to_vec();
        self.key
            .seal_in_place_append_tag(Nonce::assume_unique_for_key(iv), Aad::from(epoch), &mut buf)
            .map_err(|_| CryptoError::Seal)?;
        Ok([epoch.as_slice(), &iv, &buf].concat())
    }
}

/// `(epoch, IV, ciphertext || tag)`, or `None` when too short to be a packet.
fn split_packet(packet: &[u8]) -> Option<([u8; EPOCH_LEN], &[u8], &[u8])> {
    if packet.len() < EPOCH_LEN + IV_LEN + TAG_LEN {
        return None;
    }
    let (epoch, rest) = packet.split_at(EPOCH_LEN);
    let (iv, sealed) = rest.split_at(IV_LEN);
    Some((epoch.try_into().ok()?, iv, sealed))
}

/// `SHA-256(desktop || phone)`, first 16 uppercase hex, grouped by 4: `524C-F8E8-D5A4-2D82`.
pub fn pair_fingerprint(desktop_raw: &[u8], phone_raw: &[u8]) -> String {
    let hex: String = sha256(&[desktop_raw, phone_raw])
        .iter()
        .take(FINGERPRINT_HEX / 2)
        .map(|b| format!("{:02X}", b))
        .collect();
    hex.as_bytes()
        .chunks(4)
        .map(|c| std::str::from_utf8(c).expect("hex is ascii"))
        .collect::<Vec<_>>()
        .join("-")
}

/// The phone's half of ML-KEM-1024, for the fake phones of the tests.
#[cfg(test)]
pub(crate) struct KemKeyPair {
    dk: aws_lc_rs::kem::DecapsulationKey,
    pub(crate) ek: Vec<u8>,
}

#[cfg(test)]
impl KemKeyPair {
    pub(crate) fn generate() -> Self {
        let dk = aws_lc_rs::kem::DecapsulationKey::generate(&ML_KEM_1024).unwrap();
        let ek = dk.encapsulation_key().unwrap().key_bytes().unwrap();
        let ek = ek.as_ref().to_vec();
        Self { dk, ek }
    }

    pub(crate) fn ek_b64(&self) -> String {
        B64.encode(&self.ek)
    }

    pub(crate) fn decapsulate(&self, ciphertext: &[u8]) -> Vec<u8> {
        let ct = aws_lc_rs::kem::Ciphertext::from(ciphertext);
        self.dk.decapsulate(ct).unwrap().as_ref().to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vectors() -> serde_json::Value {
        serde_json::from_str(include_str!(
            "../../../PhoneMic_server/protocol/test-vectors.json"
        ))
        .unwrap()
    }

    fn unhex(s: &serde_json::Value) -> Vec<u8> {
        let s = s.as_str().unwrap();
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A desktop and a phone that went through the whole handshake, with
    /// their keys and hello proofs.
    fn session() -> ((SessionKeys, HelloProof), (SessionKeys, HelloProof)) {
        let (a, b) = (KeyPair::generate().unwrap(), KeyPair::generate().unwrap());
        let (a_pub, b_pub) = (a.public_raw().to_vec(), b.public_raw().to_vec());
        let secret = pairing_secret().unwrap();
        let kem = KemKeyPair::generate();
        let desktop = a.agree(&b_pub, &secret, Role::Desktop).unwrap();
        let phone = b.agree(&a_pub, &secret, Role::Phone).unwrap();
        let (ct, ss) = encapsulate(&kem.ek).unwrap();
        let phone_ss = kem.decapsulate(&ct);
        assert_eq!(ss, phone_ss);
        (
            (
                desktop.session_keys(&kem.ek, &ct, &ss).unwrap(),
                desktop.hello_proof(&kem.ek),
            ),
            (
                phone.session_keys(&kem.ek, &ct, &phone_ss).unwrap(),
                phone.hello_proof(&kem.ek),
            ),
        )
    }

    #[test]
    fn the_handshake_matches_the_shared_vector() {
        let v = &vectors()["crypto"];
        assert_eq!(v["hkdf_salt"].as_str().unwrap(), HKDF_SALT);
        let desktop = KeyPair::from_scalar(&unhex(&v["desktop_scalar"]));
        let phone = KeyPair::from_scalar(&unhex(&v["phone_scalar"]));
        assert_eq!(desktop.public_b64(), v["desktop_public"].as_str().unwrap());
        assert_eq!(phone.public_b64(), v["phone_public"].as_str().unwrap());
        let phone_raw = decode_public_key(&phone.public_b64()).unwrap();
        let desktop_raw = desktop.public_raw().to_vec();
        let secret = unhex(&v["pairing_secret"]);
        let agreed = desktop.agree(&phone_raw, &secret, Role::Desktop).unwrap();
        assert_eq!(hex(&agreed.shared_x), v["shared_x"].as_str().unwrap());
        let (ek, ct, ss) = (
            unhex(&v["kem_ek"]),
            unhex(&v["kem_ct"]),
            unhex(&v["kem_ss"]),
        );
        assert_eq!(
            hex(&agreed.hello_proof(&ek).0),
            v["hello_proof"].as_str().unwrap()
        );
        let transcript = sha256(&[&desktop_raw, &phone_raw, &ek, &ct]);
        assert_eq!(hex(&transcript), v["transcript"].as_str().unwrap());
        let ikm = [agreed.shared_x.as_slice(), &ss, &secret].concat();
        for direction in [PHONE_TO_DESKTOP, DESKTOP_TO_PHONE] {
            let expected = &v[direction.replace('-', "_")];
            let mut chain = hkdf32(
                HKDF_SALT.as_bytes(),
                &ikm,
                &[direction.as_bytes(), &transcript],
            );
            for n in 0..3 {
                let (want_chain, want_key) = (&expected["chains"][n], &expected["keys"][n]);
                assert_eq!(hex(&chain), want_chain.as_str().unwrap());
                let key = epoch_key(direction, &chain, n as u32);
                assert_eq!(hex(&key), want_key.as_str().unwrap());
                chain = next_chain(direction, &chain, n as u32);
            }
        }
        assert_eq!(
            pair_fingerprint(&desktop_raw, &phone_raw),
            v["fingerprint"].as_str().unwrap()
        );
    }

    /// aws-lc accepts the key the page's ML-KEM (noble) generated, and
    /// decapsulates what noble encapsulated to it.
    #[test]
    fn aws_lc_agrees_with_the_noble_vector() {
        let v = &vectors()["crypto"];
        assert!(encapsulate(&unhex(&v["kem_ek"])).is_ok());
        let dk = aws_lc_rs::kem::DecapsulationKey::new(&ML_KEM_1024, &unhex(&v["kem_dk"])).unwrap();
        let ct = unhex(&v["kem_ct"]);
        let ss = dk
            .decapsulate(aws_lc_rs::kem::Ciphertext::from(ct.as_slice()))
            .unwrap();
        assert_eq!(hex(ss.as_ref()), v["kem_ss"].as_str().unwrap());
    }

    #[test]
    fn opens_the_reference_packet() {
        let v = &vectors()["crypto"];
        let epoch = v["packet_epoch"].as_u64().unwrap() as u32;
        let keys = &v["phone_to_desktop"]["keys"];
        let key = |n: u32| SessionKey::new(&unhex(&keys[n as usize]), n).unwrap();
        let packet = unhex(&v["packet"]);
        assert_eq!(
            hex(&key(epoch).decrypt(&packet).unwrap()),
            v["packet_inner"].as_str().unwrap()
        );
        // The epoch is authenticated: relabelled, the packet does not open
        let mut relabelled = packet.clone();
        relabelled[EPOCH_LEN - 1] ^= 3;
        let other = SessionKey::new(&unhex(&keys[epoch as usize]), epoch ^ 3).unwrap();
        assert_eq!(other.decrypt(&relabelled), Err(CryptoError::Decrypt));
        assert_eq!(key(epoch - 1).decrypt(&packet), Err(CryptoError::Decrypt));
        let mut tampered = packet.clone();
        *tampered.last_mut().unwrap() ^= 1;
        assert_eq!(key(epoch).decrypt(&tampered), Err(CryptoError::Decrypt));
        let short = EPOCH_LEN + IV_LEN + TAG_LEN - 1;
        assert_eq!(
            key(epoch).decrypt(&packet[..short]),
            Err(CryptoError::Decrypt)
        );
    }

    #[test]
    fn both_sides_derive_the_same_keys() {
        let ((mut desktop, desktop_proof), (mut phone, phone_proof)) = session();
        assert!(desktop_proof.matches(&phone_proof.b64url()));
        assert!(!desktop_proof.matches("short"));
        assert!(!desktop_proof.matches(&B64URL.encode([0u8; 32])));
        let (p1, p2) = (phone.seal(b"hello").unwrap(), phone.seal(b"hello").unwrap());
        assert_eq!(p1[..EPOCH_LEN], [0, 0, 0, 0]);
        assert_ne!(p1[EPOCH_LEN..][..IV_LEN], p2[EPOCH_LEN..][..IV_LEN]);
        assert_eq!(desktop.open(&p1).unwrap().plain, b"hello");
        let back = desktop.seal(b"bound").unwrap();
        assert_eq!(phone.open(&back).unwrap().plain, b"bound");
        // Reflected to its sender, a packet does not open
        assert_eq!(phone.open(&p1).err(), Some(CryptoError::Decrypt));
        assert_eq!(desktop.open(&back).err(), Some(CryptoError::Decrypt));
    }

    /// Opens `packet` and accepts it, as an in-order delivery does.
    fn deliver(keys: &mut SessionKeys, packet: &[u8]) -> Result<Vec<u8>, CryptoError> {
        let Opened { plain, ahead } = keys.open(packet)?;
        keys.accept(ahead);
        Ok(plain)
    }

    fn epoch_of(packet: &[u8]) -> u32 {
        u32::from_be_bytes(packet[..EPOCH_LEN].try_into().unwrap())
    }

    #[test]
    fn the_sender_rekeys_once_per_interval_at_most() {
        let ((mut desktop, _), (mut phone, _)) = session();
        let t0 = phone.since;
        let at = |mins: u64| t0 + Duration::from_secs(mins * 60);
        let mut seal = |mins| phone.seal_at(b"x", at(mins)).unwrap();
        let packets = [
            seal(0),
            seal(4),
            seal(5),
            seal(9),
            seal(10),
            seal(60),
            seal(61),
        ];
        let epochs: Vec<u32> = packets.iter().map(|p| epoch_of(p)).collect();
        // Long silence: one step only, then the interval counts from there
        assert_eq!(epochs, [0, 0, 1, 1, 2, 3, 3]);
        for packet in &packets {
            assert_eq!(deliver(&mut desktop, packet).unwrap(), b"x");
        }
    }

    #[test]
    fn the_receiver_drops_older_epochs_and_caps_the_lookahead() {
        let ((mut desktop, _), (mut phone, _)) = session();
        let t0 = phone.since;
        let e0 = phone.seal_at(b"0", t0).unwrap();
        let e1 = phone.seal_at(b"1", t0 + REKEY_INTERVAL).unwrap();
        // Opening ahead changes nothing until the packet is accepted
        assert!(desktop.open(&e1).unwrap().ahead.is_some());
        assert_eq!(desktop.recv.epoch, 0);
        assert_eq!(deliver(&mut desktop, &e0).unwrap(), b"0");
        assert_eq!(deliver(&mut desktop, &e1).unwrap(), b"1");
        assert_eq!(desktop.recv.epoch, 1);
        // Epoch 0 is gone for good
        assert_eq!(desktop.open(&e0).err(), Some(CryptoError::Decrypt));
        // A packet MAX_EPOCH_AHEAD epochs ahead opens, one more does not
        let far = |ahead: u32| {
            phone
                .send
                .forward_to(1 + ahead)
                .unwrap()
                .key
                .seal(b"far")
                .unwrap()
        };
        assert_eq!(desktop.open(&far(MAX_EPOCH_AHEAD)).unwrap().plain, b"far");
        assert_eq!(
            desktop.open(&far(MAX_EPOCH_AHEAD + 1)).err(),
            Some(CryptoError::Decrypt)
        );
        // A forged packet in a later epoch does not move the receiver
        let mut forged = far(2);
        *forged.last_mut().unwrap() ^= 1;
        assert!(desktop.open(&forged).is_err());
        assert_eq!(desktop.recv.epoch, 1);
    }

    #[test]
    fn the_receiver_opens_the_reference_packet_two_epochs_ahead() {
        let v = &vectors()["crypto"];
        let desktop = KeyPair::from_scalar(&unhex(&v["desktop_scalar"]));
        let phone_raw = decode_public_key(v["phone_public"].as_str().unwrap()).unwrap();
        let agreed = desktop
            .agree(&phone_raw, &unhex(&v["pairing_secret"]), Role::Desktop)
            .unwrap();
        let (ek, ct, ss) = (
            unhex(&v["kem_ek"]),
            unhex(&v["kem_ct"]),
            unhex(&v["kem_ss"]),
        );
        let mut keys = agreed.session_keys(&ek, &ct, &ss).unwrap();
        let packet = unhex(&v["packet"]);
        let plain = deliver(&mut keys, &packet).unwrap();
        assert_eq!(hex(&plain), v["packet_inner"].as_str().unwrap());
        assert_eq!(keys.recv.epoch, v["packet_epoch"].as_u64().unwrap() as u32);
    }

    #[test]
    fn the_proof_commits_to_the_kem_key() {
        let (a, b) = (KeyPair::generate().unwrap(), KeyPair::generate().unwrap());
        let b_pub = b.public_raw().to_vec();
        let agreed = a.agree(&b_pub, &[1; 32], Role::Desktop).unwrap();
        let (ours, swapped) = (KemKeyPair::generate(), KemKeyPair::generate());
        let proof = agreed.hello_proof(&ours.ek);
        assert!(!proof.matches(&agreed.hello_proof(&swapped.ek).b64url()));
    }

    #[test]
    fn another_secret_or_ciphertext_gives_other_keys() {
        let kem = KemKeyPair::generate();
        let (ct, ss) = encapsulate(&kem.ek).unwrap();
        let (forged_ct, forged_ss) = encapsulate(&kem.ek).unwrap();
        let pair = |desktop_secret: [u8; 32]| {
            let (a, b) = (KeyPair::generate().unwrap(), KeyPair::generate().unwrap());
            let (a_pub, b_pub) = (a.public_raw().to_vec(), b.public_raw().to_vec());
            (
                a.agree(&b_pub, &desktop_secret, Role::Desktop).unwrap(),
                b.agree(&a_pub, &[2; 32], Role::Phone).unwrap(),
            )
        };
        // Another pairing secret: the proof and the keys differ
        let (desktop, phone) = pair([1; 32]);
        let proof = desktop.hello_proof(&kem.ek);
        assert!(!proof.matches(&phone.hello_proof(&kem.ek).b64url()));
        let mut phone_keys = phone.session_keys(&kem.ek, &ct, &ss).unwrap();
        let packet = phone_keys.seal(b"hello").unwrap();
        let keys = desktop.session_keys(&kem.ek, &ct, &ss).unwrap();
        assert_eq!(keys.open(&packet).err(), Some(CryptoError::Decrypt));
        // Same secret, but the relay swapped the ciphertext: other keys too
        let (desktop, phone) = pair([2; 32]);
        let phone_keys = phone.session_keys(&kem.ek, &forged_ct, &forged_ss);
        let packet = phone_keys.unwrap().seal(b"hello").unwrap();
        let keys = desktop.session_keys(&kem.ek, &ct, &ss).unwrap();
        assert_eq!(keys.open(&packet).err(), Some(CryptoError::Decrypt));
    }

    #[test]
    fn malformed_public_keys_are_refused() {
        let kp = KeyPair::generate().unwrap();
        assert_eq!(kp.public_b64().len(), 132);
        assert_eq!(kp.public_b64url().len(), 130);
        assert_eq!(B64URL.decode(kp.public_b64url()).unwrap(), kp.public_raw());
        assert!(decode_public_key(&kp.public_b64()).is_ok());
        for bad in [
            "A".repeat(132),
            "A".repeat(5000),
            String::new(),
            format!("{}=", kp.public_b64()),
            B64.encode([4u8; 96]),
            B64.encode([2u8; 97]),
            // A P-256 point, as in the previous protocol
            B64.encode([4u8; 65]),
        ] {
            assert_eq!(decode_public_key(&bad), Err(CryptoError::BadPublicKey));
        }
        // Right shape, not on the curve
        let off_curve = [[4u8].as_slice(), &[1u8; 96]].concat();
        assert!(decode_public_key(&B64.encode(&off_curve)).is_ok());
        assert_eq!(
            kp.agree(&off_curve, &[0; 32], Role::Desktop).err(),
            Some(CryptoError::Agreement)
        );
    }

    #[test]
    fn malformed_kem_keys_are_refused() {
        let kem = KemKeyPair::generate();
        assert_eq!(kem.ek_b64().len(), 2092);
        assert_eq!(decode_kem_key(&kem.ek_b64()).unwrap(), kem.ek);
        for bad in [
            B64.encode(&kem.ek[1..]),
            B64.encode([kem.ek.as_slice(), &[0]].concat()),
            "!".repeat(2092),
            "A".repeat(100_000),
        ] {
            assert_eq!(decode_kem_key(&bad), Err(CryptoError::BadKemKey));
        }
        assert_eq!(encapsulate(&kem.ek[1..]), Err(CryptoError::BadKemKey));
        // First 12-bit coefficient 0xfff, not reduced modulo q = 3329
        let mut unreduced = kem.ek.clone();
        unreduced[0] = 0xff;
        unreduced[1] |= 0x0f;
        assert_eq!(encapsulate(&unreduced), Err(CryptoError::BadKemKey));
        let (ct, ss) = encapsulate(&kem.ek).unwrap();
        assert_eq!((ct.len(), ss.len()), (1568, 32));
        assert_eq!(kem.decapsulate(&ct), ss);
    }
}
