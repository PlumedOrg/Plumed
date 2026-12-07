//! Desktop side of the Plumed remote-mic protocol, without I/O.
//! Keep `PhoneMic_server/protocol_details.md` in sync with any change here.
//!
//! The QR code carries the public key of `pending` and a random pairing secret.
//! A phone that scanned it posts
//! `{"type":"hello","key":<phone pub>,"to":<that key>,"inbox":<tag>,"proof":<p>,"ek":<ML-KEM-1024 key>}`,
//! where the proof is derived from the ECDH secret and the pairing secret and
//! commits to the ML-KEM key (see `crypto`): only a phone that read the QR code
//! can compute it, so no code has to be compared. A hello with a valid proof
//! becomes the `candidate`, and the desktop user still confirms with a click.
//! The desktop encapsulates to the phone's ML-KEM key; the session keys mix
//! the ECDH secret, the ML-KEM secret and the pairing secret. The confirmed
//! phone gets the ciphertext in clear (`{"type":"kem","to":<phone pub>,"ct":<ct>}`)
//! then an encrypted `BOUND` (a refused one the ciphertext then an encrypted
//! `DENIED`, a replaced one `REPLACED`). From then on every frame is
//! `epoch || IV || AES-GCM(seq || op || payload)`, the epoch authenticated.
//! Every answer goes to the inbox the phone named in its hello.
//!
//! Two relay rooms: the lobby, whose phone secret is in the QR code, and a
//! private room per bound phone. `BOUND` carries `<room>.<phone secret>` of the
//! private room and the phone moves there, so whoever photographed the QR code
//! can at most crowd the lobby (its 8 phone inboxes), never the bound phone.
//! [`Via`] tells the session which room each answer goes through.
//!
//! Each hello consumes the pending key (`KeyPair::agree` takes it by value), so a
//! new one is generated and the QR code changes: the old code answers `stale`.
//! Scanning the new code while a phone is active replaces it after confirmation.
//!
//! Sequence numbers must be contiguous: a packet after a gap (lost when a poll
//! answer died on the way, or withheld by the relay) is ignored, and `ACK`
//! (every `ACK_EVERY` packets, at END, and at the first packet after a gap)
//! tells the phone the last one received in order so it resends the rest.
//! A recording is thus never transcribed with a hole in it (a dropped "pas"
//! flips the meaning of a sentence). Only a START may jump over a gap: it
//! drops any unfinished recording, so the phone can always start afresh
//! (after a reload its sequence numbers jump ahead, see the phone's store).

use super::crypto::{
    decode_kem_key, decode_public_key, encapsulate, pair_fingerprint, pairing_secret, CryptoError,
    KeyPair, Opened, SessionKeys, PAIRING_SECRET_LEN,
};
use super::incoming::Incoming;
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use plumed_relay_protocol::{op, open_inner, seal_inner, valid_inbox_tag, Frame, Role, MAX_FRAME};
use serde::Deserialize;
use std::time::{Duration, Instant};

const MAX_TEXT_FRAME: usize = 4096;
/// In-order packets between two `ACK`s.
const ACK_EVERY: u64 = 16;
/// A phone not confirmed within this delay is refused: an unattended desktop
/// must not keep a stranger's pairing request one click away.
pub const CANDIDATE_TTL: Duration = Duration::from_secs(60);
/// A bound phone is dropped after this long, so a lost or stolen phone keeps
/// its access (a resumed session survives reloads, see the phone page) one
/// working day at most. Cited on the website PhoneMic page, keep it in sync.
pub const BOUND_LIFETIME: Duration = Duration::from_secs(12 * 3600);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum PhoneMessage {
    Hello {
        key: String,
        to: String,
        inbox: String,
        proof: String,
        ek: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    /// A phone said hello with a valid proof: ask the user to accept it (the
    /// fingerprint only identifies it, so a click binds the phone it was shown for).
    Fingerprint(String),
    /// A complete recording, mono pcm-s16 at `sample_rate`.
    Recording { pcm: Vec<i16>, sample_rate: u32 },
    /// The user's click bound a new phone.
    Paired,
}

/// The room an answer goes through.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Via {
    /// The room of the QR code: phones that are not bound yet.
    Lobby,
    /// The private room of the bound phone.
    Private,
}

/// A frame for the phone inbox tagged `inbox` of the room `via`.
#[derive(Debug, PartialEq)]
pub struct Outgoing {
    pub via: Via,
    pub inbox: String,
    pub frame: Frame,
}

/// What one input produced: frames to post to the relay, and maybe an event.
#[derive(Debug, Default, PartialEq)]
pub struct Step {
    pub send: Vec<Outgoing>,
    pub event: Option<Event>,
}

impl Step {
    fn send(inbox: &str, frame: Frame) -> Self {
        Self {
            send: vec![Outgoing {
                via: Via::Lobby,
                inbox: inbox.to_string(),
                frame,
            }],
            event: None,
        }
    }
}

struct Candidate {
    peer: Peer,
    fingerprint: String,
    since: Instant,
}

