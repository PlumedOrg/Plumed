import { useSyncExternalStore } from 'react';

// Plumed fork (written with Claude Code): whether the bug report dialog is
// open. The dialog is mounted once (in the sidebar); any failure message can
// open it with `openBugReport()`, even from inside another dialog.

let open = false;
const listeners = new Set<() => void>();

export const setBugReportOpen = (value: boolean) => {
    open = value;
    listeners.forEach((listener) => listener());
};

export const openBugReport = () => setBugReportOpen(true);

const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
        listeners.delete(listener);
    };
};

export const useBugReportOpen = (): boolean => useSyncExternalStore(subscribe, () => open);
