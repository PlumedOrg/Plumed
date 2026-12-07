// Phone page of the Plumed remote microphone.
//
// The QR code opens {origin}/#{room}.{phone secret}.{desktop public key}.{pairing secret}.
// The phone sends its own P-384 public key, its ML-KEM-1024 key, its inbox
// tag and a proof that it read the pairing secret in a "hello", the desktop
// user confirms with a click, the desktop answers with its ML-KEM ciphertext
// (in clear) then every frame is AES-GCM encrypted:
// epoch || IV || AES-GCM(seq || op || payload). The relay never sees the keys.

import { OP, sealInner, openInner, parseRoom, parseAck } from './wire.js';
import { ml_kem1024 } from './noble-ml-kem1024.js';
import { Outbox } from './outbox.js';
import * as crypto from './crypto.js';
import { Relay } from './relay.js';
import { Capture, decodeFile, FileTooLarge, TARGET_RATE } from './audio.js';
import { Recording } from './encoder.js';
import { Vad } from './vad.js';
import * as store from './store.js';
import { t, setLang, applyStatic } from './i18n.js';

const PUSH_TO_TALK_MS = 500;
// The desktop keeps at most 19.2M samples per recording (20 min at 16 kHz)
const MAX_UTTERANCE_SECONDS = 20 * 60;
const FILE_CHUNK_SAMPLES = TARGET_RATE;
const MODE_KEY = 'plumed-mode';

const $ = (id) => document.getElementById(id);

/** Everything the page shows, rendered again on a language change. */
const ui = { view: 'loading', error: null, state: 'state_idle', notice: null };

const session = {
    relay: null,
    // Random name of the inbox this phone polls
    inbox: null,
    // Chain states of each direction (crypto.chainState), kept in IndexedDB once bound (store.js)
    send: null,
    recv: null,
    // While pairing: what the keys derive from, and our ML-KEM secret key
    // {sharedX, pairingSecret, desktopRaw, phoneRaw, ek, dk, ct}
    pairing: null,
    // The private room once bound: {room, secret}
    room: null,
    expiresAt: 0,
    // Our public key while pairing: the desktop's answers name the phone they are for
    publicB64: null,
    bound: false,
    seqOut: 0,
    // Stored upper bound of seqOut (store.SEQ_BLOCK)
    seqLimit: 0,
    seqIn: 0,
    chain: Promise.resolve(),
    // Sent packets the desktop has not acknowledged yet
    outbox: new Outbox(),
};

const RESEND_CHECK_MS = 1000;

const rec = {
    // Hands-free by default: only speech leaves the phone, which saves bandwidth
    mode: localStorage.getItem(MODE_KEY) === 'manual' ? 'manual' : 'handsfree',
    capture: null,
    opening: false,
    // manual: an utterance is open; hands-free: the mic is listening
    active: false,
    paused: false,
    vad: null,
    // The recording being sent (encoder.js), and what the last one has left to send
    recording: null,
    tail: Promise.resolve(),
    samples: 0,
    sendingFile: false,
    pressedAt: 0,
    stopOnRelease: false,
};

// ---------------------------------------------------------------- rendering

function render() {
    applyStatic();
    for (const view of ['loading', 'error', 'pairing', 'connected']) $(`view-${view}`).hidden = ui.view !== view;
    $('error-text').textContent = ui.error === null ? '' : t(ui.error.key, ui.error.vars);
    $('mode-manual').setAttribute('aria-pressed', String(rec.mode === 'manual'));
    $('mode-handsfree').setAttribute('aria-pressed', String(rec.mode === 'handsfree'));
    $('mode-hint').textContent = t(rec.mode === 'manual' ? 'hint_manual' : 'hint_handsfree');
    const labels = rec.mode === 'manual' ? ['main_start', 'main_stop'] : ['main_listen', 'main_stop_listening'];
    $('main').textContent = t(labels[rec.active ? 1 : 0]);
    $('main').classList.toggle('on', rec.active && !rec.paused);
    $('pause').hidden = !rec.active;
    $('pause').textContent = t(rec.paused ? 'resume' : 'pause');
    $('state').textContent = t(ui.state);
    $('notice').textContent = ui.notice === null ? '' : t(ui.notice.key, ui.notice.vars);
    $('notice').hidden = ui.notice === null;
}