/// A phone we share keys with.
struct Peer {
    key: SessionKeys,
    inbox: String,
    /// Lobby until bound, then its private room.
    via: Via,
    seq_in: u64,
    seq_out: u64,
    /// The last packet was ignored for a gap and `ACK` already said so.
    gap_acked: bool,
    recording: Option<Incoming>,
    /// When bound, and the `BOUND` payload (its private room), resent as is.
    bound: Option<(Instant, Vec<u8>)>,
    /// The cleartext `kem` message carrying our ML-KEM ciphertext, sent
    /// before `BOUND` and `DENIED`: the phone needs it to derive the keys.
    kem: String,
}

impl Peer {
    fn new(key: SessionKeys, inbox: String, kem: String) -> Self {
        Self {
            key,
            inbox,
            kem,
            via: Via::Lobby,
            seq_in: 0,
            seq_out: 0,
            gap_acked: false,
            recording: None,
            bound: None,
        }
    }

    fn seal_via(&mut self, via: Via, op: u8, payload: &[u8]) -> Result<Outgoing, CryptoError> {
        self.seq_out += 1;
        let packet = self.key.seal(&seal_inner(self.seq_out, op, payload))?;
        Ok(Outgoing {
            via,
            inbox: self.inbox.clone(),
            frame: Frame::Binary(packet),
        })
    }

    fn seal(&mut self, op: u8, payload: &[u8]) -> Result<Outgoing, CryptoError> {
        self.seal_via(self.via, op, payload)
    }

    fn seal_ack(&mut self) -> Result<Outgoing, CryptoError> {
        let seq_in = self.seq_in.to_be_bytes();
        self.seal(op::ACK, &seq_in)
    }

    /// The `kem` message, always through the lobby: only a phone not bound yet needs it.
    fn kem_frame(&self) -> Outgoing {
        Outgoing {
            via: Via::Lobby,
            inbox: self.inbox.clone(),
            frame: Frame::Text(self.kem.clone()),
        }
    }

    /// `kem` then `BOUND`, through the lobby: the phone only learns its
    /// private room by reading it. Empty when not bound.
    fn seal_bound(&mut self) -> Result<Vec<Outgoing>, CryptoError> {
        let Some((_, payload)) = self.bound.clone() else {
            return Ok(vec![]);
        };
        let bound = self.seal_via(Via::Lobby, op::BOUND, &payload)?;
        Ok(vec![self.kem_frame(), bound])
    }

    /// `kem` then `DENIED`, so the refused phone can read why.
    fn seal_denied(&mut self) -> Result<Vec<Outgoing>, CryptoError> {
        let denied = self.seal(op::DENIED, &[])?;
        Ok(vec![self.kem_frame(), denied])
    }
}

pub struct Pairing {
    pending: KeyPair,
    /// Secret of the QR code, rotated together with `pending`.
    secret: [u8; PAIRING_SECRET_LEN],
    candidate: Option<Candidate>,
    active: Option<Peer>,
}

/// Unencrypted answer to a hello on an old QR code (no key to seal it with).
/// `to` names the key it answers: the phone ignores it otherwise.
fn stale(inbox: &str, phone_b64: &str) -> Step {
    let text = serde_json::json!({ "type": "stale", "to": phone_b64 }).to_string();
    Step::send(inbox, Frame::Text(text))
}

impl Pairing {
    pub fn new() -> Result<Self, CryptoError> {
        Ok(Self {
            pending: KeyPair::generate()?,
            secret: pairing_secret()?,
            candidate: None,
            active: None,
        })
    }

    /// End of the QR link fragment: `<desktop public key>.<pairing secret>`,
    /// both base64url.
    pub fn link_key(&self) -> String {
        format!(
            "{}.{}",
            self.pending.public_b64url(),
            B64URL.encode(self.secret)
        )
    }

    pub fn is_bound(&self) -> bool {
        self.active.is_some()
    }

    pub fn awaits_confirmation(&self) -> bool {
        self.candidate.is_some()
    }

    /// Errors only when the system cannot generate keys or randomness.
    pub fn on_frame(&mut self, frame: Frame) -> Result<Step, CryptoError> {
        match frame {
            Frame::Text(text) => self.on_text(&text),
            Frame::Binary(packet) => self.on_binary(&packet),
        }
    }

    fn on_text(&mut self, text: &str) -> Result<Step, CryptoError> {
        if text.len() > MAX_TEXT_FRAME {
            return Ok(Step::default());
        }
        match serde_json::from_str(text) {
            Ok(PhoneMessage::Hello {
                key,
                to,
                inbox,
                proof,
                ek,
            }) if valid_inbox_tag(&inbox) => self.on_hello(key, &to, inbox, &proof, &ek),
            Ok(PhoneMessage::Hello { .. }) => Ok(Step::default()),
            Ok(PhoneMessage::Other) | Err(_) => Ok(Step::default()),
        }
    }

