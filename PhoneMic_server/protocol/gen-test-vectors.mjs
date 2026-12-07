// Regenerates the `crypto` section of test-vectors.json from fixed inputs,
// after any crypto change or protocol version bump (the HKDF salt contains the
// version and the suite). Uses Node crypto and the phone's own vendored
// ML-KEM-1024, so the Rust tests check aws-lc-rs against it:
//   node protocol/gen-test-vectors.mjs protocol/test-vectors.json
// Fixed inputs: P-384 scalars 0x01 * 48 (desktop) and 0x02 * 48 (phone),
// pairing secret 0x03 * 32, ML-KEM seed 0x04 * 64 and message 0x05 * 32,
// IV 0x0a * 12, packet sealed phone -> desktop at epoch 2.
import { readFileSync, writeFileSync } from 'node:fs';
import c from 'node:crypto';
import { ml_kem1024 } from '../server/static/noble-ml-kem1024.js';

const path = process.argv[2];
const v = JSON.parse(readFileSync(path, 'utf8'));
const src = readFileSync(new URL('src/lib.rs', import.meta.url), 'utf8');
const version = src.match(/protocol_version \{\s*\(\) => \{\s*"([^"]+)"/)[1];
const suite = src.match(/suite \{\s*\(\) => \{\s*"([^"]+)"/)[1];
const SALT = `Plumed-RemoteMic-${version}|${suite}`;
const EPOCHS = 3;

const fill = (n, b) => Buffer.alloc(n, b);
const hex = (b) => Buffer.from(b).toString('hex');
const hkdf = (salt, ikm, info) => Buffer.from(c.hkdfSync('sha256', ikm, salt, info, 32));
const sha256 = (...parts) => c.createHash('sha256').update(Buffer.concat(parts)).digest();

const ecdh = (scalar) => {
    const k = c.createECDH('secp384r1');
    k.setPrivateKey(scalar);
    return k;
};
const desktop = ecdh(fill(48, 1));
const phone = ecdh(fill(48, 2));
const desktopPub = desktop.getPublicKey();
const phonePub = phone.getPublicKey();
const sharedX = desktop.computeSecret(phonePub);
const secret = fill(32, 3);

const kem = ml_kem1024.keygen(fill(64, 4));
const { cipherText: ct, sharedSecret: ss } = ml_kem1024.encapsulate(kem.publicKey, fill(32, 5));

const proof = hkdf(SALT, Buffer.concat([sharedX, secret]), Buffer.concat([Buffer.from('hello-proof'), desktopPub, phonePub, sha256(kem.publicKey)]));
const transcript = sha256(desktopPub, phonePub, kem.publicKey, ct);
const ikm = Buffer.concat([sharedX, ss, secret]);

/** chain_0 then chain_{n+1} = HKDF(chain_n), key_n = HKDF(chain_n), as hex. */
function direction(label) {
    const chains = [hkdf(SALT, ikm, Buffer.concat([Buffer.from(label), transcript]))];
    for (let n = 0; n + 1 < EPOCHS; n++) chains.push(hkdf('', chains[n], `${SALT}|${label}|chain|${n}`));
    const keys = chains.map((chain, n) => hkdf('', chain, `${SALT}|${label}|${n}`));
    return { chains: chains.map(hex), keys: keys.map(hex) };
}
const p2d = direction('phone-to-desktop');
const d2p = direction('desktop-to-phone');

const inner = '0000000000000001020000ff7f0080';
const epoch = 2;
const epochBytes = Buffer.alloc(4);
epochBytes.writeUInt32BE(epoch);
const iv = fill(12, 0x0a);
const cipher = c.createCipheriv('aes-256-gcm', Buffer.from(p2d.keys[epoch], 'hex'), iv);
cipher.setAAD(epochBytes);
const sealed = Buffer.concat([cipher.update(Buffer.from(inner, 'hex')), cipher.final(), cipher.getAuthTag()]);

const fingerprint = hex(sha256(desktopPub, phonePub).subarray(0, 8))
    .toUpperCase()
    .match(/.{4}/g)
    .join('-');

v.protocol_version = version;
v.crypto = {
    hkdf_salt: SALT,
    desktop_scalar: hex(fill(48, 1)),
    phone_scalar: hex(fill(48, 2)),
    desktop_public: desktopPub.toString('base64'),
    phone_public: phonePub.toString('base64'),
    shared_x: hex(sharedX),
    pairing_secret: hex(secret),
    kem_seed: hex(fill(64, 4)),
    kem_message: hex(fill(32, 5)),
    kem_ek: hex(kem.publicKey),
    kem_dk: hex(kem.secretKey),
    kem_ct: hex(ct),
    kem_ss: hex(ss),
    hello_proof: hex(proof),
    transcript: hex(transcript),
    phone_to_desktop: p2d,
    desktop_to_phone: d2p,
    packet_epoch: epoch,
    packet_inner: inner,
    packet: hex(Buffer.concat([epochBytes, iv, sealed])),
    fingerprint,
};
writeFileSync(path, JSON.stringify(v, null, 2) + '\n');