function show(view) {
    ui.view = view;
    render();
}

function setState(state) {
    ui.state = state;
    render();
}

function notice(key, vars = {}) {
    ui.notice = { key, vars };
    render();
}

/** Terminal error: everything stops, the user has to scan a new QR code. */
function fail(key, vars = {}) {
    store.clear();
    stopMic();
    session.relay?.stop();
    ui.error = { key, vars };
    show('error');
}

function showLevel(db) {
    const percent = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
    $('level-fill').style.width = `${percent}%`;
}

// ----------------------------------------------------------------- session

// Epochs a desktop packet may be ahead of the last one accepted: the desktop
// rekeys at most once per interval, for a session that lives LIFETIME_MS (144)
const MAX_EPOCH_AHEAD = store.LIFETIME_MS / crypto.REKEY_INTERVAL_MS;

/** Encrypts and queues one frame. Chained so the sequence numbers leave in order. */
function sendOp(op, payload) {
    session.chain = session.chain.then(async () => {
        session.seqOut += 1;
        if (session.seqOut > session.seqLimit) {
            session.seqLimit = session.seqOut + store.SEQ_BLOCK;
            await persist();
        }
        // Rekey: stored before the first packet of the new epoch leaves, so a
        // reload never seals under an epoch the desktop already left behind
        const send = await crypto.sendState(session.send, Date.now());
        if (send !== session.send) {
            session.send = send;
            await persist();
        }
        const packet = await crypto.seal(session.send.key, session.send.epoch, sealInner(session.seqOut, op, payload));
        session.outbox.add(session.seqOut, packet, Date.now());
        session.relay.send([{ binary: packet }]);
    });
    return session.chain;
}

async function onFrames(frames) {
    for (const frame of frames) {
        if (frame.text !== undefined) {
            await onText(frame.text);
            continue;
        }
        if (session.recv === null) continue; // no ML-KEM ciphertext yet
        let opened;
        try {
            opened = await crypto.openFrom(session.recv, frame.binary, MAX_EPOCH_AHEAD);
        } catch {
            continue; // for another phone of the same room, or forged
        }
        const inner = openInner(opened.plain);
        if (inner === null || inner.seq <= session.seqIn) continue; // replayed
        session.seqIn = inner.seq;
        // Accepted: older epochs no longer open
        session.recv = opened.state;
        if (session.bound) persist();
        switch (inner.op) {
            case OP.BOUND:
                if (!session.bound) bind(parseRoom(inner.payload));
                break;
            case OP.ACK: {
                const seq = parseAck(inner.payload);
                if (seq !== null) session.outbox.ack(seq);
                break;
            }
            case OP.RECEIVED:
                setState('state_received');
                break;
            case OP.DENIED:
                if (!session.bound) fail('denied');
                break;
            case OP.REPLACED:
                fail('replaced');
                break;
            default:
                break;
        }
    }
}

/** The unencrypted answers: the desktop's ML-KEM ciphertext, or our hello used an old QR code. */
async function onText(text) {
    if (session.bound) return;
    let msg;
    try {
        msg = JSON.parse(text);
    } catch {
        return;
    }
    if (msg.to !== session.publicB64) return; // for another phone of the room
    switch (msg.type) {
        case 'stale':
            fail('stale');
            break;
        case 'kem':
            await onKem(msg.ct);
            break;
        default:
            break;
    }
}