    fn on_hello(
        &mut self,
        phone_b64: String,
        to: &str,
        inbox: String,
        proof: &str,
        ek_b64: &str,
    ) -> Result<Step, CryptoError> {
        let Ok(phone_raw) = decode_public_key(&phone_b64) else {
            return Ok(Step::default());
        };
        if to != self.pending.public_b64() {
            return Ok(stale(&inbox, &phone_b64));
        }
        let Ok(ek) = decode_kem_key(ek_b64) else {
            return Ok(Step::default());
        };
        let ours = std::mem::replace(&mut self.pending, KeyPair::generate()?);
        let secret = std::mem::replace(&mut self.secret, pairing_secret()?);
        let fingerprint = pair_fingerprint(ours.public_raw(), &phone_raw);
        // Not on the curve, or without the QR code's secret (the relay or
        // anyone who only saw the public key), or with an ML-KEM key the
        // proof does not cover: forged, the QR code simply changes
        let Ok(agreed) = ours.agree(&phone_raw, &secret, Role::Desktop) else {
            return Ok(Step::default());
        };
        if !agreed.hello_proof(&ek).matches(proof) {
            return Ok(Step::default());
        }
        // Coefficients not reduced modulo q: refused (FIPS 203 input check)
        let Ok((ciphertext, kem_secret)) = encapsulate(&ek) else {
            return Ok(Step::default());
        };
        let key = agreed.session_keys(&ek, &ciphertext, &kem_secret)?;
        let kem =
            serde_json::json!({ "type": "kem", "to": phone_b64, "ct": B64.encode(&ciphertext) });
        self.candidate = Some(Candidate {
            peer: Peer::new(key, inbox, kem.to_string()),
            fingerprint: fingerprint.clone(),
            since: Instant::now(),
        });
        Ok(Step {
            send: vec![],
            event: Some(Event::Fingerprint(fingerprint)),
        })
    }

    /// The local user answered for the candidate `fingerprint` names: `Some(private_room)` binds the
    /// candidate (replacing any active phone) and sends it `private_room`
    /// (`<room>.<phone secret>`), `None` refuses it. Ignored when another
    /// phone said hello since the code was shown: the click was not about it.
    pub fn confirm(
        &mut self,
        fingerprint: &str,
        private_room: Option<&str>,
    ) -> Result<Step, CryptoError> {
        if self.fingerprint() != Some(fingerprint) {
            return Ok(Step::default());
        }
        let Some(Candidate { mut peer, .. }) = self.candidate.take() else {
            return Ok(Step::default());
        };
        let (send, event) = match private_room {
            Some(room) => {
                let replaced = match self.active.take() {
                    Some(mut old) => Some(old.seal(op::REPLACED, &[])?),
                    None => None,
                };
                peer.bound = Some((Instant::now(), room.as_bytes().to_vec()));
                let bound = peer.seal_bound()?;
                peer.via = Via::Private;
                self.active = Some(peer);
                let send = replaced.into_iter().chain(bound).collect();
                (send, Some(Event::Paired))
            }
            None => (peer.seal_denied()?, None),
        };
        Ok(Step { send, event })
    }

    /// Refuses a candidate waiting since more than [`CANDIDATE_TTL`] at `now`.
    pub fn expire_candidate(&mut self, now: Instant) -> Result<Step, CryptoError> {
        match &self.candidate {
            Some(c) if now.duration_since(c.since) > CANDIDATE_TTL => {
                let fingerprint = c.fingerprint.clone();
                self.confirm(&fingerprint, None)
            }
            _ => Ok(Step::default()),
        }
    }

    /// Drops the active phone once bound for [`BOUND_LIFETIME`] at `now`.
    /// `true` when it did: the session closes its private room, which tells
    /// the phone.
    pub fn expire_active(&mut self, now: Instant) -> bool {
        let expired = self
            .active
            .as_ref()
            .and_then(|a| a.bound.as_ref())
            .is_some_and(|(at, _)| now.duration_since(*at) > BOUND_LIFETIME);
        if expired {
            self.active = None;
        }
        expired
    }

    /// Forgets the active phone (its private room is gone).
    pub fn unbind(&mut self) {
        self.active = None;
    }

    /// The fingerprint of the candidate awaiting a click, if any.
    pub fn fingerprint(&self) -> Option<&str> {
        self.candidate.as_ref().map(|c| c.fingerprint.as_str())
    }

    /// `kem` and `BOUND` again for the active phone (empty when no phone is bound).
    pub fn resend_bound(&mut self) -> Result<Vec<Outgoing>, CryptoError> {
        match self.active.as_mut() {
            Some(active) => active.seal_bound(),
            None => Ok(vec![]),
        }
    }

