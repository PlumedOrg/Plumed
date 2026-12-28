// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): a relay imposed by the
// administrator policy cannot be changed from the PhoneMic popup.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import type { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';
import { RemoteMicRelay } from './remote-mic-relay';
import { policyWithRelay } from '@/features/admin-policy/admin-policy.fixtures';

const state = { policy: null as AdminPolicy | null };

vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, string>) =>
            key.replace(/{{(\w+)}}/g, (_, name: string) => options?.[name] ?? ''),
    }),
}));

const renderRelay = (props?: { relays?: string[]; inUse?: string | null }) =>
    render(
        <RemoteMicRelay
            relays={props?.relays ?? ['https://relay.example']}
            inUse={props?.inUse ?? null}
            url="https://relay.example"
            setUrl={vi.fn()}
            saveUrl={vi.fn()}
            editable
        />
    );

afterEach(() => {
    cleanup();
    state.policy = null;
});

describe('RemoteMicRelay administrator policy', () => {
    it('offers to change the relay without a policy', () => {
        renderRelay();
        expect(screen.getByText('Change')).toBeTruthy();
        expect(screen.queryByTestId('admin-locked')).toBeNull();
    });

    it('offers to change the relay when the policy imposes none', () => {
        state.policy = policyWithRelay(null);
        renderRelay();
        expect(screen.getByText('Change')).toBeTruthy();
        expect(screen.queryByTestId('admin-locked')).toBeNull();
    });

    it('hides the change button and says who set an imposed relay', () => {
        state.policy = policyWithRelay('https://relay.example');
        renderRelay();
        expect(screen.queryByText('Change')).toBeNull();
        expect(screen.getByTestId('admin-locked')).toBeTruthy();
    });
});

describe('RemoteMicRelay display', () => {
    it('lists the candidate relays in order, hosts only', () => {
        renderRelay({ relays: ['https://turn.plumed.fr', 'https://phonemic.plumed.olicorne.org'] });
        expect(screen.getByText('Relay: turn.plumed.fr, phonemic.plumed.olicorne.org')).toBeTruthy();
    });

    it('lists a single candidate relay', () => {
        renderRelay({ relays: ['https://turn.plumed.fr'] });
        expect(screen.getByText('Relay: turn.plumed.fr')).toBeTruthy();
    });

    it('marks the relay in use', () => {
        renderRelay({
            relays: ['https://turn.plumed.fr', 'https://phonemic.plumed.olicorne.org'],
            inUse: 'https://turn.plumed.fr',
        });
        expect(screen.getByText('Relay: turn.plumed.fr (in use)')).toBeTruthy();
    });

    it('names the backup relay and what did not answer', () => {
        renderRelay({
            relays: ['https://turn.plumed.fr', 'https://phonemic.plumed.olicorne.org'],
            inUse: 'https://phonemic.plumed.olicorne.org',
        });
        expect(
            screen.getByText('Relay: phonemic.plumed.olicorne.org (backup, no answer from turn.plumed.fr)')
        ).toBeTruthy();
    });
});
