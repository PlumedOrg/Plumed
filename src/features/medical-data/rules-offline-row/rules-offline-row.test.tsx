// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): a rules folder imposed by the
// administrator policy replaces the offline rules picker with the locked note.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import type { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';
import { RulesOfflineRow } from './rules-offline-row';
import { OPEN_POLICY } from '@/features/admin-policy/admin-policy.fixtures';

const state = { policy: null as AdminPolicy | null };

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve([])) }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key, i18n: { language: 'en' } }),
}));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));
vi.mock('../hooks/use-install-downloaded-files', () => ({
    useInstallDownloadedFiles: () => ({ error: null, installed: false, install: vi.fn() }),
}));

const policy = (rulesFolder: string | null): AdminPolicy => ({ ...OPEN_POLICY, rules_folder: rulesFolder });

afterEach(() => {
    cleanup();
    state.policy = null;
});

describe('RulesOfflineRow', () => {
    it('shows the locked note instead of the picker when the administrator imposes a rules folder', () => {
        state.policy = policy('/etc/plumed/rules');
        render(<RulesOfflineRow focused={false} />);
        expect(screen.getByTestId('admin-locked')).toBeTruthy();
        expect(screen.queryByTestId('offline-row-rules-pick')).toBeNull();
    });

    it('offers the picker without a rules folder', () => {
        state.policy = policy(null);
        render(<RulesOfflineRow focused={false} />);
        expect(screen.getByTestId('offline-row-rules-pick')).toBeTruthy();
        expect(screen.queryByTestId('admin-locked')).toBeNull();
    });

    it('offers the picker while the policy is loading', () => {
        render(<RulesOfflineRow focused={false} />);
        expect(screen.getByTestId('offline-row-rules-pick')).toBeTruthy();
    });
});
