import { useSyncExternalStore } from 'react';

// Plumed fork (written with Claude Code): an open flag for a dialog mounted
// once (in the sidebar) that any component can open, even from inside a toast
// or another dialog.
export const createOpenStore = () => {
    let open = false;
    const listeners = new Set<() => void>();

    const setOpen = (value: boolean) => {
        open = value;
        listeners.forEach((listener) => listener());
    };

    const subscribe = (listener: () => void) => {
        listeners.add(listener);
        return () => {
            listeners.delete(listener);
        };
    };

    const useOpen = (): boolean => useSyncExternalStore(subscribe, () => open);

    return { setOpen, useOpen };
};
