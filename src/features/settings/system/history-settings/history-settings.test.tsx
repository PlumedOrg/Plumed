// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';
import { OPEN_POLICY } from '@/features/admin-policy/admin-policy.fixtures';

// Plumed fork (written with Claude Code): an administrator's policy.json
// forbidding the saved history greys out its switch and says why.

const state: { policy: AdminPolicy | null } = { policy: null };

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string) => Promise.resolve(command === 'get_all_settings' ? { persist_history: false } : undefined),
}));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { HistorySettings } = await import('./history-settings');

afterEach(cleanup);

describe('HistorySettings', () => {
    it('leaves the switch usable when the policy allows the saved history', () => {
        state.policy = OPEN_POLICY;
        render(<HistorySettings />);
        expect(screen.getByTestId('persist-history-switch').hasAttribute('disabled')).toBe(false);
        expect(screen.queryByTestId('admin-locked')).toBeNull();
    });

    it('greys out the switch when the policy forbids the saved history', () => {
        state.policy = { ...OPEN_POLICY, allow_saved_history: false };
        render(<HistorySettings />);
        expect(screen.getByTestId('persist-history-switch').hasAttribute('disabled')).toBe(true);
        expect(screen.getByText('Set by the administrator')).toBeTruthy();
    });
});
