// @vitest-environment jsdom
// Plumed fork test, written with Claude Code: while the administrator's policy
// is loading, nothing it may hide is rendered (a hidden page used to flash in
// the sidebar at startup, since "not loaded yet" read as "no policy").
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import type { AdminPolicy } from './admin-policy.helpers';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (command: string) => invoke(command) }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock('@/components/lib/log', () => ({ logError: vi.fn(), logWarn: vi.fn() }));

const POLICY = { hidden_pages: [], hidden_settings_tabs: [] } as unknown as AdminPolicy;

/** Answers each command like the backend, the policy with `policy`. */
const answer = (policy: Promise<AdminPolicy>) => {
    invoke.mockImplementation((command: string) => {
        switch (command) {
            case 'get_admin_policy':
                return policy;
            case 'get_admin_icon':
                return Promise.resolve(null);
            default:
                return Promise.reject(new Error(`unexpected command ${command}`));
        }
    });
};

/** Renders the gate around a sidebar-like entry the policy can hide, recording every policy it rendered with. */
const renderGate = async () => {
    // Fresh modules each time: the hooks cache the answer for the whole run.
    const { AdminPolicyGate } = await import('./admin-policy-gate');
    const { useAdminPolicy } = await import('./hooks/use-admin-policy');
    const { hidesRoute } = await import('./admin-policy.helpers');
    const seen: (AdminPolicy | null)[] = [];
    const Probe = () => {
        const policy = useAdminPolicy();
        seen.push(policy);
        return hidesRoute(policy, '/meeting') ? null : <p>Réunion</p>;
    };
    render(
        <AdminPolicyGate>
            <Probe />
        </AdminPolicyGate>
    );
    return seen;
};

beforeEach(() => {
    vi.resetModules();
});

afterEach(() => {
    cleanup();
    invoke.mockReset();
    vi.restoreAllMocks();
});

describe('AdminPolicyGate', () => {
    it('renders nothing while the policy is loading', async () => {
        answer(new Promise<AdminPolicy>(() => undefined));
        const seen = await renderGate();
        await new Promise((resolve) => setTimeout(resolve, 20));
        expect(screen.queryByText('Réunion')).toBeNull();
        expect(seen).toEqual([]);
    });

    it('never shows a page the policy hides, not even for one render', async () => {
        const policy = { ...POLICY, hidden_pages: ['meeting'] } as AdminPolicy;
        answer(Promise.resolve(policy));
        const seen = await renderGate();
        await waitFor(() => expect(seen.length).toBeGreaterThan(0));
        expect(seen.every((rendered) => rendered === policy)).toBe(true);
        expect(screen.queryByText('Réunion')).toBeNull();
    });

    it('shows the page once a policy that keeps it is loaded', async () => {
        answer(Promise.resolve(POLICY));
        await renderGate();
        expect(await screen.findByText('Réunion')).not.toBeNull();
    });

    it('renders the app as without a policy when the policy cannot be read', async () => {
        answer(Promise.reject(new Error('boom')));
        await renderGate();
        expect(await screen.findByText('Réunion')).not.toBeNull();
    });
});
