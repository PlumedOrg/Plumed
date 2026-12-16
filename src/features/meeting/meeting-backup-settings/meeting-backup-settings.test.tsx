// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';
import { OPEN_POLICY } from '@/features/admin-policy/admin-policy.fixtures';

// Plumed fork (written with Claude Code): an administrator's policy.json
// forbidding the meeting backup greys out every switch and says why (the
// backend refuses turning it on and deletes any backup at launch).

const state: { policy: AdminPolicy | null } = { policy: null };

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string) => Promise.resolve(command === 'get_all_settings' ? {} : undefined),
}));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { MeetingBackupSettings } = await import('./meeting-backup-settings');

afterEach(cleanup);

const switches = () => ['audio', 'text', 'metadata', 'persistent'].map((part) => screen.getByTestId(`meeting-backup-${part}`));

describe('MeetingBackupSettings', () => {
    it('leaves the switches usable without a policy', () => {
        state.policy = null;
        render(<MeetingBackupSettings running={false} />);
        expect(switches().every((element) => !element.hasAttribute('disabled'))).toBe(true);
        expect(screen.queryByTestId('admin-locked')).toBeNull();
    });

    it('greys out every switch when the policy forbids the backup', () => {
        state.policy = { ...OPEN_POLICY, allow_meeting_backup: false };
        render(<MeetingBackupSettings running={false} />);
        expect(switches().every((element) => element.hasAttribute('disabled'))).toBe(true);
        expect(screen.getByText('Set by the administrator')).toBeTruthy();
    });
});
