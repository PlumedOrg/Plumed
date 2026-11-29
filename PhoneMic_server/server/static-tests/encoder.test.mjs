import { test, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { Recording, resetOpusSupport, MAX_AUDIO_BYTES } from '../static/encoder.js';
import { OP, CODEC } from '../static/wire.js';

/** Fake WebCodecs: one 20 ms packet of `packetBytes` per 320 samples (16 kHz), delivered later. */
const fake = { probes: 0, encoders: [] };

function installFakeOpus({
    supported = true,
    probeThrows = false,
    packetBytes = 80,
    failOnEncode = false,
    failOnFlush = false,
    withDuration = true,
} = {}) {
    fake.probes = 0;
    fake.encoders = [];
    const packet = () => ({
        byteLength: packetBytes,
        duration: withDuration ? 20000 : undefined,
        copyTo: (b) => b.fill(7),
    });
    globalThis.AudioData = class {
        constructor(init) {
            this.numberOfFrames = init.numberOfFrames;
        }
        close() {}
    };
    globalThis.AudioEncoder = class extends EventTarget {
        static async isConfigSupported(config) {
            fake.probes++;
            if (probeThrows) throw new Error('no opus');
            return { supported, config };
        }
        constructor({ output, error }) {
            super();
            this.output = output;
            this.error = error;
            this.state = 'unconfigured';
            this.encodeQueueSize = 0;
            this.buffered = 0;
            this.work = Promise.resolve();
            fake.encoders.push(this);
        }
        configure() {
            this.state = 'configured';
        }
        encode(data) {
            if (failOnEncode) {
                setTimeout(() => this.error(new Error('boom')));
                return;
            }
            this.buffered += data.numberOfFrames;
            const packets = Math.floor(this.buffered / 320);
            this.buffered %= 320;
            this.work = this.work.then(async () => {
                await new Promise((r) => setTimeout(r));
                for (let i = 0; i < packets && this.state !== 'closed'; i++) {
                    this.output(packet());
                }
            });
        }
        async flush() {
            await this.work;
            if (failOnFlush) throw new Error('flush failed');
            if (this.buffered > 0) this.output(packet());
            this.buffered = 0;
        }
        close() {
            this.state = 'closed';
        }
    };
}

function removeFakeOpus() {
    delete globalThis.AudioEncoder;
    delete globalThis.AudioData;
}

function wire() {
    const sent = [];
    return { sent, send: (op, payload = new Uint8Array(0)) => sent.push({ op, payload }) };
}

beforeEach(() => {
    resetOpusSupport();
    removeFakeOpus();
});

test('without WebCodecs a recording is PCM, as before', async () => {
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    r.push(new Float32Array(1600));
    await r.finish();
    assert.deepEqual(
        sent.map((s) => s.op),
        [OP.START, OP.AUDIO, OP.END],
    );
    assert.deepEqual([...sent[0].payload], [0, 0, 0x3e, 0x80, CODEC.PCM]);
    assert.equal(sent[1].payload.length, 3200);
});

test('Opus packets go out at most 100 ms and MAX_AUDIO_BYTES per AUDIO, END after the flush', async () => {
    installFakeOpus();
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    // 1 s plus a partial frame
    for (let i = 0; i < 10; i++) r.push(new Float32Array(1600));
    r.push(new Float32Array(100));
    await r.finish();
    assert.equal(sent[0].op, OP.START);
    assert.equal(sent[0].payload[4], CODEC.OPUS);
    assert.equal(sent.at(-1).op, OP.END);
    const audio = sent.slice(1, -1);
    assert.ok(audio.every((s) => s.op === OP.AUDIO));
    // 51 packets of 20 ms (the partial frame is flushed): 5 per AUDIO
    const packets = audio.map((s) => s.payload.length / 82);
    assert.deepEqual(packets, [5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 1]);
    assert.ok(audio.every((s) => s.payload.length <= MAX_AUDIO_BYTES));
});

test('large packets are split by bytes too', async () => {
    installFakeOpus({ packetBytes: 500 });
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    r.push(new Float32Array(3200));
    await r.finish();
    const audio = sent.filter((s) => s.op === OP.AUDIO);
    assert.ok(audio.every((s) => s.payload.length <= MAX_AUDIO_BYTES));
    assert.equal(audio.reduce((n, s) => n + s.payload.length, 0), 10 * 502);
});

test('a rate Opus does not decode natively stays PCM', async () => {
    installFakeOpus();
    const { sent, send } = wire();
    const r = new Recording(11025, { send });
    await r.finish();
    assert.equal(sent[0].payload[4], CODEC.PCM);
});

test('the next recording waits for the previous one to be flushed', async () => {
    installFakeOpus();
    const { sent, send } = wire();
    const first = new Recording(16000, { send });
    first.push(new Float32Array(3200));
    const done = first.finish();
    const second = new Recording(16000, { send, after: done });
    second.push(new Float32Array(3200));
    await second.finish();
    const ops = sent.map((s) => s.op);
    const firstEnd = ops.indexOf(OP.END);
    assert.equal(ops.lastIndexOf(OP.START), firstEnd + 1);
    assert.deepEqual(ops.filter((op) => op !== OP.AUDIO), [OP.START, OP.END, OP.START, OP.END]);
});

test('cancel and abandon drop what the encoder still holds', async () => {
    installFakeOpus();
    const { sent, send } = wire();
    const cancelled = new Recording(16000, { send });
    cancelled.push(new Float32Array(3200));
    await cancelled.cancel();
    assert.deepEqual(
        sent.map((s) => s.op),
        [OP.START, OP.CANCEL],
    );
    sent.length = 0;
    const abandoned = new Recording(16000, { send });
    abandoned.push(new Float32Array(3200));
    await abandoned.abandon();
    assert.deepEqual(
        sent.map((s) => s.op),
        [OP.START],
    );
});

test('an encoder failure cancels the recording and later ones use PCM', async () => {
    installFakeOpus({ failOnEncode: true });
    const { sent, send } = wire();
    const errors = [];
    const r = new Recording(16000, { send, onError: (e) => errors.push(e.message) });
    r.push(new Float32Array(1600));
    await new Promise((resolve) => setTimeout(resolve, 5));
    await r.finish();
    assert.deepEqual(errors, ['boom']);
    assert.deepEqual(
        sent.map((s) => s.op),
        [OP.START, OP.CANCEL],
    );
    sent.length = 0;
    const next = new Recording(16000, { send, after: Promise.reject(new Error('ignored')) });
    next.push(new Float32Array(1600));
    await next.finish();
    assert.equal(sent[0].payload[4], CODEC.PCM);
    assert.equal(sent.at(-1).op, OP.END);
});

test('an unsupported or failing Opus probe gives PCM', async () => {
    for (const options of [{ supported: false }, { probeThrows: true }]) {
        resetOpusSupport();
        installFakeOpus(options);
        const { sent, send } = wire();
        const r = new Recording(16000, { send });
        r.push(new Float32Array(160));
        await r.finish();
        assert.equal(sent[0].payload[4], CODEC.PCM, JSON.stringify(options));
        assert.equal(sent[1].payload.length, 320);
    }
});

test('AudioEncoder without AudioData gives PCM', async () => {
    installFakeOpus();
    delete globalThis.AudioData;
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    await r.finish();
    assert.equal(sent[0].payload[4], CODEC.PCM);
    assert.equal(fake.probes, 0);
});

test('the browser is asked once per rate', async () => {
    installFakeOpus();
    const { send } = wire();
    for (const rate of [16000, 16000, 48000, 16000]) await new Recording(rate, { send }).finish();
    assert.equal(fake.probes, 2);
});

test('PCM samples are clamped s16le, one AUDIO per push', async () => {
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    r.push(Float32Array.from([0, 1, -1, 2]));
    r.push(Float32Array.from([0.5]));
    await r.finish();
    const audio = sent.filter((s) => s.op === OP.AUDIO).map((s) => [...s.payload]);
    assert.deepEqual(audio, [[0, 0, 0xff, 0x7f, 0x00, 0x80, 0xff, 0x7f], [0xff, 0x3f]]);
});

test('empty pushes and pushes after the end send nothing', async () => {
    for (const options of [null, {}]) {
        resetOpusSupport();
        removeFakeOpus();
        if (options !== null) installFakeOpus(options);
        const { sent, send } = wire();
        const r = new Recording(16000, { send });
        r.push(new Float32Array(0));
        const done = r.finish();
        r.push(new Float32Array(1600));
        await done;
        await r.push(new Float32Array(1600));
        assert.deepEqual(
            sent.map((s) => s.op),
            [OP.START, OP.END],
        );
    }
});

test('a flush failure cancels the recording and later ones use PCM', async () => {
    installFakeOpus({ failOnFlush: true });
    const { sent, send } = wire();
    const errors = [];
    const r = new Recording(16000, { send, onError: (e) => errors.push(e.message) });
    r.push(new Float32Array(3200));
    await r.finish();
    assert.deepEqual(errors, ['flush failed']);
    // Packets that came out before the failure are dropped with the recording
    assert.deepEqual(
        sent.map((s) => s.op).filter((op) => op !== OP.AUDIO),
        [OP.START, OP.CANCEL],
    );
    sent.length = 0;
    await new Recording(16000, { send }).finish();
    assert.equal(sent[0].payload[4], CODEC.PCM);
});

test('a packet without a duration counts as 20 ms', async () => {
    installFakeOpus({ withDuration: false });
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    r.push(new Float32Array(16000));
    await r.finish();
    const packets = sent.filter((s) => s.op === OP.AUDIO).map((s) => s.payload.length / 82);
    assert.deepEqual(packets, [5, 5, 5, 5, 5, 5, 5, 5, 5, 5]);
});

test('a packet larger than MAX_AUDIO_BYTES still goes out, alone', async () => {
    installFakeOpus({ packetBytes: MAX_AUDIO_BYTES + 100 });
    const { sent, send } = wire();
    const r = new Recording(16000, { send });
    r.push(new Float32Array(960));
    await r.finish();
    const audio = sent.filter((s) => s.op === OP.AUDIO).map((s) => s.payload.length);
    assert.deepEqual(audio, [MAX_AUDIO_BYTES + 102, MAX_AUDIO_BYTES + 102, MAX_AUDIO_BYTES + 102]);
});

test('push waits while the encoder queue is full', async () => {
    installFakeOpus();
    const { send } = wire();
    const r = new Recording(16000, { send });
    await r.push(new Float32Array(320));
    const encoder = fake.encoders[0];
    encoder.encodeQueueSize = 100;
    let pushed = false;
    const waiting = r.push(new Float32Array(320)).then(() => (pushed = true));
    await new Promise((resolve) => setTimeout(resolve, 5));
    assert.equal(pushed, false);
    encoder.encodeQueueSize = 0;
    encoder.dispatchEvent(new Event('dequeue'));
    await waiting;
    assert.equal(pushed, true);
    await r.finish();
});

test('an Opus AUDIO frame stays under the size the relay counts as PCM', () => {
    // Relay frame: IV(12) || seq(8) || op(1) || payload || tag(16), compared
    // with PCM_MIN_PACKET (1500) in server/src/codec_stats.rs; the smallest
    // live PCM chunk (2730 bytes) stays above it
    const overhead = 12 + 8 + 1 + 16;
    assert.ok(MAX_AUDIO_BYTES + overhead < 1500);
    assert.ok(2730 + overhead >= 1500);
});
