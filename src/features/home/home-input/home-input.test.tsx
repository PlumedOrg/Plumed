// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { PhoneMicChoice } from '@/features/extensions/remote-mic/hooks/use-phone-mic-choice';

// Plumed fork (written with Claude Code): without a microphone the Microphone
// source and the record button are greyed out with a short note, instead of
// the old popup offering PhoneMic.

const state: { microphones: { id: string; label: string }[] } = { microphones: [] };

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string) =>
        Promise.resolve(
            command === 'get_mic_list' ? state.microphones : command === 'is_dictation_recording' ? false : undefined
        ),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => null }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { HomeInput } = await import('./home-input');

const phone = { enabled: false, selectPhone: () => {}, disablePhone: () => {} } as unknown as PhoneMicChoice;

afterEach(cleanup);

describe('HomeInput', () => {
    it('greys out the microphone when none is found', async () => {
        state.microphones = [];
        render(<HomeInput phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('home-source-mic').hasAttribute('disabled')).toBe(true));
        expect(screen.getByTestId('home-record').hasAttribute('disabled')).toBe(true);
        expect(screen.getByTestId('no-microphone-note')).toBeTruthy();
        expect(screen.getByTestId('home-source-phone').hasAttribute('disabled')).toBe(false);
    });

    it('leaves the microphone usable when one is found', async () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        render(<HomeInput phone={phone} />);
        await waitFor(() => expect(screen.getByTestId('home-record').hasAttribute('disabled')).toBe(false));
        expect(screen.getByTestId('home-source-mic').hasAttribute('disabled')).toBe(false);
        expect(screen.queryByTestId('no-microphone-note')).toBeNull();
    });

    it('shows only the microphone icon on the record button', () => {
        state.microphones = [{ id: 'usb', label: 'USB' }];
        render(<HomeInput phone={phone} />);
        const button = screen.getByRole('button', { name: 'Start recording' });
        expect(button.textContent).toBe('');
        expect(button.querySelector('svg')).not.toBeNull();
    });
});
