// @vitest-environment jsdom
// Plumed fork test (written with Mistral Vibe): the session popup starts the
// connection by itself when it opens on a stopped, error-free session, once
// the first state is known, and never restarts it afterwards.
import { describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';
import { RemoteMicSnapshot } from '../remote-mic.types';
import { useAutoConnect } from './use-auto-connect';

const snapshot = (overrides: Partial<RemoteMicSnapshot>): RemoteMicSnapshot => ({
    status: 'stopped',
    qr: null,
    link: null,
    relay: null,
    fingerprint: null,
    error: null,
    error_params: null,
    update_app: false,
    warning: null,
    ...overrides,
});

const session = (loaded: boolean, snap: RemoteMicSnapshot, start: () => void) => ({
    loaded,
    snapshot: snap,
    start,
});

describe('useAutoConnect', () => {
    it('starts the connection when the popup opens on a stopped, error-free session', () => {
        const start = vi.fn();
        renderHook((s) => useAutoConnect(s), { initialProps: session(true, snapshot({}), start) });
        expect(start).toHaveBeenCalledTimes(1);
    });

    it('waits for the first known state before deciding', () => {
        const start = vi.fn();
        const { rerender } = renderHook((s) => useAutoConnect(s), {
            initialProps: session(false, snapshot({}), start),
        });
        expect(start).not.toHaveBeenCalled();
        rerender(session(true, snapshot({}), start));
        expect(start).toHaveBeenCalledTimes(1);
    });

    it('does not start on a stopped session with an error (the button retries)', () => {
        const start = vi.fn();
        renderHook((s) => useAutoConnect(s), {
            initialProps: session(true, snapshot({ error: 'Relay unreachable' }), start),
        });
        expect(start).not.toHaveBeenCalled();
    });

    it('does not start when the relay requires an app update', () => {
        const start = vi.fn();
        renderHook((s) => useAutoConnect(s), {
            initialProps: session(true, snapshot({ update_app: true }), start),
        });
        expect(start).not.toHaveBeenCalled();
    });

    it('does not start a session that is already running', () => {
        const start = vi.fn();
        renderHook((s) => useAutoConnect(s), {
            initialProps: session(true, snapshot({ status: 'waiting' }), start),
        });
        expect(start).not.toHaveBeenCalled();
    });

    it('never restarts after a later Disconnect within the same popup open', () => {
        const start = vi.fn();
        const { rerender } = renderHook((s) => useAutoConnect(s), {
            initialProps: session(true, snapshot({}), start),
        });
        expect(start).toHaveBeenCalledTimes(1);
        rerender(session(true, snapshot({ status: 'waiting' }), start));
        rerender(session(true, snapshot({}), start));
        expect(start).toHaveBeenCalledTimes(1);
    });
});
