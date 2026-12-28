// @vitest-environment jsdom
// Plumed fork test (written with Mistral Vibe): the relay dialog warns that
// the default relay is not HDS, unless the administrator's policy imposes a
// relay (its HDS status is unknown).
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import type { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';
import { policyWithRelay } from '@/features/admin-policy/admin-policy.fixtures';
import { RemoteMicRelayDialog } from './remote-mic-relay-dialog';

const state = { policy: null as AdminPolicy | null };

vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key }),
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

const renderDialog = () => render(<RemoteMicRelayDialog open onCancel={() => {}} onConfirmed={() => {}} />);

afterEach(() => {
    cleanup();
    state.policy = null;
});

describe('RemoteMicRelayDialog HDS warning', () => {
    it('warns that the default relay is not HDS without a policy', () => {
        renderDialog();
        expect(screen.getByTestId('remote-mic-relay-hds-warning').textContent).toContain(
            'The default relay is not HDS'
        );
    });

    it('warns that the default relay is not HDS when the policy imposes no relay', () => {
        state.policy = policyWithRelay(null);
        renderDialog();
        expect(screen.getByTestId('remote-mic-relay-hds-warning').textContent).toContain(
            'The default relay is not HDS'
        );
    });

    it('hides the HDS warning when the policy imposes a relay', () => {
        state.policy = policyWithRelay('https://relay.example.org');
        renderDialog();
        expect(screen.queryByTestId('remote-mic-relay-hds-warning')).toBeNull();
    });
});

describe('RemoteMicRelayDialog confirm button', () => {
    it('confirms with a simple OK button', () => {
        renderDialog();
        expect(screen.getByTestId('remote-mic-relay-confirm').textContent).toBe('OK');
    });
});
