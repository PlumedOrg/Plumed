import { useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): whether a meeting recording runs or
// is still being transcribed (`MeetingState::is_running`), shared by the
// Réunion page and the sidebar, which locks Dicter and the Tutorial meanwhile.

let running = false;
let started = false;
const listeners = new Set<() => void>();

/** Also called by the page right after a start or a reset it made itself. */
export const setMeetingRunning = (value: boolean) => {
    running = value;
    listeners.forEach((listener) => listener());
};

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    if (!started) {
        started = true;
        invoke<boolean>('meeting_is_running')
            .then(setMeetingRunning)
            .catch((e: unknown) => logError('Failed to read whether a meeting runs', e));
        void listen('meeting-running', () => setMeetingRunning(true));
        void listen('meeting-idle', () => setMeetingRunning(false));
    }
    return () => {
        listeners.delete(listener);
    };
};

export const useMeetingRunning = (): boolean => useSyncExternalStore(subscribe, () => running);