function parseLink() {
    const parts = location.hash.replace(/^#/, '').split('.');
    if (parts.length !== 4 || parts.some((p) => p.length === 0)) return null;
    let link;
    try {
        link = {
            room: parts[0],
            secret: parts[1],
            desktopRaw: crypto.fromB64url(parts[2]),
            pairingSecret: crypto.fromB64url(parts[3]),
        };
    } catch {
        return null;
    }
    // Curve membership is checked by the ECDH itself
    if (link.desktopRaw.length !== crypto.PUBLIC_KEY_LEN || link.desktopRaw[0] !== 4) return null;
    return link;
}

async function pair(desktopRaw, pairingSecret) {
    const mine = await crypto.generateKeyPair();
    const sharedX = await crypto.sharedSecret(mine.privateKey, desktopRaw);
    const kem = ml_kem1024.keygen();
    session.pairing = { sharedX, pairingSecret, desktopRaw, phoneRaw: mine.publicRaw, ek: kem.publicKey, dk: kem.secretKey, ct: null };
    const proof = await crypto.helloProof(sharedX, pairingSecret, desktopRaw, mine.publicRaw, kem.publicKey);
    session.publicB64 = crypto.toB64(mine.publicRaw);
    const hello = {
        type: 'hello',
        key: session.publicB64,
        to: crypto.toB64(desktopRaw),
        inbox: session.inbox,
        proof: crypto.toB64url(proof),
        ek: crypto.toB64(kem.publicKey),
    };
    session.relay.send([{ text: JSON.stringify(hello) }]);
    show('pairing');
}

/**
 * The desktop's ML-KEM ciphertext, sent in clear before BOUND or DENIED (and
 * again with each resent BOUND): derives the keys. Anyone in the room could
 * send a forged one, which only makes the next BOUND fail to open (the proof
 * already authenticated our hello), so the latest distinct ciphertext wins.
 */
async function onKem(ctB64) {
    const p = session.pairing;
    const ct = crypto.fromB64Exact(ctB64, crypto.KEM_KEY_LEN);
    if (p === null || ct === null || (p.ct !== null && ct.every((b, i) => b === p.ct[i]))) return;
    let kemSecret;
    try {
        kemSecret = ml_kem1024.decapsulate(ct, p.dk);
    } catch {
        return;
    }
    p.ct = ct;
    Object.assign(session, await crypto.phoneStates(p, ct, kemSecret));
}

/**
 * The desktop confirmed us and named a private room, known only to this
 * phone: leave the room of the QR code (anyone who saw the code can crowd it)
 * and talk through the private one from now on.
 */
function bind(room) {
    if (room === null) return fail('closed');
    session.bound = true;
    // The handshake secrets are no longer needed
    session.pairing = null;
    session.room = room;
    session.expiresAt = Date.now() + store.LIFETIME_MS;
    session.seqLimit = session.seqOut + store.SEQ_BLOCK;
    persist();
    session.relay.stop();
    openRelay(room.room, room.secret);
    showConnected();
}

/** Saves the bound session; the stored seqOut is the limit, ahead of every number sent. */
function persist() {
    if (session.room === null) return Promise.resolve();
    return store.save({
        room: session.room.room,
        secret: session.room.secret,
        inbox: session.inbox,
        keys: {
            send: { epoch: session.send.epoch, chain: session.send.chain, since: session.send.since },
            recv: { epoch: session.recv.epoch, chain: session.recv.chain },
        },
        seqOut: session.seqLimit,
        seqIn: session.seqIn,
        expiresAt: session.expiresAt,
    });
}

/** No QR link in the address: a reload, picks up the stored session if it has not expired. */
async function resume() {
    const record = await store.load();
    if (!store.resumable(record, Date.now())) return fail('no_link');
    Object.assign(session, {
        inbox: record.inbox,
        send: {
            ...(await crypto.chainState(crypto.PHONE_TO_DESKTOP, record.keys.send.epoch, record.keys.send.chain)),
            since: record.keys.send.since,
        },
        recv: await crypto.chainState(crypto.DESKTOP_TO_PHONE, record.keys.recv.epoch, record.keys.recv.chain),
        room: { room: record.room, secret: record.secret },
        expiresAt: record.expiresAt,
        bound: true,
        seqOut: record.seqOut,
        seqIn: record.seqIn,
        seqLimit: record.seqOut + store.SEQ_BLOCK,
    });
    // Reserve the next block before sending anything
    await persist();
    openRelay(record.room, record.secret);
    showConnected();
}

function openRelay(room, secret) {
    session.relay = new Relay(room, secret, session.inbox, {
        onFrames,
        onClosed: () => fail('closed'),
        onOnline: (online) => {
            $('banner').hidden = online;
        },
    });
    session.relay.start();
}

/** What the desktop did not acknowledge in time leaves again, once our own queue is empty. */
setInterval(() => {
    if (!session.bound || session.relay === null || session.relay.queue.length > 0) return;
    // One envelope each: together they could exceed the relay's body cap
    for (const binary of session.outbox.due(Date.now())) session.relay.send([{ binary }]);
}, RESEND_CHECK_MS);

function showConnected() {
    show('connected');
    keepAwake();
}

async function start() {
    render();
    const link = parseLink();
    // The room secret leaves the address bar (and the tab history) once read
    history.replaceState(null, '', location.pathname);
    if (globalThis.crypto?.subtle === undefined) return fail('unsupported');
    if (link === null) return resume();
    // A new QR code replaces any stored session
    await store.clear();
    session.inbox = crypto.toB64url(globalThis.crypto.getRandomValues(new Uint8Array(16)));
    openRelay(link.room, link.secret);
    await pair(link.desktopRaw, link.pairingSecret);
}

// --------------------------------------------------------------- recording

/** The promise lets a file wait for the encoder. */
function sendAudio(samples) {
    if (rec.recording === null) return Promise.resolve();
    rec.samples += samples.length;
    return rec.recording.push(samples);
}

function beginUtterance(rate) {
    rec.samples = 0;
    // An unfinished recording is dropped by the desktop when this one starts
    endUtterance('abandon');
    rec.recording = new Recording(rate, {
        send: sendOp,
        after: rec.tail,
        onError: (e) => notice('encoder_error', { error: e instanceof Error ? e.message : String(e) }),
    });
}

/** how: 'finish' (END), 'cancel' (CANCEL) or 'abandon' (nothing sent). */
function endUtterance(how) {
    if (rec.recording !== null) {
        rec.tail = rec.recording[how]();
        rec.recording = null;
    }
    return rec.tail;
}

function onChunk(samples) {
    if (rec.paused || !rec.active) return;
    if (rec.mode === 'manual') {
        rec.vad.push(samples);
        showLevel(rec.vad.levelDb);
        sendAudio(samples);
        if (rec.samples >= MAX_UTTERANCE_SECONDS * rec.capture.rate) stopManual();
        return;
    }
    for (const event of rec.vad.push(samples)) onVadEvent(event);
    showLevel(rec.vad.levelDb);
}

function onVadEvent(event) {
    switch (event.type) {
        case 'start':
            beginUtterance(rec.capture.rate);
            sendAudio(event.samples);
            setState('state_speech');
            break;
        case 'audio':
            sendAudio(event.samples);
            break;
        case 'end':
            endUtterance('finish');
            setState('state_listening');
            break;
        case 'cancel':
            endUtterance('cancel');
            setState('state_listening');
            break;
        default:
            break;
    }
}

async function openMic() {
    if (rec.capture !== null) return true;
    rec.opening = true;
    try {
        rec.capture = await Capture.open(onChunk);
        // In manual mode the VAD only measures the level for the meter
        rec.vad = new Vad(rec.capture.rate);
        return true;
    } catch (e) {
        notice('mic_error', { error: e instanceof Error ? e.message : String(e) });
        return false;
    } finally {
        rec.opening = false;
    }
}

function closeMic() {
    if (rec.mode === 'handsfree' && rec.vad !== null) rec.vad.flush().forEach(onVadEvent);
    rec.capture?.close();
    rec.capture = null;
    showLevel(-100);
}

function stopMic() {
    closeMic();
    rec.active = false;
    rec.paused = false;
}

async function startManual() {
    if (!(await openMic())) return;
    beginUtterance(rec.capture.rate);
    rec.active = true;
    setState('state_recording');
}

function stopManual() {
    if (!rec.active) return;
    endUtterance('finish');
    stopMic();
    setState('state_idle');
}

async function startListening() {
    if (!(await openMic())) return;
    rec.active = true;
    setState('state_listening');
}

function stopListening() {
    stopMic();
    setState('state_idle');
}

function onPress() {
    if (rec.sendingFile || rec.opening) return;
    rec.pressedAt = performance.now();
    rec.stopOnRelease = rec.active;
    if (rec.active) return;
    if (rec.mode === 'manual') startManual();
    else startListening();
}

function onRelease() {
    if (!rec.active && !rec.opening) return;
    const held = performance.now() - rec.pressedAt >= PUSH_TO_TALK_MS;
    // A tap toggles; holding the button is push-to-talk (manual mode only)
    if (rec.stopOnRelease || (held && rec.mode === 'manual')) {
        if (rec.mode === 'manual') stopManual();
        else stopListening();
    }
}

async function togglePause() {
    if (!rec.active) return;
    if (rec.paused) {
        rec.paused = false;
        if (!(await openMic())) rec.paused = true;
    } else {
        // Hands-free: closing the mic also ends the utterance in progress
        closeMic();
        rec.paused = true;
    }
    setState(rec.paused ? 'state_paused' : rec.mode === 'manual' ? 'state_recording' : 'state_listening');
}

function setMode(mode) {
    if (rec.mode === mode) return;
    if (rec.active) {
        if (rec.mode === 'manual') stopManual();
        else stopListening();
    }
    rec.mode = mode;
    localStorage.setItem(MODE_KEY, mode);
    render();
}

function fileErrorKey(e) {
    if (e instanceof FileTooLarge) return 'file_too_large';
    if (e instanceof RangeError) return 'file_too_long';
    return 'file_error';
}

async function sendFile(file) {
    if (rec.active || rec.sendingFile) return notice('busy');
    rec.sendingFile = true;
    setState('state_sending_file');
    try {
        const samples = await decodeFile(file, MAX_UTTERANCE_SECONDS);
        beginUtterance(TARGET_RATE);
        for (let at = 0; at < samples.length; at += FILE_CHUNK_SAMPLES) {
            await sendAudio(samples.subarray(at, at + FILE_CHUNK_SAMPLES));
        }
        await endUtterance('finish');
        setState('state_idle');
    } catch (e) {
        setState('state_idle');
        notice(fileErrorKey(e));
    } finally {
        rec.sendingFile = false;
    }
}

// ---------------------------------------------------------- screen wake lock

let wakeLock = null;

/** Keeps the screen on while connected: a sleeping phone stops the mic. */
async function keepAwake() {
    if (!('wakeLock' in navigator)) return notice('no_wakelock');
    if (document.visibilityState !== 'visible' || (wakeLock !== null && !wakeLock.released)) return;
    try {
        wakeLock = await navigator.wakeLock.request('screen');
    } catch {
        // Refused (battery saver): the page still works while the screen is on
    }
}

document.addEventListener('visibilitychange', () => {
    // The lock is released when the page is hidden, take it again on return
    if (ui.view === 'connected') keepAwake();
});

// ------------------------------------------------------------------ wiring

$('main').addEventListener('pointerdown', (e) => {
    e.preventDefault();
    onPress();
});
$('main').addEventListener('pointerup', onRelease);
$('main').addEventListener('pointercancel', onRelease);
$('main').addEventListener('contextmenu', (e) => e.preventDefault());
$('pause').addEventListener('click', togglePause);
$('mode-manual').addEventListener('click', () => setMode('manual'));
$('mode-handsfree').addEventListener('click', () => setMode('handsfree'));
$('file').addEventListener('change', (e) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (file !== undefined) sendFile(file);
});
for (const button of document.querySelectorAll('[data-lang]')) {
    button.addEventListener('click', () => {
        setLang(button.dataset.lang);
        render();
    });
}

start();
