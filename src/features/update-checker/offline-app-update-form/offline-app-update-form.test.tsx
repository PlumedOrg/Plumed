// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): the offline app update form
// needs an installer, plus a .sig unless a check already knows the signature
// or the user skips the check, sends exactly what was picked, shows the
// backend's refusal and restarts after a successful install.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { relaunch } from '@tauri-apps/plugin-process';
import { OfflineAppUpdateForm } from './offline-app-update-form';

const state = { offer: null as { version: string } | null };

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch: vi.fn(() => Promise.resolve()) }));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, string>) =>
            key.replace(/{{(\w+)}}/g, (_, name: string) => options?.[name] ?? ''),
        i18n: { language: 'en' },
    }),
}));
vi.mock('../hooks/use-app-update-offer', () => ({ useAppUpdateOffer: () => state.offer }));

const INSTALLER = '/home/me/Downloads/Plumed_1.17.0_amd64.deb';
const SIGNATURE = '/home/me/Downloads/Plumed_1.17.0_amd64.deb.sig';

const installButton = () => screen.getByTestId('offline-app-update-install') as HTMLButtonElement;

const pick = async (testId: string, path: string) => {
    vi.mocked(open).mockResolvedValueOnce(path);
    fireEvent.click(screen.getByTestId(testId));
    await screen.findByText(path.split('/').pop() ?? path);
};

beforeEach(() => {
    vi.mocked(invoke).mockResolvedValue(undefined);
});

afterEach(() => {
    cleanup();
    vi.clearAllMocks();
    state.offer = null;
});

describe('OfflineAppUpdateForm', () => {
    it('needs the installer and its .sig when no check found the update', async () => {
        render(<OfflineAppUpdateForm />);
        expect(installButton().disabled).toBe(true);
        await pick('offline-app-update-installer', INSTALLER);
        expect(installButton().disabled).toBe(true);
        await pick('offline-app-update-signature', SIGNATURE);
        expect(installButton().disabled).toBe(false);

        fireEvent.click(installButton());
        await waitFor(() => expect(relaunch).toHaveBeenCalled());
        expect(invoke).toHaveBeenCalledWith('install_app_update_offline', {
            installer: INSTALLER,
            signature: SIGNATURE,
            skipSignature: false,
        });
    });

    it('accepts the installer alone while an offer knows its signature', async () => {
        state.offer = { version: '1.17.0' };
        render(<OfflineAppUpdateForm />);
        expect(screen.getByText('Optional for version 1.17.0: its signature is already known.')).toBeTruthy();
        await pick('offline-app-update-installer', INSTALLER);
        expect(installButton().disabled).toBe(false);

        fireEvent.click(installButton());
        await waitFor(() => expect(invoke).toHaveBeenCalled());
        expect(invoke).toHaveBeenCalledWith('install_app_update_offline', {
            installer: INSTALLER,
            signature: null,
            skipSignature: false,
        });
    });

    it('skipping the check warns, disables the .sig picker and sends no signature', async () => {
        render(<OfflineAppUpdateForm />);
        await pick('offline-app-update-installer', INSTALLER);
        await pick('offline-app-update-signature', SIGNATURE);
        fireEvent.click(screen.getByTestId('offline-app-update-skip-signature'));

        expect(screen.getByText(/Nothing then proves the file comes from Plumed/)).toBeTruthy();
        expect((screen.getByTestId('offline-app-update-signature') as HTMLButtonElement).disabled).toBe(true);
        fireEvent.click(installButton());
        await waitFor(() => expect(invoke).toHaveBeenCalled());
        expect(invoke).toHaveBeenCalledWith('install_app_update_offline', {
            installer: INSTALLER,
            signature: null,
            skipSignature: true,
        });
    });

    it('shows why the backend refused, and does not restart', async () => {
        vi.mocked(invoke).mockRejectedValueOnce({ kind: 'wrong_installer', expected: '.deb, x86_64' });
        render(<OfflineAppUpdateForm />);
        await pick('offline-app-update-installer', '/home/me/Downloads/Plumed_1.17.0.x86_64.rpm');
        fireEvent.click(screen.getByTestId('offline-app-update-skip-signature'));
        fireEvent.click(installButton());

        expect(await screen.findByText('This installer is not the one for this computer.')).toBeTruthy();
        expect(screen.getByText('Expected: .deb, x86_64')).toBeTruthy();
        expect(relaunch).not.toHaveBeenCalled();
        expect(installButton().disabled).toBe(false);
    });

    it('a cancelled file dialog keeps the previous choice', async () => {
        render(<OfflineAppUpdateForm />);
        await pick('offline-app-update-installer', INSTALLER);
        vi.mocked(open).mockResolvedValueOnce(null);
        fireEvent.click(screen.getByTestId('offline-app-update-installer'));
        await waitFor(() => expect(open).toHaveBeenCalledTimes(2));
        expect(screen.getByText('Plumed_1.17.0_amd64.deb')).toBeTruthy();
    });
});
