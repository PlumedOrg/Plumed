// End-to-end crypto of the phone, mirror of src-tauri/src/remote_mic/crypto.rs
// (hybrid ECDH P-384 + ML-KEM-1024, HKDF-SHA256, AES-256-GCM, hello proof,
// per-direction key chains). Both are pinned by protocol/test-vectors.json
// (see crypto.test.mjs): change them together.
// Keep PhoneMic_server/protocol_details.md in sync with any change here.
//
// - hello proof = HKDF(salt, ECDH x || pairing secret, "hello-proof" ||
//   desktop pub || phone pub || SHA-256(ML-KEM key)): only a phone that read
//   the QR code can compute it (the relay never sees the URL fragment), and it
//   commits to our ML-KEM key, so the relay cannot swap it.
// - chain_0 = HKDF(salt, ECDH x || ML-KEM secret || pairing secret,
//   direction || SHA-256(desktop pub || phone pub || ML-KEM key || ciphertext)),
//   chain_{n+1} = HKDF(chain_n, "<salt>|<direction>|chain|<n>") and
//   key_n = HKDF(chain_n, "<salt>|<direction>|<n>"). One chain per direction:
//   a packet cannot be reflected back to its sender, nor replayed into another
//   pairing, and the keys stay secret as long as P-384 or ML-KEM-1024 holds.
// - Rekeying, announced by no message: the sender moves to the next epoch on
//   the first packet it seals once its epoch is REKEY_INTERVAL_MS old (one
//   step at most per packet, see sendState); resent packets keep their
//   ciphertext. Epochs thus grow with sequence numbers, so the receiver
//   (openFrom) drops epochs older than the last packet it accepted in order
//   and looks a bounded number of epochs ahead.
// The chains are non-extractable HKDF CryptoKeys: they can be stored in
// IndexedDB (store.js) but no script can read their bytes.

import { PROTOCOL_VERSION, SUITE } from './wire.js';

const text = new TextEncoder();
export const HKDF_SALT = `Plumed-RemoteMic-${PROTOCOL_VERSION}|${SUITE}`;
const SALT = text.encode(HKDF_SALT);
const NO_SALT = new Uint8Array(0);
export const PHONE_TO_DESKTOP = 'phone-to-desktop';
export const DESKTOP_TO_PHONE = 'desktop-to-phone';
const HELLO_PROOF = text.encode('hello-proof');
/** P-384 uncompressed point: 0x04 || x(48) || y(48). */
export const PUBLIC_KEY_LEN = 97;
/** ML-KEM-1024 encapsulation key and ciphertext. */
export const KEM_KEY_LEN = 1568;
/** Mirror of REKEY_INTERVAL in crypto.rs. */
export const REKEY_INTERVAL_MS = 5 * 60 * 1000;
const EPOCH_LEN = 4;
const IV_LEN = 12;
const TAG_LEN = 16;
// epoch || IV || seq(8) || op(1) || tag
export const MIN_PACKET = EPOCH_LEN + IV_LEN + 9 + TAG_LEN;
const subtle = globalThis.crypto.subtle;

export function toB64(bytes) {
    let s = '';
    for (const b of bytes) s += String.fromCharCode(b);
    return btoa(s);
}

