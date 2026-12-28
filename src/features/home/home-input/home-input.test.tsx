// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { PhoneMicChoice } from '@/features/extensions/remote-mic/hooks/use-phone-mic-choice';

// Plumed fork (written with Mistral Vibe): without a microphone the Microphone
// source is greyed out but the record button stays clickable: the attempt goes
// to the backend, which answers with the advice toast (no permanent note).

const state: { microphones: { id: string; label: string }[]; policy: { allow_phone_mic: boolean } | null } = {
    microphones: [],
    policy: null,
};
const calls: string[] = [];

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string) => {
        calls.push(command);
        return Promise.resolve(
            command === 'get_mic_list' ? state.microphones : command === 'is_dictation_recording' ? false : undefined
        );
    },
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { HomeInput } = await import('./home-input');

const phone = { enabled: false, selectPhone: () => {}, disablePhone: () => {} } as unknown as PhoneMicChoice;

beforeEach(() => {
    calls.length = 0;
    state.policy = null;
});

afterEach(cleanup);

describe('HomeInput', () => {
    it('greys out the microphone source but leaves the record button clickable when none is found', async () => {
        state.microphones = [];
        render(<HomeInput phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('home-source-mic').hasAttribute('disabled')).toBe(true));
        expect(screen.getByTestId('home-record').hasAttribute('disabled')).toBe(false);
        expect(screen.getByTestId('home-source-phone').hasAttribute('disabled')).toBe(false);
    });

    it('sends the recording attempt to the backend even without a microphone', async () => {
        state.microphones = [];
        render(<HomeInput phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('home-source-mic').hasAttribute('disabled')).toBe(true));
        fireEvent.click(screen.getByTestId('home-record'));
        await waitFor(() => expect(calls).toContain('toggle_dictation_from_app'));
    });

    it('leaves the microphone usable when one is found', async () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        render(<HomeInput phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('home-record').hasAttribute('disabled')).toBe(false));
        expect(screen.getByTestId('home-source-mic').hasAttribute('disabled')).toBe(false);
    });

    it('shows only the microphone icon on the record button', () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        render(<HomeInput phone={phone} />);
        const button = screen.getByRole('button', { name: 'Start recording' });
        expect(button.textContent).toBe('');
        expect(button.querySelector('svg')).not.toBeNull();
    });

    it('hides the PhoneMic icon when the policy forbids it, even if PhoneMic was enabled before', async () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        state.policy = { allow_phone_mic: false };
        const phoneEnabled = {
            enabled: true,
            selectPhone: () => {},
            disablePhone: () => {},
            setSessionOpen: () => {},
        } as unknown as PhoneMicChoice;
        render(<HomeInput phone={phoneEnabled} />);
        await waitFor(() => expect(screen.getByTestId('home-source-mic').hasAttribute('disabled')).toBe(false));
        expect(screen.queryByTestId('home-source-phone')).toBeNull();
        expect(screen.queryByTestId('home-phone')).toBeNull();
        expect(screen.getByTestId('home-source-mic').getAttribute('aria-checked')).toBe('true');
    });
});
