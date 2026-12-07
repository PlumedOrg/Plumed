import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as c from '../static/crypto.js';
import { ml_kem1024 } from '../static/noble-ml-kem1024.js';

const v = JSON.parse(readFileSync(new URL('../../protocol/test-vectors.json', import.meta.url))).crypto;
const hex = (s) => Uint8Array.from(Buffer.from(s, 'hex'));
const toHex = (b) => Buffer.from(b).toString('hex');
const b64url = (b) => Buffer.from(b).toString('base64url');
const hkdfKey = (bytes) => crypto.subtle.importKey('raw', bytes, 'HKDF', false, ['deriveBits']);

/** The vectors use the private scalars 0x01 * 48 (desktop) and 0x02 * 48 (phone). */
async function phonePrivateKey() {
    const raw = c.fromB64(v.phone_public);
    const jwk = {
        kty: 'EC',
        crv: 'P-384',
        d: b64url(new Uint8Array(48).fill(2)),
        x: b64url(raw.slice(1, 49)),
        y: b64url(raw.slice(49)),
    };
    return crypto.subtle.importKey('jwk', jwk, { name: 'ECDH', namedCurve: 'P-384' }, false, ['deriveBits']);
}

/** What the phone knows once it said hello with the vectors' ML-KEM key. */
async function handshake() {
    const desktopRaw = c.fromB64(v.desktop_public);
    const sharedX = await c.sharedSecret(await phonePrivateKey(), desktopRaw);
    return { sharedX, pairingSecret: hex(v.pairing_secret), desktopRaw, phoneRaw: c.fromB64(v.phone_public), ek: hex(v.kem_ek) };
}

test('the salt names the version and the suite', () => {
    assert.equal(c.HKDF_SALT, v.hkdf_salt);
});

test('ECDH P-384, hello proof and ML-KEM-1024 match the vectors', async () => {
    const h = await handshake();
    assert.equal(h.desktopRaw.length, c.PUBLIC_KEY_LEN);
    assert.equal(toHex(h.sharedX), v.shared_x);
    assert.equal(toHex(await c.helloProof(h.sharedX, h.pairingSecret, h.desktopRaw, h.phoneRaw, h.ek)), v.hello_proof);
    const kem = ml_kem1024.keygen(hex(v.kem_seed));
    assert.equal(toHex(kem.publicKey), v.kem_ek);
    assert.equal(toHex(ml_kem1024.decapsulate(hex(v.kem_ct), kem.secretKey)), v.kem_ss);
    assert.equal(toHex(await c.sha256(h.desktopRaw, h.phoneRaw, h.ek, hex(v.kem_ct))), v.transcript);
});

test('the proof commits to the ML-KEM key', async () => {
    const h = await handshake();
    const other = ml_kem1024.keygen(new Uint8Array(64).fill(9)).publicKey;
    assert.notEqual(toHex(await c.helloProof(h.sharedX, h.pairingSecret, h.desktopRaw, h.phoneRaw, other)), v.hello_proof);
});

test('both chains and their keys match the vectors', async () => {
    const h = await handshake();
    const transcript = hex(v.transcript);
    for (const [direction, want] of [
        [c.PHONE_TO_DESKTOP, v.phone_to_desktop],
        [c.DESKTOP_TO_PHONE, v.desktop_to_phone],
    ]) {
        const first = await c.firstChainBits(h.sharedX, hex(v.kem_ss), h.pairingSecret, direction, transcript);
        assert.equal(toHex(first), want.chains[0]);
        for (let n = 0; n < want.chains.length; n++) {
            const chain = await hkdfKey(hex(want.chains[n]));
            assert.equal(toHex(await c.epochKeyBits(chain, direction, n)), want.keys[n]);
            if (n + 1 < want.chains.length) assert.equal(toHex(await c.nextChainBits(chain, direction, n)), want.chains[n + 1]);
        }
    }
});

test('phone states: we seal with send, advance reaches the reference packet, a reflected packet does not open', async () => {
    const { send, recv } = await c.phoneStates(await handshake(), hex(v.kem_ct), hex(v.kem_ss));
    assert.equal(send.epoch, 0);
    let at = send;
    while (at.epoch < v.packet_epoch) at = await c.advance(at);
    assert.equal(toHex(await c.open(at.key, v.packet_epoch, hex(v.packet))), v.packet_inner);
    await assert.rejects(c.open(send.key, 0, hex(v.packet)));
    let back = recv;
    while (back.epoch < v.packet_epoch) back = await c.advance(back);
    await assert.rejects(c.open(back.key, v.packet_epoch, hex(v.packet)));
});

