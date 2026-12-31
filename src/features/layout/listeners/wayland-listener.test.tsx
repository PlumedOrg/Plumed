// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ReactElement } from 'react';
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';

interface MockInjectState {
    available: boolean;
    last_error: string | null;
    last_error_kind: 'init' | 'write' | null;
}

type MockEvent = { payload: MockInjectState | null };

const handlers = new Map<string, (event: MockEvent) => void>();
const invoke = vi.fn();
const warning = vi.fn();
const dismiss = vi.fn();
const distro: { osName: string | null } = { osName: null };
let holdAvailableListener = false;
let availableListenerGate: Promise<void> | null = null;

vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@tauri-apps/api/event', () => ({
    listen: (event: string, handler: (event: MockEvent) => void) => {
        handlers.set(event, handler);
        const registered =
            holdAvailableListener && event === 'wayland-inject-available' && availableListenerGate
                ? availableListenerGate
                : Promise.resolve();
        return registered.then(() => () => handlers.delete(event));
    },
}));
vi.mock('react-toastify', () => ({
    toast: {
        warning: (...args: unknown[]) => warning(...args),
        dismiss: (...args: unknown[]) => dismiss(...args),
    },
}));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock('@/components/hooks/use-linux-session-type', () => ({
    useLinuxDistroInfo: () => (distro.osName == null ? null : { os_name: distro.osName, desktop_env: 'other' }),
}));
vi.mock('@/components/lib/log', () => ({ logError: vi.fn(), logWarn: vi.fn() }));

const { WaylandListener } = await import('./wayland-listener');

const failure = (kind: 'init' | 'write', message: string): MockInjectState => ({
    available: false,
    last_error: message,
    last_error_kind: kind,
});

beforeEach(() => {
    handlers.clear();
    invoke.mockReset();
    invoke.mockResolvedValue(null);
    warning.mockClear();
    dismiss.mockClear();
    distro.osName = null;
    holdAvailableListener = false;
    availableListenerGate = null;
});

afterEach(cleanup);

describe('WaylandListener', () => {
    it('rehydrates an inject failure that happened before mount', async () => {
        invoke.mockResolvedValue(failure('init', 'denied'));
        render(<WaylandListener />);

        await waitFor(() => expect(warning).toHaveBeenCalledTimes(1));
        expect(invoke).toHaveBeenCalledWith('get_wayland_inject_state');
        expect(warning.mock.calls[0][1]).toEqual({
            toastId: 'wayland-inject-unavailable',
            autoClose: false,
        });
        render(warning.mock.calls[0][0] as ReactElement);
        expect(screen.getByText('denied')).toBeTruthy();
    });

    it('lets rehydration supply the state after a null unavailable payload', async () => {
        invoke.mockResolvedValue(failure('init', 'denied'));
        render(<WaylandListener />);
        act(() => handlers.get('wayland-inject-unavailable')?.({ payload: null }));

        await waitFor(() => expect(warning).toHaveBeenCalledTimes(1));
        expect(invoke).toHaveBeenCalledWith('get_wayland_inject_state');
    });

    it('stays quiet before the first attempt and outside Wayland', async () => {
        render(<WaylandListener />);
        await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_wayland_inject_state'));
        expect(warning).not.toHaveBeenCalled();
    });

    it('does not warn while the first attempt is still pending', async () => {
        invoke.mockResolvedValue({ available: false, last_error: null, last_error_kind: null });
        render(<WaylandListener />);
        await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_wayland_inject_state'));
        expect(warning).not.toHaveBeenCalled();
    });

    it('dismisses the stale warning after a successful retry', () => {
        render(<WaylandListener />);
        act(() => handlers.get('wayland-inject-available')?.({ payload: null }));
        expect(dismiss).toHaveBeenCalledWith('wayland-inject-unavailable');
    });

    it('shows the generic Linux fix only for an initialization failure', () => {
        render(<WaylandListener />);
        act(() => handlers.get('wayland-inject-unavailable')?.({ payload: failure('init', 'denied') }));

        expect(warning).toHaveBeenCalledTimes(1);
        render(warning.mock.calls[0][0] as ReactElement);
        expect(screen.getByText(/sudo tee \/etc\/udev\/rules.d\/60-plumed-uinput.rules/)).toBeTruthy();
        expect(screen.getByText(/sudo udevadm trigger/)).toBeTruthy();
        expect(screen.getByRole('button', { name: 'Copy command' })).toBeTruthy();
        expect(screen.queryByText(/boot\.kernelModules/)).toBeNull();
    });

    it('shows merge and module-load instructions for a NixOS initialization failure', () => {
        distro.osName = 'NixOS';
        render(<WaylandListener />);
        act(() => handlers.get('wayland-inject-unavailable')?.({ payload: failure('init', 'denied') }));

        expect(warning).toHaveBeenCalledTimes(1);
        render(warning.mock.calls[0][0] as ReactElement);
        const config = screen.getByText(/boot\.kernelModules =/);
        expect(config.textContent).toContain('services.udev.extraRules');
        expect(config.textContent).toContain('TAG+="uaccess"');
        expect(config.textContent).not.toContain('sudo tee');
        expect(screen.getByText(/instead of declaring it again/)).toBeTruthy();
        expect(screen.getByText(/sudo nixos-rebuild switch && sudo modprobe uinput, or reboot/)).toBeTruthy();
        expect(screen.getByRole('button', { name: 'Copy' })).toBeTruthy();
    });

    it('shows the actual write error without init instructions, even on NixOS', () => {
        distro.osName = 'NixOS';
        render(<WaylandListener />);
        act(() =>
            handlers.get('wayland-inject-unavailable')?.({ payload: failure('write', 'paste: Input/output error') })
        );

        expect(warning).toHaveBeenCalledTimes(1);
        render(warning.mock.calls[0][0] as ReactElement);
        expect(screen.getByText('paste: Input/output error')).toBeTruthy();
        expect(
            screen.getByText(
                'Wayland keystroke injection failed. The next paste will retry with a fresh virtual keyboard. Dictations are saved in Dicter history.'
            )
        ).toBeTruthy();
        expect(screen.queryByText(/boot\.kernelModules/)).toBeNull();
        expect(screen.queryByText(/sudo nixos-rebuild/)).toBeNull();
        expect(screen.queryByRole('button', { name: /Copy/ })).toBeNull();
    });

    it('waits for both listeners before querying the startup state', async () => {
        holdAvailableListener = true;
        let releaseAvailable!: () => void;
        availableListenerGate = new Promise<void>((resolve) => {
            releaseAvailable = resolve;
        });
        render(<WaylandListener />);

        await act(async () => {
            await Promise.resolve();
            await Promise.resolve();
        });
        expect(invoke).not.toHaveBeenCalled();

        await act(async () => {
            releaseAvailable();
            await availableListenerGate;
        });
        await waitFor(() => expect(invoke).toHaveBeenCalledWith('get_wayland_inject_state'));
    });

    it('does not let a stale query response override a newer success event', async () => {
        let resolveState!: (state: MockInjectState | null) => void;
        invoke.mockImplementation(
            () =>
                new Promise<MockInjectState | null>((resolve) => {
                    resolveState = resolve;
                })
        );
        render(<WaylandListener />);
        await waitFor(() => expect(invoke).toHaveBeenCalled());

        act(() => handlers.get('wayland-inject-available')?.({ payload: null }));
        await act(async () => {
            resolveState(failure('init', 'stale denial'));
            await Promise.resolve();
        });

        expect(dismiss).toHaveBeenCalledWith('wayland-inject-unavailable');
        expect(warning).not.toHaveBeenCalled();
    });
});