    fn on_binary(&mut self, packet: &[u8]) -> Result<Step, CryptoError> {
        let Some(active) = self.active.as_mut() else {
            return Ok(Step::default());
        };
        if packet.len() > MAX_FRAME {
            return Ok(Step::default());
        }
        // Another phone of the room, a forgery, or a replay: dropped silently
        let Ok(Opened { plain, ahead }) = active.key.open(packet) else {
            return Ok(Step::default());
        };
        let Some((seq, code, payload)) = open_inner(&plain) else {
            return Ok(Step::default());
        };
        if seq <= active.seq_in {
            return Ok(Step::default());
        }
        if seq != active.seq_in + 1 && code != op::START {
            // A gap: wait for the phone to resend, tell it once
            if std::mem::replace(&mut active.gap_acked, true) {
                return Ok(Step::default());
            }
            let ack = active.seal_ack()?;
            return Ok(Step {
                send: vec![ack],
                event: None,
            });
        }
        // In order: older epochs no longer open
        active.key.accept(ahead);
        active.gap_acked = false;
        active.seq_in = seq;
        let mut send = Vec::new();
        if seq % ACK_EVERY == 0 && code != op::END {
            send.push(active.seal_ack()?);
        }
        match code {
            op::START => {
                // A START without END (phone reconnected) drops the unfinished one
                active.recording = Incoming::start(payload);
            }
            op::AUDIO => {
                if let Some(recording) = active.recording.as_mut() {
                    recording.push(payload);
                }
            }
            op::END => {
                send.push(active.seal_ack()?);
                if let Some(Incoming {
                    pcm, sample_rate, ..
                }) = active.recording.take()
                {
                    send.push(active.seal(op::RECEIVED, &[])?);
                    let event = (!pcm.is_empty()).then_some(Event::Recording { pcm, sample_rate });
                    return Ok(Step { send, event });
                }
            }
            op::CANCEL => active.recording = None,
            _ => {}
        }
        Ok(Step { send, event: None })
    }
}

/// A fake phone, shared by these tests and the hostile relay ones.
#[cfg(test)]
pub(crate) mod test_phone {
    use super::*;
    use crate::remote_mic::crypto::{Agreed, KemKeyPair};
    use std::cell::RefCell;

    /// A fake phone that scanned the QR code. Its keys exist once it read
    /// the desktop's `kem` message (see `open_full`).
    pub(crate) struct Phone {
        pub(crate) public_b64: String,
        pub(crate) desktop_b64: String,
        pub(crate) inbox: String,
        pub(crate) proof: String,
        pub(crate) ek_b64: String,
        pub(crate) agreed: Agreed,
        pub(crate) kem: KemKeyPair,
        pub(crate) key: RefCell<Option<SessionKeys>>,
        pub(crate) seq: u64,
    }

    impl Phone {
        pub(crate) fn scan(p: &Pairing) -> Self {
            Self::from_link_key(&p.link_key())
        }

        /// From the `<desktop public key>.<pairing secret>` end of the QR link.
        pub(crate) fn from_link_key(link: &str) -> Self {
            let (desktop, secret) = link.split_once('.').unwrap();
            let (desktop_raw, secret) = (
                B64URL.decode(desktop).unwrap(),
                B64URL.decode(secret).unwrap(),
            );
            let kp = KeyPair::generate().unwrap();
            let public_b64 = kp.public_b64();
            let inbox = B64URL.encode(&kp.public_raw()[1..17]);
            let agreed = kp.agree(&desktop_raw, &secret, Role::Phone).unwrap();
            let kem = KemKeyPair::generate();
            Phone {
                public_b64,
                desktop_b64: B64.encode(&desktop_raw),
                inbox,
                proof: agreed.hello_proof(&kem.ek).b64url(),
                ek_b64: kem.ek_b64(),
                agreed,
                kem,
                key: RefCell::new(None),
                seq: 0,
            }
        }

        pub(crate) fn hello(&self) -> Frame {
            let hello = serde_json::json!({
                "type": "hello", "key": self.public_b64, "to": self.desktop_b64, "inbox": self.inbox,
                "proof": self.proof, "ek": self.ek_b64,
            });
            Frame::Text(hello.to_string())
        }

        pub(crate) fn op(&mut self, code: u8, payload: &[u8]) -> Frame {
            self.op_at(code, payload, Instant::now())
        }

        /// `op` sealed at `now`: later than the rekey interval, a new epoch.
        pub(crate) fn op_at(&mut self, code: u8, payload: &[u8], now: Instant) -> Frame {
            self.seq += 1;
            let mut key = self.key.borrow_mut();
            let key = key.as_mut().expect("the phone read no kem message");
            Frame::Binary(
                key.seal_at(&seal_inner(self.seq, code, payload), now)
                    .unwrap(),
            )
        }

        /// -> (seq, op) of a desktop frame, `None` if not for this phone.
        pub(crate) fn open(&self, out: &Outgoing) -> Option<(u64, u8)> {
            self.open_full(out).map(|(seq, code, _)| (seq, code))
        }

        /// -> (seq, op, payload) of a desktop frame. A `kem` message for
        /// this phone (re)derives its keys, as on the page, and gives `None`.
        pub(crate) fn open_full(&self, out: &Outgoing) -> Option<(u64, u8, Vec<u8>)> {
            if out.inbox != self.inbox {
                return None;
            };
            match &out.frame {
                Frame::Text(text) => {
                    self.read_kem(text);
                    None
                }
                Frame::Binary(packet) => {
                    // Desktop epochs grow with its sequence numbers: accept what opens
                    let mut key = self.key.borrow_mut();
                    let key = key.as_mut()?;
                    let Opened { plain, ahead } = key.open(packet).ok()?;
                    key.accept(ahead);
                    open_inner(&plain).map(|(seq, code, payload)| (seq, code, payload.to_vec()))
                }
            }
        }