test('the sender rekeys once per interval at most, and remembers when', async () => {
    const { send } = await c.phoneStates(await handshake(), hex(v.kem_ct), hex(v.kem_ss), 0);
    const min = 60 * 1000;
    let state = send;
    const epochs = [];
    for (const t of [0, 4, 5, 9, 10, 60, 61]) {
        state = await c.sendState(state, t * min);
        epochs.push(state.epoch);
    }
    // Long silence: one step only, then the interval counts from there
    assert.deepEqual(epochs, [0, 0, 1, 1, 2, 3, 3]);
    assert.equal(state.since, 60 * min);
    assert.equal(c.REKEY_INTERVAL_MS, 5 * min);
});

test('the receiver opens ahead without moving, drops older epochs and caps the lookahead', async () => {
    const { recv } = await c.phoneStates(await handshake(), hex(v.kem_ct), hex(v.kem_ss));
    // Our recv chain is desktop -> phone: seal test packets with the desktop's side of it
    const at = async (epoch) => {
        let s = recv;
        while (s.epoch < epoch) s = await c.advance(s);
        return s;
    };
    const sealAt = async (epoch) => c.seal((await at(epoch)).key, epoch, hex(v.packet_inner));
    const e2 = await sealAt(2);
    const opened = await c.openFrom(recv, e2, 3);
    assert.equal(toHex(opened.plain), v.packet_inner);
    assert.equal(opened.state.epoch, 2);
    assert.equal(recv.epoch, 0);
    // Accepted at epoch 2: epoch 1 is behind for good
    await assert.rejects(c.openFrom(opened.state, await sealAt(1), 3));
    // Window of 3 epochs: 5 = 2 + 3 opens, 6 does not
    assert.equal(toHex((await c.openFrom(opened.state, await sealAt(5), 3)).plain), v.packet_inner);
    await assert.rejects(c.openFrom(opened.state, await sealAt(6), 3));
    // Forged in a later epoch: throws, nothing moves
    const forged = await sealAt(3);
    forged[forged.length - 1] ^= 1;
    await assert.rejects(c.openFrom(opened.state, forged, 3));
    await assert.rejects(c.openFrom(recv, e2.slice(0, c.MIN_PACKET - 1), 3));
});

test('opens the reference packet and round-trips; the epoch is authenticated', async () => {
    const key = await c.aesKey(hex(v.phone_to_desktop.keys[v.packet_epoch]));
    const packet = hex(v.packet);
    assert.equal(c.packetEpoch(packet), v.packet_epoch);
    assert.equal(toHex(await c.open(key, v.packet_epoch, packet)), v.packet_inner);
    const sealed = await c.seal(key, 7, hex(v.packet_inner));
    assert.equal(c.packetEpoch(sealed), 7);
    assert.equal(toHex(await c.open(key, 7, sealed)), v.packet_inner);
    // Relabelled epoch: the AAD no longer matches
    const relabelled = hex(v.packet);
    relabelled[3] ^= 1;
    await assert.rejects(c.open(key, v.packet_epoch ^ 1, relabelled));
    await assert.rejects(c.open(key, v.packet_epoch + 1, packet));
    const forged = hex(v.packet);
    forged[24] ^= 1;
    await assert.rejects(c.open(key, v.packet_epoch, forged));
    assert.equal(c.packetEpoch(packet.slice(0, c.MIN_PACKET - 1)), null);
});

test('strict base64 lengths', () => {
    const ct = hex(v.kem_ct);
    const b64 = c.toB64(ct);
    assert.equal(b64.length, 2092);
    assert.deepEqual(c.fromB64Exact(b64, c.KEM_KEY_LEN), ct);
    assert.equal(c.fromB64Exact(b64.slice(4), c.KEM_KEY_LEN), null);
    assert.equal(c.fromB64Exact(`${b64}AAAA`, c.KEM_KEY_LEN), null);
    assert.equal(c.fromB64Exact(`!${b64.slice(1)}`, c.KEM_KEY_LEN), null);
    assert.equal(c.fromB64Exact(42, c.KEM_KEY_LEN), null);
});

test('base64url of the QR link', () => {
    const raw = c.fromB64(v.desktop_public);
    assert.equal(b64url(raw).length, 130);
    assert.deepEqual(c.fromB64url(b64url(raw)), raw);
});

test('base64url round trip, no padding', () => {
    for (const len of [1, 2, 3, 16, 97]) {
        const bytes = Uint8Array.from({ length: len }, (_, i) => (i * 37 + 251) % 256);
        assert.equal(c.toB64url(bytes), b64url(bytes));
        assert.deepEqual(c.fromB64url(c.toB64url(bytes)), bytes);
    }
});