export function fromB64(s) {
    const bin = atob(s);
    return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

/** Standard base64 of exactly `len` bytes, or null. The text length is checked first. */
export function fromB64Exact(s, len) {
    if (typeof s !== 'string' || s.length !== Math.ceil(len / 3) * 4) return null;
    try {
        const bytes = fromB64(s);
        return bytes.length === len ? bytes : null;
    } catch {
        return null;
    }
}

/** bytes -> base64url without padding. */
export function toB64url(bytes) {
    return toB64(bytes).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

/** base64url without padding (the QR link) -> bytes. */
export function fromB64url(s) {
    const std = s.replace(/-/g, '+').replace(/_/g, '/');
    return fromB64(std + '='.repeat((4 - (std.length % 4)) % 4));
}

/** -> {privateKey, publicRaw (97 bytes)} */
export async function generateKeyPair() {
    const pair = await subtle.generateKey({ name: 'ECDH', namedCurve: 'P-384' }, false, ['deriveBits']);
    const publicRaw = new Uint8Array(await subtle.exportKey('raw', pair.publicKey));
    return { privateKey: pair.privateKey, publicRaw };
}

/** ECDH x coordinate (48 bytes); throws when the point is not on the curve. */
export async function sharedSecret(privateKey, peerRaw) {
    const peer = await subtle.importKey('raw', peerRaw, { name: 'ECDH', namedCurve: 'P-384' }, false, []);
    return new Uint8Array(await subtle.deriveBits({ name: 'ECDH', public: peer }, privateKey, 384));
}

export function concat(...parts) {
    const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
    let at = 0;
    for (const p of parts) {
        out.set(p, at);
        at += p.length;
    }
    return out;
}

export async function sha256(...parts) {
    return new Uint8Array(await subtle.digest('SHA-256', concat(...parts)));
}

/** HKDF-SHA256 -> 32 bytes. `ikm` is bytes or an HKDF CryptoKey (a chain). */
export async function hkdf(salt, ikm, info) {
    const key = ikm instanceof Uint8Array ? await subtle.importKey('raw', ikm, 'HKDF', false, ['deriveBits']) : ikm;
    const bits = await subtle.deriveBits({ name: 'HKDF', hash: 'SHA-256', salt, info }, key, 256);
    return new Uint8Array(bits);
}

/** What the hello carries: proves the QR secret and commits to our ML-KEM key `ek`. */
export async function helloProof(sharedX, pairingSecret, desktopRaw, phoneRaw, ek) {
    return hkdf(SALT, concat(sharedX, pairingSecret), concat(HELLO_PROOF, desktopRaw, phoneRaw, await sha256(ek)));
}

/** chain_0 bytes of `direction`, bound to the whole handshake. */
export async function firstChainBits(sharedX, kemSecret, pairingSecret, direction, transcript) {
    return hkdf(SALT, concat(sharedX, kemSecret, pairingSecret), concat(text.encode(direction), transcript));
}

/** chain_{epoch+1} bytes from chain_epoch. */
export function nextChainBits(chain, direction, epoch) {
    return hkdf(NO_SALT, chain, text.encode(`${HKDF_SALT}|${direction}|chain|${epoch}`));
}

/** key_epoch bytes from chain_epoch. */
export function epochKeyBits(chain, direction, epoch) {
    return hkdf(NO_SALT, chain, text.encode(`${HKDF_SALT}|${direction}|${epoch}`));
}

function chainKey(bits) {
    return subtle.importKey('raw', bits, 'HKDF', false, ['deriveBits']);
}

export function aesKey(raw) {
    return subtle.importKey('raw', raw, 'AES-GCM', false, ['encrypt', 'decrypt']);
}

/** One direction at one epoch: {direction, epoch, chain (HKDF CryptoKey), key (AES CryptoKey)}. */
export async function chainState(direction, epoch, chain) {
    return { direction, epoch, chain, key: await aesKey(await epochKeyBits(chain, direction, epoch)) };
}

/** The same direction one epoch later; chain_n and key_n are left behind. */
export async function advance(state) {
    const chain = await chainKey(await nextChainBits(state.chain, state.direction, state.epoch));
    return chainState(state.direction, state.epoch + 1, chain);
}

/**
 * The phone's epoch-0 states once the desktop's ML-KEM ciphertext `ct` is
 * decapsulated into `kemSecret`: `send` seals phone -> desktop (its `since`
 * is when it reached its epoch), `recv` opens desktop -> phone.
 */
export async function phoneStates({ sharedX, pairingSecret, desktopRaw, phoneRaw, ek }, ct, kemSecret, now = Date.now()) {
    const transcript = await sha256(desktopRaw, phoneRaw, ek, ct);
    const first = async (direction) =>
        chainState(direction, 0, await chainKey(await firstChainBits(sharedX, kemSecret, pairingSecret, direction, transcript)));
    const [send, recv] = await Promise.all([first(PHONE_TO_DESKTOP), first(DESKTOP_TO_PHONE)]);
    return { send: { ...send, since: now }, recv };
}

/** The send state to seal with at `now`: one epoch later once `state` is REKEY_INTERVAL_MS old, else `state` itself. */
export async function sendState(state, now) {
    if (now - state.since < REKEY_INTERVAL_MS) return state;
    return { ...(await advance(state)), since: now };
}

/**
 * Opens a packet sealed at `state`'s epoch or up to `maxAhead` epochs later
 * -> {plain, state: the receive state to keep once the packet is accepted in
 * order}. Throws otherwise (older epoch, too far ahead, forged), and never
 * changes `state`.
 */
export async function openFrom(state, packet, maxAhead) {
    const epoch = packetEpoch(packet);
    if (epoch === null || epoch < state.epoch || epoch - state.epoch > maxAhead) throw new Error('epoch out of window');
    let at = state;
    while (at.epoch < epoch) at = await advance(at);
    return { plain: await open(at.key, epoch, packet), state: at };
}

function epochBytes(epoch) {
    const out = new Uint8Array(EPOCH_LEN);
    new DataView(out.buffer).setUint32(0, epoch);
    return out;
}

/** The cleartext epoch of a packet, or null when it is too short to be one. */
export function packetEpoch(packet) {
    if (packet.length < MIN_PACKET) return null;
    return new DataView(packet.buffer, packet.byteOffset, EPOCH_LEN).getUint32(0);
}

/** -> epoch(4) || IV(12) || ciphertext || tag(16), the epoch authenticated as AAD. */
export async function seal(key, epoch, plain) {
    const iv = globalThis.crypto.getRandomValues(new Uint8Array(IV_LEN));
    const additionalData = epochBytes(epoch);
    const sealed = new Uint8Array(await subtle.encrypt({ name: 'AES-GCM', iv, additionalData }, key, plain));
    return concat(additionalData, iv, sealed);
}

/** Opens a packet sealed at `epoch` with `key`; throws when it does not authenticate. */
export async function open(key, epoch, packet) {
    if (packetEpoch(packet) !== epoch) throw new Error('wrong epoch');
    const additionalData = packet.slice(0, EPOCH_LEN);
    const iv = packet.slice(EPOCH_LEN, EPOCH_LEN + IV_LEN);
    return new Uint8Array(await subtle.decrypt({ name: 'AES-GCM', iv, additionalData }, key, packet.slice(EPOCH_LEN + IV_LEN)));
}