        fn read_kem(&self, text: &str) {
            let Ok(msg) = serde_json::from_str::<serde_json::Value>(text) else {
                return;
            };
            if msg["type"] != "kem" || msg["to"] != self.public_b64.as_str() {
                return;
            }
            let Some(ct) = msg["ct"].as_str().and_then(|ct| B64.decode(ct).ok()) else {
                return;
            };
            let ek = &self.kem.ek;
            let key = self
                .agreed
                .session_keys(ek, &ct, &self.kem.decapsulate(&ct));
            *self.key.borrow_mut() = key.ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_phone::Phone;
    use super::*;
    use crate::remote_mic::crypto::REKEY_INTERVAL;
    use crate::remote_mic::incoming::test_audio::{opus_tone, start};
    use plumed_relay_protocol::codec;

    /// What the session would send as the private room of a bound phone.
    const ROOM: &str = "R00M.S3CRET";

    fn text(out: &Outgoing) -> serde_json::Value {
        match &out.frame {
            Frame::Text(t) => serde_json::from_str(t).unwrap(),
            Frame::Binary(_) => panic!("expected text"),
        }
    }

    /// (seq, op) of what `phone` reads in `send`, after the `kem` messages
    /// for it.
    fn read(phone: &Phone, send: &[Outgoing]) -> Vec<(u64, u8)> {
        send.iter().filter_map(|out| phone.open(out)).collect()
    }

    fn bound() -> (Pairing, Phone) {
        let mut p = Pairing::new().unwrap();
        let phone = Phone::scan(&p);
        let step = p.on_frame(phone.hello()).unwrap();
        let Some(Event::Fingerprint(code)) = step.event else {
            panic!("no fingerprint")
        };
        let step = p.confirm(&code, Some(ROOM)).unwrap();
        assert_eq!(read(&phone, &step.send), [(1, op::BOUND)]);
        assert!(p.is_bound());
        (p, phone)
    }

    #[test]
    fn a_hello_without_the_qr_secret_is_ignored() {
        let mut p = Pairing::new().unwrap();
        let qr_key = p.link_key();
        // Knows the public key (as the relay could) but not the QR secret
        let forger = Phone {
            proof: B64URL.encode([0u8; 32]),
            ..Phone::scan(&p)
        };
        assert_eq!(p.on_frame(forger.hello()).unwrap(), Step::default());
        assert!(!p.awaits_confirmation());
        // The key is consumed anyway: the QR code changed
        assert_ne!(p.link_key(), qr_key);
    }

    #[test]
    fn a_hello_without_a_valid_kem_key_is_ignored() {
        let mut p = Pairing::new().unwrap();
        let qr_key = p.link_key();
        let phone = Phone::scan(&p);
        // Missing, or of the wrong length: refused before the QR code is consumed
        let mut hello: serde_json::Value = match phone.hello() {
            Frame::Text(t) => serde_json::from_str(&t).unwrap(),
            Frame::Binary(_) => unreachable!(),
        };
        for ek in [serde_json::Value::Null, phone.ek_b64[4..].into()] {
            hello["ek"] = ek;
            let frame = Frame::Text(hello.to_string());
            assert_eq!(p.on_frame(frame).unwrap(), Step::default());
            assert_eq!(p.link_key(), qr_key);
        }
        // The relay swaps the ML-KEM key: the proof no longer matches
        let swapped = Phone {
            ek_b64: crate::remote_mic::crypto::KemKeyPair::generate().ek_b64(),
            ..Phone::scan(&p)
        };
        assert_eq!(p.on_frame(swapped.hello()).unwrap(), Step::default());
        assert!(!p.awaits_confirmation());
        assert_ne!(p.link_key(), qr_key);
        // A key with coefficients not reduced modulo q, even proven: refused
        let phone = Phone::scan(&p);
        let mut unreduced = phone.kem.ek.clone();
        unreduced[0] = 0xff;
        unreduced[1] |= 0x0f;
        let hostile = Phone {
            proof: phone.agreed.hello_proof(&unreduced).b64url(),
            ek_b64: B64.encode(&unreduced),
            ..phone
        };
        assert_eq!(p.on_frame(hostile.hello()).unwrap(), Step::default());
        assert!(!p.awaits_confirmation());
    }

    #[test]
    fn the_kem_message_is_addressed_and_comes_before_bound() {
        let mut p = Pairing::new().unwrap();
        let phone = Phone::scan(&p);
        p.on_frame(phone.hello()).unwrap();
        let code = p.fingerprint().unwrap().to_string();
        let step = p.confirm(&code, Some(ROOM)).unwrap();
        let kem = text(&step.send[0]);
        assert_eq!(kem["type"], "kem");
        assert_eq!(kem["to"], phone.public_b64.as_str());
        assert_eq!(kem["ct"].as_str().unwrap().len(), 2092);
        assert_eq!(step.send[0].inbox, phone.inbox);
        // Without it the phone cannot open BOUND
        assert_eq!(phone.open(&step.send[1]), None);
        assert_eq!(phone.open(&step.send[0]), None);
        assert_eq!(phone.open(&step.send[1]), Some((1, op::BOUND)));
    }

    #[test]
    fn hello_shows_the_fingerprint_both_sides_compute() {
        let mut p = Pairing::new().unwrap();
        let qr_key = p.link_key();
        let phone = Phone::scan(&p);
        let step = p.on_frame(phone.hello()).unwrap();
        let desktop_raw = B64URL.decode(qr_key.split_once('.').unwrap().0).unwrap();
        let phone_raw = decode_public_key(&phone.public_b64).unwrap();
        let expected = pair_fingerprint(&desktop_raw, &phone_raw);
        assert_eq!(step.event, Some(Event::Fingerprint(expected.clone())));
        assert_eq!(p.fingerprint(), Some(expected.as_str()));
        // The key was consumed: the QR code changed
        assert_ne!(p.link_key(), qr_key);
        assert!(!p.is_bound());
    }

    #[test]
    fn an_old_qr_code_gets_an_addressed_stale() {
        let mut p = Pairing::new().unwrap();
        let first = Phone::scan(&p);
        p.on_frame(first.hello()).unwrap();
        // Same (now consumed) QR code scanned by a second phone
        let late = Phone {
            desktop_b64: first.desktop_b64.clone(),
            ..Phone::scan(&p)
        };
        let step = p.on_frame(late.hello()).unwrap();
        assert_eq!(step.send[0].inbox, late.inbox);
        let answer = text(&step.send[0]);
        assert_eq!(answer["type"], "stale");
        assert_eq!(answer["to"], late.public_b64.as_str());
        assert_eq!(step.event, None);
    }

    #[test]
    fn refusal_sends_an_authenticated_denied() {
        let mut p = Pairing::new().unwrap();
        let phone = Phone::scan(&p);
        p.on_frame(phone.hello()).unwrap();
        let code = p.fingerprint().unwrap().to_string();
        let step = p.confirm(&code, None).unwrap();
        assert_eq!(read(&phone, &step.send), [(1, op::DENIED)]);
        assert!(!p.is_bound() && !p.awaits_confirmation());
        // Nothing left to confirm
        assert_eq!(p.confirm(&code, Some(ROOM)).unwrap(), Step::default());
    }

    #[test]
    fn a_click_about_a_replaced_candidate_is_ignored() {
        let mut p = Pairing::new().unwrap();
        let first = Phone::scan(&p);
        p.on_frame(first.hello()).unwrap();
        let shown = p.fingerprint().unwrap().to_string();
        // An attacker says hello on the new QR code right before the click
        let attacker = Phone::scan(&p);
        p.on_frame(attacker.hello()).unwrap();
        assert_eq!(p.confirm(&shown, Some(ROOM)).unwrap(), Step::default());
        assert!(!p.is_bound());
        assert!(p.awaits_confirmation());
    }

    #[test]
    fn an_unconfirmed_candidate_expires() {
        let mut p = Pairing::new().unwrap();
        let phone = Phone::scan(&p);
        p.on_frame(phone.hello()).unwrap();
        let now = Instant::now();
        assert_eq!(p.expire_candidate(now).unwrap(), Step::default());
        assert!(p.awaits_confirmation());
        let later = now + CANDIDATE_TTL + Duration::from_secs(1);
        let step = p.expire_candidate(later).unwrap();
        assert_eq!(read(&phone, &step.send), [(1, op::DENIED)]);
        assert!(!p.awaits_confirmation());
    }

    #[test]
    fn a_recording_is_returned_on_end_and_acknowledged() {
        let (mut p, mut phone) = bound();
        let start = phone.op(op::START, &16000u32.to_be_bytes());
        assert_eq!(p.on_frame(start).unwrap(), Step::default());
        p.on_frame(phone.op(op::AUDIO, &[0x00, 0x00, 0xff, 0x7f]))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[0x00, 0x80])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert_eq!(
            step.event,
            Some(Event::Recording {
                pcm: vec![0, 32767, -32768],
                sample_rate: 16000
            })
        );
        let answers: Vec<_> = step.send.iter().map(|o| phone.open(o).unwrap()).collect();
        assert_eq!(answers, [(2, op::ACK), (3, op::RECEIVED)]);
    }

