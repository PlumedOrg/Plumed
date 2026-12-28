// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest';
import { renderHook } from '@testing-library/react';

// Plumed fork (written with Mistral Vibe): the no-microphone advice suggests
// PhoneMic unless the administrator's policy forbids it.

const state: { policy: { allow_phone_mic: boolean } | null } = { policy: null };

vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { useNoMicrophoneMessage } = await import('./use-no-microphone-message');

describe('useNoMicrophoneMessage', () => {
    it('suggests PhoneMic when no policy could be read', () => {
        state.policy = null;
        expect(renderHook(() => useNoMicrophoneMessage()).result.current).toBe(
            'No microphone found: plug one in, or use PhoneMic.'
        );
    });

    it('suggests PhoneMic when the policy allows it', () => {
        state.policy = { allow_phone_mic: true };
        expect(renderHook(() => useNoMicrophoneMessage()).result.current).toBe(
            'No microphone found: plug one in, or use PhoneMic.'
        );
    });

    it('does not suggest PhoneMic when the policy forbids it', () => {
        state.policy = { allow_phone_mic: false };
        expect(renderHook(() => useNoMicrophoneMessage()).result.current).toBe('No microphone found: plug one in.');
    });
});
