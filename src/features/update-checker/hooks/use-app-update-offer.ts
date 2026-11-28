import { useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

// Plumed fork (written with Claude Code): the version the last update check
// found (`app_update::pending_version`), shared by the sidebar button and the
// version number, which shows "1.4.0 → 1.5.0-beta.1" while it is offered.

let offer: string | null = null;
let started = false;
const listeners = new Set<() => void>();

const setOffer = (version: string | null) => {
    offer = version;
    listeners.forEach((listener) => listener());
};

/** Reads the offer again, after a check that may have found nothing. */
export const refreshAppUpdateOffer = () =>
    invoke<string | null>('get_app_update_offer')
        .then(setOffer)
        .catch((e: unknown) => console.error('Failed to get the app update found:', e));

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    if (!started) {
        started = true;
        void refreshAppUpdateOffer();
        void listen<string>('app-update-available', (event) => setOffer(event.payload));
    }
    return () => {
        listeners.delete(listener);
    };
};

/** The offered version, for example "1.5.0-beta.1", null when there is none. */
export const useAppUpdateOffer = (): string | null => useSyncExternalStore(subscribe, () => offer);
