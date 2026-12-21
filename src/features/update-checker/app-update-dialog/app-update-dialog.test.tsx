// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { CHANGELOG } from '@/features/changelog/changelog.data';
import type { AppUpdateOffer } from '../hooks/use-app-update-offer';

// Plumed fork (written with Claude Code): the update popup, rendered with the
// notes a real latest.json carries (whole changelogs, newest first), shows the
// notes of every version the update skips, rendered, never raw markdown.

const invoke = vi.fn((..._args: unknown[]) => Promise.resolve());
const state = {
    installed: '1.10.1',
    wizardDue: false,
    offer: null as AppUpdateOffer | null,
};

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: () => Promise.resolve(state.installed) }));
vi.mock('@/features/onboarding/startup-prompts.helpers', () => ({
    isStartupWizardDue: () => Promise.resolve(state.wizardDue),
}));
vi.mock('../hooks/use-app-update-offer', () => ({ useAppUpdateOffer: () => state.offer }));
vi.mock('../hooks/use-is-pacman-managed', () => ({ useIsPacmanManaged: () => false }));
vi.mock('../hooks/use-app-update', () => ({
    useAppUpdate: () => ({ isInstalling: false, downloadProgress: 0, installUpdate: vi.fn() }),
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, values: Record<string, string> = {}) =>
            key.replace(/\{\{(\w+)\}\}/g, (_match, name: string) => values[name] ?? ''),
    }),
}));

/** What latest.json carries for `version`: its changelog and the older ones, newest first. */
const notesUpTo = (version: string) => {
    const start = CHANGELOG.findIndex((entry) => entry.version === version);
    return CHANGELOG.slice(start, start + 6)
        .map((entry) => entry.markdown.trim())
        .join('\n\n');
};

const offerOf = (version: string, notes = notesUpTo(version)): AppUpdateOffer => ({
    version,
    notes,
    skipped: false,
    installerUrl: 'https://example.invalid/Plumed_x64-setup.exe',
});

// The dialog keeps "Not now" and the wizard answer in module state, so each
// test loads a fresh copy.
const renderDialog = async () => {
    const { AppUpdateDialog } = await import('./app-update-dialog');
    return render(<AppUpdateDialog />);
};

const titles = () => screen.queryAllByRole('heading', { level: 3 }).map((node) => node.textContent);

beforeEach(() => {
    vi.resetModules();
    invoke.mockClear();
    state.installed = '1.10.1';
    state.wizardDue = false;
    state.offer = offerOf('1.11.1');
});

afterEach(cleanup);

describe('AppUpdateDialog', () => {
    it('shows the notes of every version since the installed one, newest first', async () => {
        await renderDialog();
        await screen.findByTestId('app-update');
        await waitFor(() => expect(titles()).toEqual(['Plumed 1.11.1 (2026-12-09)', 'Plumed 1.11.0 (2026-12-09)']));
        expect(screen.getByText('Version 1.11.1 is available (you have 1.10.1).')).toBeTruthy();
    });

    it('renders the notes as markdown, never as raw text', async () => {
        await renderDialog();
        const dialog = await screen.findByTestId('app-update');
        await waitFor(() => expect(titles().length).toBe(2));
        expect(dialog.textContent).not.toContain('**');
        expect(dialog.textContent).not.toMatch(/(^|\n)# /);
        expect(dialog.querySelectorAll('strong').length).toBeGreaterThan(0);
    });

    it('shows only the offered version when it is the next one', async () => {
        state.installed = '1.11.0';
        await renderDialog();
        await screen.findByTestId('app-update');
        await waitFor(() => expect(titles()).toEqual(['Plumed 1.11.1 (2026-12-09)']));
    });

    it('shows hand-written notes without titles as they are', async () => {
        state.offer = offerOf('1.11.1', 'Une **correction** rapide.');
        await renderDialog();
        const dialog = await screen.findByTestId('app-update');
        await waitFor(() => expect(dialog.querySelector('strong')?.textContent).toBe('correction'));
    });

    it('is not shown while the startup wizard is due, nor for a skipped version', async () => {
        state.wizardDue = true;
        const first = await renderDialog();
        await new Promise((resolve) => setTimeout(resolve, 20));
        expect(screen.queryByTestId('app-update')).toBeNull();
        first.unmount();

        vi.resetModules();
        state.wizardDue = false;
        state.offer = { ...offerOf('1.11.1'), skipped: true };
        await renderDialog();
        await new Promise((resolve) => setTimeout(resolve, 20));
        expect(screen.queryByTestId('app-update')).toBeNull();
    });

    it('"Skip this version" saves the version and closes', async () => {
        await renderDialog();
        fireEvent.click(await screen.findByTestId('app-update-skip'));
        expect(invoke).toHaveBeenCalledWith('skip_app_update_version', { version: '1.11.1' });
        await waitFor(() => expect(screen.queryByTestId('app-update')).toBeNull());
    });

    it('"Not now" closes until the app restarts', async () => {
        const first = await renderDialog();
        fireEvent.click(await screen.findByTestId('app-update-later'));
        await waitFor(() => expect(screen.queryByTestId('app-update')).toBeNull());
        expect(invoke).not.toHaveBeenCalled();
        first.unmount();

        // Same app run (same module): still closed.
        const { AppUpdateDialog } = await import('./app-update-dialog');
        render(<AppUpdateDialog />);
        await new Promise((resolve) => setTimeout(resolve, 20));
        expect(screen.queryByTestId('app-update')).toBeNull();
    });

    it('the sidebar button opens it again after "Not now", for a skipped version, during the wizard', async () => {
        const first = await renderDialog();
        fireEvent.click(await screen.findByTestId('app-update-later'));
        await waitFor(() => expect(screen.queryByTestId('app-update')).toBeNull());
        const { openAppUpdateDialog } = await import('./app-update-dialog-store');
        act(() => openAppUpdateDialog());
        await screen.findByTestId('app-update');
        // Closing it again leaves it closed until the next click.
        fireEvent.click(screen.getByTestId('app-update-later'));
        await waitFor(() => expect(screen.queryByTestId('app-update')).toBeNull());
        first.unmount();

        vi.resetModules();
        state.wizardDue = true;
        state.offer = { ...offerOf('1.11.1'), skipped: true };
        await renderDialog();
        const store = await import('./app-update-dialog-store');
        act(() => store.openAppUpdateDialog());
        await screen.findByTestId('app-update');
    });
});
