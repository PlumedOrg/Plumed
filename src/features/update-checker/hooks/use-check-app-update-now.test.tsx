// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, renderHook } from '@testing-library/react';

// Plumed fork: a manual check finding an update opens the update popup
// without a toast repeating it in the corner.

const offer = { version: '9.0.0', notes: '', skipped: true, installerUrl: '' };
const toastInfo = vi.fn();

vi.mock('@tauri-apps/api/core', () => ({
    Channel: class {},
    invoke: (command: string) =>
        command === 'check_app_update' || command === 'get_app_update_offer'
            ? Promise.resolve(offer)
            : Promise.reject(new Error(`unexpected ${command}`)),
}));
vi.mock('@tauri-apps/api/event', () => ({ listen: () => Promise.resolve(() => undefined) }));
vi.mock('@tauri-apps/plugin-process', () => ({ relaunch: vi.fn() }));
vi.mock('react-toastify', () => ({ toast: { info: toastInfo, error: vi.fn() } }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }), i18n: { t: (key: string) => key } }));

const { useCheckAppUpdateNow } = await import('./use-check-app-update-now');
const { useAppUpdateDialogRequested } = await import('../app-update-dialog/app-update-dialog-store');

afterEach(cleanup);

describe('useCheckAppUpdateNow', () => {
    it('opens the update popup without a toast when an update is found', async () => {
        const { result } = renderHook(() => ({
            check: useCheckAppUpdateNow(),
            requested: useAppUpdateDialogRequested(),
        }));
        expect(result.current.requested).toBe(false);
        await act(() => result.current.check.checkNow());
        expect(result.current.requested).toBe(true);
        expect(toastInfo).not.toHaveBeenCalled();
    });
});
