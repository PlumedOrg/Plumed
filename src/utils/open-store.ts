import { useSyncExternalStore } from 'react';

// Plumed fork (written with Claude Code): state of a dialog mounted once (in
// the sidebar) that any component can open, even from inside a toast or
// another dialog.

/** A value any component can set and follow, for example what a dialog shows. */
export const createValueStore = <T>(initial: T) => {
    let value = initial;
    const listeners = new Set<() => void>();

    const set = (next: T) => {
        value = next;
        listeners.forEach((listener) => listener());
    };

    const subscribe = (listener: () => void) => {
        listeners.add(listener);
        return () => {
            listeners.delete(listener);
        };
    };

    const useValue = (): T => useSyncExternalStore(subscribe, () => value);

    return { set, useValue };
};

/** An open flag. */
export const createOpenStore = () => {
    const store = createValueStore(false);
    return { setOpen: store.set, useOpen: store.useValue };
};
