// Audio of one recording on the wire: Opus through WebCodecs when the
// browser has it (about 32 kbit/s instead of 256 kbit/s), else PCM s16le.

import { OP, CODEC, startPayload, packOpus } from './wire.js';
import { toPcm16 } from './audio.js';

const OPUS_BITRATE = 32000;
const FRAME_US = 20000;
// Rates an Opus decoder outputs natively, others go out as PCM
const OPUS_RATES = [8000, 12000, 16000, 24000, 48000];
// At most 100 ms and 1200 bytes of Opus per AUDIO: the relay counts a room as
// PCM once it sees a packet of 1500 bytes or more (server/src/codec_stats.rs)
export const MAX_AUDIO_US = 100000;
export const MAX_AUDIO_BYTES = 1200;
// AudioData waiting in the encoder before push() makes a file wait
const MAX_ENCODE_QUEUE = 32;

function opusConfig(rate) {
    return {
        codec: 'opus',
        sampleRate: rate,
        numberOfChannels: 1,
        bitrate: OPUS_BITRATE,
        opus: { frameDuration: FRAME_US, application: 'voip' },
    };
}

const support = new Map();

/** Whether this browser encodes Opus at this rate (asked once per rate). */
export function opusSupported(rate) {
    if (!support.has(rate)) support.set(rate, probe(rate));
    return support.get(rate);
}

async function probe(rate) {
    if (!OPUS_RATES.includes(rate)) return false;
    if (typeof globalThis.AudioEncoder !== 'function' || typeof globalThis.AudioData !== 'function') return false;
    try {
        return (await globalThis.AudioEncoder.isConfigSupported(opusConfig(rate))).supported === true;
    } catch {
        return false;
    }
}

/** Forgets the probes, for tests. */
export function resetOpusSupport() {
    support.clear();
}

/**
 * One recording: START, AUDIO..., then END or CANCEL, sent in this order
 * through `send(op, payload)` even though Opus packets come out of the
 * encoder later. A recording begins once `after` (the previous recording)
 * has sent everything. `onError` is called if the encoder fails: the
 * recording is cancelled and later ones use PCM.
 */
export class Recording {
    constructor(rate, { send, after = Promise.resolve(), onError = () => {} }) {
        this.rate = rate;
        this.send = send;
        this.onError = onError;
        this.open = true;
        this.failed = false;
        this.encoder = null;
        this.frames = 0;
        this.pending = [];
        this.pendingUs = 0;
        this.pendingBytes = 0;
        this.wake = null;
        this.chain = Promise.resolve(after)
            .catch(() => {})
            .then(() => this.begin())
            .catch((e) => this.fail(e));
    }

    /** Runs `fn` after everything queued so far, an error fails the recording. */
    then(fn) {
        this.chain = this.chain.then(fn).catch((e) => this.fail(e));
        return this.chain;
    }

    async begin() {
        const opus = await opusSupported(this.rate);
        if (opus) this.encoder = this.makeEncoder();
        this.send(OP.START, startPayload(this.rate, opus ? CODEC.OPUS : CODEC.PCM));
    }

    makeEncoder() {
        const encoder = new globalThis.AudioEncoder({
            output: (chunk) => this.onPacket(chunk),
            error: (e) => this.fail(e),
        });
        encoder.configure(opusConfig(this.rate));
        return encoder;
    }

    /** Samples (Float32Array at `rate`). The promise lets a file wait for the encoder. */
    push(samples) {
        if (!this.open || samples.length === 0) return this.chain;
        return this.then(() => this.encode(samples));
    }

    async encode(samples) {
        if (this.failed) return;
        if (this.encoder === null) {
            this.send(OP.AUDIO, toPcm16(samples));
            return;
        }
        const data = new globalThis.AudioData({
            format: 'f32',
            sampleRate: this.rate,
            numberOfFrames: samples.length,
            numberOfChannels: 1,
            timestamp: Math.round((this.frames * 1e6) / this.rate),
            data: samples,
        });
        this.frames += samples.length;
        this.encoder.encode(data);
        data.close();
        while (this.encoder.encodeQueueSize > MAX_ENCODE_QUEUE && !this.failed) {
            await new Promise((resolve) => {
                this.wake = resolve;
                this.encoder.addEventListener('dequeue', resolve, { once: true });
            });
            this.wake = null;
        }
    }

    onPacket(chunk) {
        if (this.failed) return;
        const packet = new Uint8Array(chunk.byteLength);
        chunk.copyTo(packet);
        const us = chunk.duration ?? FRAME_US;
        const full = this.pendingUs + us > MAX_AUDIO_US || this.pendingBytes + 2 + packet.length > MAX_AUDIO_BYTES;
        if (this.pending.length > 0 && full) this.sendPending();
        this.pending.push(packet);
        this.pendingUs += us;
        this.pendingBytes += 2 + packet.length;
    }

    sendPending() {
        if (this.pending.length === 0) return;
        this.send(OP.AUDIO, packOpus(this.pending));
        this.pending = [];
        this.pendingUs = 0;
        this.pendingBytes = 0;
    }

    fail(e) {
        if (this.failed) return;
        this.failed = true;
        // Later recordings go out as PCM
        support.set(this.rate, Promise.resolve(false));
        this.closeEncoder();
        this.wake?.();
        this.onError(e);
    }

    closeEncoder() {
        if (this.encoder !== null && this.encoder.state !== 'closed') this.encoder.close();
        this.pending = [];
    }

    /** Sends the rest, then END (CANCEL if the encoder failed). */
    finish() {
        return this.close(async () => {
            if (this.encoder !== null && !this.failed) {
                try {
                    await this.encoder.flush();
                } catch (e) {
                    this.fail(e);
                }
                this.sendPending();
                this.closeEncoder();
            }
            await this.send(this.failed ? OP.CANCEL : OP.END);
        });
    }

    /** Drops the recording on both sides. */
    cancel() {
        return this.close(async () => {
            this.closeEncoder();
            this.send(OP.CANCEL);
        });
    }

    /** Stops without a word: the next START makes the desktop drop it. */
    abandon() {
        return this.close(async () => this.closeEncoder());
    }

    close(last) {
        if (!this.open) return this.chain;
        this.open = false;
        return this.then(last);
    }
}
