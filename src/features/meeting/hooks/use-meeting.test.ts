// @vitest-environment jsdom
// Plumed fork test (written with Mistral Vibe): the wall-clock timestamps come
// from the backend's `meeting-anchor` events (it inserts the real time between
// recordings in the timeline), not from click-time anchors, which would count
// the gap twice.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, renderHook, waitFor } from '@testing-library/react';

const handlers = new Map<string, (event: { payload: unknown }) => void>();

vi.mock('@tauri-apps/api/event', () => ({
    listen: (event: string, handler: (event: { payload: unknown }) => void) => {
        handlers.set(event, handler);
        return Promise.resolve(() => handlers.delete(event));
    },
}));
vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string) => {
        if (command === 'meeting_snapshot') {
            return Promise.resolve({ lines: [], processed_secs: 0, running: false });
        }
        if (command === 'meeting_is_running') {
            return Promise.resolve(false);
        }
        return Promise.resolve(undefined);
    },
}));
vi.mock('react-toastify', () => ({ toast: { error: vi.fn() } }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock('@/utils/pick-audio-file', () => ({ pickAudioFile: vi.fn() }));

const { useMeeting } = await import('./use-meeting');

afterEach(cleanup);

describe('useMeeting', () => {
    it('takes its wall-clock anchors from the backend events, not from the click', async () => {
        const { result } = renderHook(() => useMeeting());
        await waitFor(() => expect(handlers.has('meeting-anchor')).toBe(true));
        // starting a live recording adds no click-time anchor
        await act(async () => {
            await result.current.start('mic');
        });
        expect(result.current.anchors).toEqual([]);
        // the backend's anchor event does
        act(() => {
            handlers.get('meeting-anchor')?.({ payload: { audio_secs: 40, wall_ms: 1700000000000 } });
        });
        expect(result.current.anchors).toEqual([{ audioSecs: 40, wallMs: 1700000000000 }]);
    });
});
