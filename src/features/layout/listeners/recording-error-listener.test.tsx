// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, render } from '@testing-library/react';

// Plumed fork (written with Mistral Vibe): a recording attempted without any
// microphone says what to do, PhoneMic included unless the policy forbids it.

const handlers = new Map<string, (event: { payload: string }) => void>();
const error = vi.fn();
const state: { policy: { allow_phone_mic: boolean } | null } = { policy: null };

vi.mock('@tauri-apps/api/event', () => ({
    listen: (event: string, handler: (event: { payload: string }) => void) => {
        handlers.set(event, handler);
        return Promise.resolve(() => handlers.delete(event));
    },
}));
vi.mock('react-toastify', () => ({
    toast: { error: (...args: unknown[]) => error(...args) },
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, string>) =>
            options == null ? key : key.replace(/\{\{(\w+)\}\}/g, (_, name: string) => options[name] ?? ''),
    }),
}));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));

const { RecordingErrorListener } = await import('./recording-error-listener');

beforeEach(() => {
    error.mockClear();
    handlers.clear();
    state.policy = null;
});

afterEach(cleanup);

describe('RecordingErrorListener', () => {
    it('says what to do when a recording is attempted without a microphone', () => {
        render(<RecordingErrorListener />);
        act(() => handlers.get('no-microphone')?.({ payload: '' }));
        expect(error).toHaveBeenCalledWith('No microphone found: plug one in, or use PhoneMic.', { autoClose: 8000 });
    });

    it('does not suggest PhoneMic when the policy forbids it', () => {
        state.policy = { allow_phone_mic: false };
        render(<RecordingErrorListener />);
        act(() => handlers.get('no-microphone')?.({ payload: '' }));
        expect(error).toHaveBeenCalledWith('No microphone found: plug one in.', { autoClose: 8000 });
    });

    it('keeps the generic error when a listed microphone fails', () => {
        render(<RecordingErrorListener />);
        act(() => handlers.get('recording-error')?.({ payload: '' }));
        expect(error).toHaveBeenCalledWith('Microphone unavailable. Please check your device connection.');
    });

    it('names the broken microphone when the settings have one', () => {
        render(<RecordingErrorListener />);
        act(() => handlers.get('recording-error')?.({ payload: 'USB' }));
        expect(error).toHaveBeenCalledWith('Microphone "USB" is unavailable.');
    });
});
