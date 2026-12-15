// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): a relay imposed by the
// administrator policy cannot be changed from the PhoneMic popup.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import type { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';
import { RemoteMicRelay } from './remote-mic-relay';

const state = { policy: null as AdminPolicy | null };

vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key }),
}));

const policy = (relay: string | null): AdminPolicy => ({
    app_update_channel: null,
    allow_telemetry: true,
    allow_phone_mic: true,
    allow_local_api: true,
    allow_medical_data_updates: true,
    allow_cli_import: true,
    allow_speechmike: true,
    hidden_pages: [],
    hidden_settings_tabs: [],
    health_endpoint: false,
    phone_mic_relay: relay,
    update_mirror: null,
    model_folder: null,
    allow_non_plumed_models: false,
    rules_folder: null,
    institution_name: null,
    icon: null,
    primary_color: null,
    hide_author_mention: false,
});

const renderRelay = () =>
    render(
        <RemoteMicRelay
            relays={['https://relay.example']}
            inUse={null}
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
        state.policy = policy(null);
        renderRelay();
        expect(screen.getByText('Change')).toBeTruthy();
        expect(screen.queryByTestId('admin-locked')).toBeNull();
    });

    it('hides the change button and says who set an imposed relay', () => {
        state.policy = policy('https://relay.example');
        renderRelay();
        expect(screen.queryByText('Change')).toBeNull();
        expect(screen.getByTestId('admin-locked')).toBeTruthy();
    });
});
