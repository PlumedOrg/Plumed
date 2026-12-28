// @vitest-environment jsdom
// Plumed fork test (written with Mistral Vibe): confirming the relay saves
// the enabled setting before the session popup opens (its automatic start
// would otherwise race the save), and an imposed relay skips the dialog.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';

const state = {
    policy: null as { phone_mic_relay: string | null } | null,
    setEnabled: vi.fn(),
    applySavedUrl: vi.fn(),
};

vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));
vi.mock('./use-remote-mic-settings', () => ({
    useRemoteMicSettings: () => ({
        enabled: false,
        setEnabled: state.setEnabled,
        url: '',
        setUrl: vi.fn(),
        savedUrl: '',
        saveUrl: vi.fn(),
        applySavedUrl: state.applySavedUrl,
    }),
}));

const { usePhoneMicChoice } = await import('./use-phone-mic-choice');

beforeEach(() => {
    state.setEnabled.mockImplementation(() => Promise.resolve());
});

afterEach(() => {
    state.policy = null;
    state.setEnabled.mockReset();
    state.applySavedUrl.mockClear();
});

describe('usePhoneMicChoice', () => {
    it('opens the popup only after the enabled setting is saved', async () => {
        let resolveSave: () => void = () => {};
        state.setEnabled.mockImplementation(
            () =>
                new Promise<void>((resolve) => {
                    resolveSave = resolve;
                })
        );
        const { result } = renderHook(() => usePhoneMicChoice());
        act(() => {
            void result.current.relayConfirmed('https://relay.example');
        });
        // the save is still pending: the popup must not be open yet
        expect(result.current.sessionOpen).toBe(false);
        await act(async () => {
            resolveSave();
        });
        expect(result.current.sessionOpen).toBe(true);
        expect(state.applySavedUrl).toHaveBeenCalledWith('https://relay.example');
    });

    it('confirms an imposed relay directly, without the relay dialog', async () => {
        state.policy = { phone_mic_relay: 'https://relay.example' };
        const { result } = renderHook(() => usePhoneMicChoice());
        act(() => {
            result.current.selectPhone();
        });
        expect(result.current.choosingRelay).toBe(false);
        await act(async () => {});
        expect(result.current.sessionOpen).toBe(true);
        expect(state.applySavedUrl).toHaveBeenCalledWith('https://relay.example');
    });
});
