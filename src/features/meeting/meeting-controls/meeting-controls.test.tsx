// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { Meeting } from '../hooks/use-meeting';
import { PhoneMicChoice } from '@/features/extensions/remote-mic/hooks/use-phone-mic-choice';

// Plumed fork (written with Mistral Vibe): without a microphone the start
// button stays clickable and the attempt shows the advice toast instead of
// starting (no permanent note, no raw start error).

const state: { microphones: { id: string; label: string }[]; policy: { allow_phone_mic: boolean } | null } = {
    microphones: [],
    policy: null,
};
const error = vi.fn();
const start = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string) => Promise.resolve(command === 'get_mic_list' ? state.microphones : undefined),
}));
vi.mock('react-toastify', () => ({
    toast: { error: (...args: unknown[]) => error(...args) },
}));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { MeetingControls } = await import('./meeting-controls');

const meeting = {
    running: false,
    starting: false,
    stopping: false,
    file: null,
    processedSecs: 0,
    lines: [],
    start,
    stop: vi.fn(),
    reset: vi.fn(),
} as unknown as Meeting;
const phone = {
    enabled: false,
    selectPhone: () => {},
    disablePhone: () => {},
    choosingRelay: false,
    setSessionOpen: () => {},
} as unknown as PhoneMicChoice;

beforeEach(() => {
    error.mockClear();
    start.mockClear();
    state.policy = null;
});

afterEach(cleanup);

describe('MeetingControls', () => {
    it('shows the advice toast on a start attempt without a microphone', async () => {
        state.microphones = [];
        render(<MeetingControls meeting={meeting} phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('meeting-source-mic').hasAttribute('disabled')).toBe(true));
        fireEvent.click(screen.getByTestId('meeting-start'));
        expect(error).toHaveBeenCalledWith('No microphone found: plug one in, or use PhoneMic.', { autoClose: 8000 });
        expect(start).not.toHaveBeenCalled();
    });

    it('does not suggest PhoneMic when the policy forbids it', async () => {
        state.microphones = [];
        state.policy = { allow_phone_mic: false };
        render(<MeetingControls meeting={meeting} phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('meeting-source-mic').hasAttribute('disabled')).toBe(true));
        fireEvent.click(screen.getByTestId('meeting-start'));
        expect(error).toHaveBeenCalledWith('No microphone found: plug one in.', { autoClose: 8000 });
        expect(start).not.toHaveBeenCalled();
    });

    it('starts the meeting when a microphone is found', async () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        render(<MeetingControls meeting={meeting} phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('meeting-source-mic').hasAttribute('disabled')).toBe(false));
        fireEvent.click(screen.getByTestId('meeting-start'));
        expect(start).toHaveBeenCalledWith('mic');
        expect(error).not.toHaveBeenCalled();
    });

    it('hides the PhoneMic source when the policy forbids it', async () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        state.policy = { allow_phone_mic: false };
        render(<MeetingControls meeting={meeting} phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('meeting-source-mic').hasAttribute('disabled')).toBe(false));
        expect(screen.queryByTestId('meeting-source-phone')).toBeNull();
        expect(screen.queryByTestId('meeting-phone')).toBeNull();
    });
});