    #[test]
    fn an_opus_recording_is_decoded() {
        let (mut p, mut phone) = bound();
        p.on_frame(phone.op(op::START, &start(16000, codec::OPUS)))
            .unwrap();
        let (_, payloads) = opus_tone(16000);
        p.on_frame(phone.op(op::AUDIO, &payloads[0])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        match step.event {
            Some(Event::Recording { pcm, sample_rate }) => {
                assert_eq!((pcm.len(), sample_rate), (5 * 320, 16000));
            }
            _ => panic!("expected a recording"),
        }
    }

    #[test]
    fn the_codec_can_change_from_one_recording_to_the_next() {
        let (mut p, mut phone) = bound();
        let (_, payloads) = opus_tone(16000);
        p.on_frame(phone.op(op::START, &start(16000, codec::OPUS)))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &payloads[0])).unwrap();
        // The phone fell back to PCM (encoder failure): the new START drops
        // the unfinished Opus recording
        p.on_frame(phone.op(op::START, &start(16000, codec::PCM)))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert_eq!(
            step.event,
            Some(Event::Recording {
                pcm: vec![1],
                sample_rate: 16000
            })
        );
        p.on_frame(phone.op(op::START, &start(16000, codec::OPUS)))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &payloads[1])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        match step.event {
            Some(Event::Recording { pcm, .. }) => assert_eq!(pcm.len(), 5 * 320),
            _ => panic!("expected a recording"),
        }
    }

    #[test]
    fn a_recording_the_desktop_cannot_decode_is_ignored() {
        let (mut p, mut phone) = bound();
        // Unknown codec, then Opus at a rate it cannot decode
        for refused in [start(16000, 2), start(44100, codec::OPUS)] {
            p.on_frame(phone.op(op::START, &refused)).unwrap();
            p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
            let step = p.on_frame(phone.op(op::END, &[])).unwrap();
            assert!(step.event.is_none());
            assert_eq!(step.send.len(), 1);
            assert_eq!(phone.open(&step.send[0]).unwrap().1, op::ACK);
        }
        // The next valid START works
        p.on_frame(phone.op(op::START, &start(16000, codec::PCM)))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert!(step.event.is_some());
    }

    #[test]
    fn replays_cancel_and_bad_rates_are_handled() {
        let (mut p, mut phone) = bound();
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        let audio = phone.op(op::AUDIO, &[1, 0]);
        p.on_frame(audio.clone()).unwrap();
        // The same packet again (a retried POST) is not counted twice
        p.on_frame(audio).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert_eq!(
            step.event,
            Some(Event::Recording {
                pcm: vec![1],
                sample_rate: 16000
            })
        );
        // Cancelled utterance: no recording, no RECEIVED (only the ACK)
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
        p.on_frame(phone.op(op::CANCEL, &[])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert!(step.event.is_none());
        assert_eq!(phone.open(&step.send[0]).unwrap().1, op::ACK);
        assert_eq!(step.send.len(), 1);
        // Unsupported rate: the audio after it is ignored
        p.on_frame(phone.op(op::START, &200_000u32.to_be_bytes()))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert!(step.event.is_none());
        assert_eq!(phone.open(&step.send[0]).unwrap().1, op::ACK);
        assert_eq!(step.send.len(), 1);
    }

    #[test]
    fn a_lost_frame_is_acked_then_resent_in_order() {
        let (mut p, mut phone) = bound();
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
        // Lost on the way: everything after it waits for the resend
        let lost = phone.op(op::AUDIO, &[2, 0]);
        let after = phone.op(op::AUDIO, &[3, 0]);
        let end = phone.op(op::END, &[]);
        let step = p.on_frame(after.clone()).unwrap();
        let (_, code, payload) = phone.open_full(&step.send[0]).unwrap();
        assert_eq!((code, payload), (op::ACK, 2u64.to_be_bytes().to_vec()));
        // Told once only
        assert_eq!(p.on_frame(end.clone()).unwrap(), Step::default());
        // The phone resends from the ACK on
        assert!(p.on_frame(lost).unwrap().event.is_none());
        p.on_frame(after).unwrap();
        let step = p.on_frame(end).unwrap();
        assert_eq!(
            step.event,
            Some(Event::Recording {
                pcm: vec![1, 2, 3],
                sample_rate: 16000
            })
        );
        let codes: Vec<u8> = step.send.iter().map(|o| phone.open(o).unwrap().1).collect();
        assert_eq!(codes, [op::ACK, op::RECEIVED]);
    }

    #[test]
    fn a_rekey_across_a_lost_frame_still_delivers_in_order() {
        let (mut p, mut phone) = bound();
        let later = Instant::now() + REKEY_INTERVAL;
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        // Lost under epoch 0, while the next frames are under epoch 1
        let lost = phone.op(op::AUDIO, &[1, 0]);
        let after = phone.op_at(op::AUDIO, &[2, 0], later);
        let end = phone.op_at(op::END, &[], later);
        // Epoch 1 opens, but out of order it does not move the desktop...
        let step = p.on_frame(after.clone()).unwrap();
        assert_eq!(phone.open(&step.send[0]).unwrap().1, op::ACK);
        // ...so the resent frame of epoch 0 still opens
        p.on_frame(lost.clone()).unwrap();
        p.on_frame(after).unwrap();
        let step = p.on_frame(end).unwrap();
        assert_eq!(
            step.event,
            Some(Event::Recording {
                pcm: vec![1, 2],
                sample_rate: 16000
            })
        );
        // Epoch 1 accepted: epoch 0 no longer opens at all
        let Frame::Binary(lost) = lost else { panic!() };
        assert!(p.active.as_ref().unwrap().key.open(&lost).is_err());
    }

    #[test]
    fn only_a_start_jumps_over_a_gap() {
        let (mut p, mut phone) = bound();
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        // Withheld for good (relay): this recording never completes
        let _withheld = phone.op(op::AUDIO, &[4, 0]);
        p.on_frame(phone.op(op::AUDIO, &[5, 0])).unwrap();
        assert!(p.on_frame(phone.op(op::END, &[])).unwrap().event.is_none());
        // A START jumps over the gap and drops the unfinished recording
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[6, 0])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        assert_eq!(
            step.event,
            Some(Event::Recording {
                pcm: vec![6],
                sample_rate: 16000
            })
        );
    }

    #[test]
    fn audio_before_binding_or_from_strangers_is_ignored() {
        let mut p = Pairing::new().unwrap();
        let mut phone = Phone::scan(&p);
        p.on_frame(phone.hello()).unwrap();
        // Even with the keys (the candidate's kem message), not before binding
        let kem = p.candidate.as_ref().unwrap().peer.kem_frame();
        assert_eq!(phone.open(&kem), None);
        assert_eq!(
            p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
                .unwrap(),
            Step::default()
        );
        let code = p.fingerprint().unwrap().to_string();
        p.confirm(&code, Some(ROOM)).unwrap();
        // A frame sealed with an unrelated key
        let (_, mut stranger) = bound();
        assert_eq!(
            p.on_frame(stranger.op(op::END, &[])).unwrap(),
            Step::default()
        );
        assert_eq!(
            p.on_frame(Frame::Text("x".repeat(5000))).unwrap(),
            Step::default()
        );
        assert_eq!(
            p.on_frame(Frame::Text("not json".into())).unwrap(),
            Step::default()
        );
        // A hello without a valid inbox cannot be answered: ignored
        let qr_key = p.link_key();
        let mut nameless = Phone::scan(&p);
        nameless.inbox = "a/b".into();
        assert_eq!(p.on_frame(nameless.hello()).unwrap(), Step::default());
        assert_eq!(p.link_key(), qr_key);
    }

    #[test]
    fn scanning_the_new_code_replaces_the_active_phone() {
        let (mut p, old) = bound();
        let mut new = Phone::scan(&p);
        let Some(Event::Fingerprint(code)) = p.on_frame(new.hello()).unwrap().event else {
            panic!("no fingerprint")
        };
        let step = p.confirm(&code, Some(ROOM)).unwrap();
        assert_eq!(step.event, Some(Event::Paired));
        // The old phone learns it was replaced, the new one is bound
        assert_eq!(read(&old, &step.send), [(2, op::REPLACED)]);
        assert_eq!(read(&new, &step.send), [(1, op::BOUND)]);
        p.on_frame(new.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        p.on_frame(new.op(op::AUDIO, &[2, 0])).unwrap();
        assert!(p.on_frame(new.op(op::END, &[])).unwrap().event.is_some());
    }

    #[test]
    fn an_ignored_click_does_not_report_a_new_phone() {
        // The session flushes queued recordings on `Paired`: a stale click
        // while a phone is bound must not throw away that phone's audio
        let (mut p, _active) = bound();
        p.on_frame(Phone::scan(&p).hello()).unwrap();
        let shown = p.fingerprint().unwrap().to_string();
        p.on_frame(Phone::scan(&p).hello()).unwrap();
        assert!(p.is_bound());
        assert_eq!(p.confirm(&shown, Some(ROOM)).unwrap().event, None);
    }

    #[test]
    fn resend_bound_needs_a_bound_phone() {
        assert_eq!(Pairing::new().unwrap().resend_bound().unwrap(), []);
        let (mut p, phone) = bound();
        let send = p.resend_bound().unwrap();
        assert!(send.iter().all(|out| out.via == Via::Lobby));
        // The kem message comes again, for a phone that missed the first one
        assert_eq!(text(&send[0])["type"], "kem");
        assert_eq!(phone.open_full(&send[1]), Some((2, op::BOUND, ROOM.into())));
    }

    #[test]
    fn bound_moves_the_phone_to_its_private_room() {
        let (mut p, mut phone) = bound();
        p.on_frame(phone.op(op::START, &16000u32.to_be_bytes()))
            .unwrap();
        p.on_frame(phone.op(op::AUDIO, &[1, 0])).unwrap();
        let step = p.on_frame(phone.op(op::END, &[])).unwrap();
        // Everything after BOUND goes through the private room
        assert_eq!(step.send[0].via, Via::Private);
        // The replaced phone hears it in its own private room, the new one
        // gets BOUND in the lobby
        let new = Phone::scan(&p);
        let Some(Event::Fingerprint(code)) = p.on_frame(new.hello()).unwrap().event else {
            panic!("no fingerprint")
        };
        let step = p.confirm(&code, Some("R2.S2")).unwrap();
        assert_eq!(step.send[0].via, Via::Private);
        assert!(step.send[1..].iter().all(|out| out.via == Via::Lobby));
        let read: Vec<_> = step.send.iter().filter_map(|o| new.open_full(o)).collect();
        assert_eq!(read, [(1, op::BOUND, b"R2.S2".to_vec())]);
    }

    #[test]
    fn a_denied_phone_hears_it_in_the_lobby() {
        let mut p = Pairing::new().unwrap();
        let phone = Phone::scan(&p);
        p.on_frame(phone.hello()).unwrap();
        let code = p.fingerprint().unwrap().to_string();
        let send = p.confirm(&code, None).unwrap().send;
        assert!(send.iter().all(|out| out.via == Via::Lobby));
    }

    #[test]
    fn the_bound_phone_expires_after_its_lifetime() {
        let (mut p, _phone) = bound();
        let now = Instant::now();
        assert!(!p.expire_active(now));
        assert!(p.is_bound());
        assert!(p.expire_active(now + BOUND_LIFETIME + Duration::from_secs(1)));
        assert!(!p.is_bound());
        assert_eq!(p.resend_bound().unwrap(), []);
    }
}
