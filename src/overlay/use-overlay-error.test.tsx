// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, renderHook } from '@testing-library/react';

// Plumed fork: a microphone that stopped sending audio (a Bluetooth headset
// switching profile on Windows) says so instead of "No sound was heard".

const handlers = new Map<string, () => void>();

vi.mock('@tauri-apps/api/event', () => ({
    listen: (event: string, handler: () => void) => {
        handlers.set(event, handler);
        return Promise.resolve(() => handlers.delete(event));
    },
}));
vi.mock('@/i18n', () => ({ i18n: { t: (key: string) => key } }));

const { useOverlayError } = await import('./use-overlay-error');

afterEach(cleanup);

describe('useOverlayError', () => {
    it('shows a lost microphone as a failure', () => {
        const { result } = renderHook(() => useOverlayError());
        act(() => handlers.get('mic-lost')?.());
        expect(result.current).toEqual({ message: 'Mic lost, try again', kind: 'error' });
    });

    it('keeps silence apart from a lost microphone', () => {
        const { result } = renderHook(() => useOverlayError());
        act(() => handlers.get('no-speech-heard')?.());
        expect(result.current).toEqual({ message: 'No sound was heard', kind: 'notice' });
    });
});
