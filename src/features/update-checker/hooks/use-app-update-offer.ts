import { useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): the update the last check found
// (`app_update::pending_offer`), shared by the sidebar button, the version
// number, which shows "1.4.0 → 1.5.0-beta.1" while it is offered, and the
// update popup.

/** Mirrors `app_update::UpdateOffer`. */
export interface AppUpdateOffer {
    /** For example "1.5.0-beta.1". */
    version: string;
    /** Release notes from latest.json, empty when there are none. */
    notes: string;
    /** "Skip this version" was chosen for it: no popup, the sidebar button stays. */
    skipped: boolean;
    /** The installer for this computer, opened in the browser for an offline update. */
    installerUrl: string;
}

let offer: AppUpdateOffer | null = null;
let started = false;
const listeners = new Set<() => void>();

const setOffer = (found: AppUpdateOffer | null) => {
    offer = found;
    listeners.forEach((listener) => listener());
};

/** Reads the offer again, after a check that may have found nothing. */
export const refreshAppUpdateOffer = () =>
    invoke<AppUpdateOffer | null>('get_app_update_offer')
        .then(setOffer)
        .catch((e: unknown) => logError('Failed to get the app update found', e));

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    if (!started) {
        started = true;
        void refreshAppUpdateOffer();
        void listen<AppUpdateOffer>('app-update-available', (event) => setOffer(event.payload));
    }
    return () => {
        listeners.delete(listener);
    };
};

/** The offered update, null when there is none. */
export const useAppUpdateOffer = (): AppUpdateOffer | null => useSyncExternalStore(subscribe, () => offer);
