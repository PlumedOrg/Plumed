// @vitest-environment jsdom
// Plumed fork test, written with Claude Code: Settings > General says whether
// the institution's administrator manages Plumed on this computer.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { AdminPolicy, AdminStatus } from '@/features/admin-policy/admin-policy.helpers';
import { InstitutionModeCard } from './institution-mode-card';
import { OPEN_POLICY } from '@/features/admin-policy/admin-policy.fixtures';

const state = {
    policy: null as AdminPolicy | null,
    status: null as AdminStatus | null,
    template: null as string | null,
};

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));
vi.mock('@/features/admin-policy/hooks/use-admin-status', () => ({
    useAdminStatus: () => state.status,
}));
vi.mock('@/features/admin-policy/hooks/use-policy-template', () => ({
    usePolicyTemplate: () => state.template,
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key }),
}));

const OPEN = OPEN_POLICY;

const status = (overrides: Partial<AdminStatus>): AdminStatus => ({
    policy: 'none',
    preset_applied: false,
    folder: '/etc/plumed',
    warnings: [],
    ...overrides,
});

afterEach(() => {
    cleanup();
    state.policy = null;
    state.status = null;
    state.template = null;
});

describe('InstitutionModeCard', () => {
    it('shows nothing until the status is loaded', () => {
        render(<InstitutionModeCard />);
        expect(screen.queryByTestId('institution-mode-card')).toBeNull();
    });

    it('says personal mode without a policy, and hides the folder', () => {
        state.status = status({});
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.getByText('Personal mode')).toBeTruthy();
        expect(screen.getByText('No administrator policy on this computer.')).toBeTruthy();
        expect(screen.queryByTestId('institution-mode-folder')).toBeNull();
        expect(screen.queryByRole('note')).toBeNull();
    });

    it('lists what an applied policy sets, with the imposed places and the folder', () => {
        state.status = status({ policy: 'applied' });
        state.policy = { ...OPEN, telemetry: 'no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics', model_folder: '/srv/model' };
        render(<InstitutionModeCard />);
        expect(screen.getByText('Institutional mode')).toBeTruthy();
        expect(
            screen.getByText('Plumed is managed by your institution: some settings are set by the administrator.')
        ).toBeTruthy();
        const list = screen.getByTestId('institution-mode-restrictions');
        expect(list.textContent).toContain('Usage statistics are turned off.');
        expect(list.textContent).toContain('Speech model set by the administrator: /srv/model');
        expect(screen.getByTestId('institution-mode-folder').textContent).toContain('/etc/plumed');
    });

    it('warns that an unreadable policy turns every lockable feature off', () => {
        state.status = status({ policy: 'unreadable' });
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.getByText('Institutional mode')).toBeTruthy();
        expect(screen.getByTestId('institution-mode-unreadable').getAttribute('role')).toBe('note');
        expect(screen.queryByTestId('institution-mode-restrictions')).toBeNull();
    });

    it('warns about an ignored policy file but stays in personal mode', () => {
        state.status = status({ policy: 'untrusted' });
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.getByText('Personal mode')).toBeTruthy();
        expect(screen.getByTestId('institution-mode-untrusted').className).toContain('text-amber-500');
        expect(screen.getByTestId('institution-mode-folder').textContent).toContain('/etc/plumed');
    });

    it('counts an applied preset as institutional mode', () => {
        state.status = status({ preset_applied: true });
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.getByText('Institutional mode')).toBeTruthy();
        expect(screen.getByTestId('institution-mode-preset')).toBeTruthy();
    });

    it('shows the institution name and the branding applied', () => {
        state.status = status({ policy: 'applied' });
        state.policy = {
            ...OPEN,
            institution_name: 'CH Vauclaire',
            icon: '/etc/plumed/logo.png',
            primary_color: '#1e3a8a',
        };
        render(<InstitutionModeCard />);
        expect(screen.getByTestId('institution-mode-name').textContent).toContain('CH Vauclaire');
        expect(screen.getByTestId('institution-mode-branding').textContent).toBe(
            'Branding: custom icon, custom color'
        );
    });

    it('lists the problems met with the administrator files', () => {
        state.status = status({
            policy: 'applied',
            warnings: ['Administrator policy: hide_author_mention ignored (removed: the author mention always stays)'],
        });
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        const note = screen.getByTestId('institution-mode-warnings');
        expect(note.textContent).toContain('Problems with the administrator files:');
        expect(note.textContent).toContain('hide_author_mention ignored');
    });

    it('shows no problem list when there is none', () => {
        state.status = status({ policy: 'applied' });
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.queryByTestId('institution-mode-warnings')).toBeNull();
    });

    it('shows no branding line without branding', () => {
        state.status = status({ policy: 'applied' });
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.queryByTestId('institution-mode-name')).toBeNull();
        expect(screen.queryByTestId('institution-mode-branding')).toBeNull();
    });

    it('copies the policy.json template, in personal mode too', async () => {
        const writeText = vi.fn().mockResolvedValue(undefined);
        Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
        state.status = status({});
        state.policy = OPEN;
        state.template = '{\n  "telemetry": "daily"\n}';
        render(<InstitutionModeCard />);
        fireEvent.click(screen.getByRole('button', { name: 'Copy the policy.json template' }));
        await waitFor(() => expect(writeText).toHaveBeenCalledWith(state.template));
        expect(await screen.findByText('Copied')).toBeTruthy();
    });

    it('shows no copy button until the template is loaded', () => {
        state.status = status({});
        state.policy = OPEN;
        render(<InstitutionModeCard />);
        expect(screen.queryByTestId('policy-template-copy')).toBeNull();
    });
});
