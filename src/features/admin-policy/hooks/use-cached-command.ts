import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';

/**
 * Plumed fork: a hook for a command whose answer never changes while Plumed
 * runs (the administrator's files are read once at launch), so one request
 * serves every component. The hook returns `null` until the answer arrives;
 * a failed request is logged and tried again by the next component.
 */
export const cachedCommandHook = <T>(command: string, what: string) => {
    let request: Promise<T> | null = null;

    const load = (): Promise<T> => {
        if (request == null) {
            request = invoke<T>(command);
            request.catch((e: unknown) => {
                console.error(`Failed to load the ${what}:`, e);
                request = null;
            });
        }
        return request;
    };

    const useCached = (): T | null => {
        const [value, setValue] = useState<T | null>(null);
        useEffect(() => {
            let alive = true;
            load()
                .then((loaded) => {
                    if (alive) setValue(loaded);
                })
                .catch(() => undefined);
            return () => {
                alive = false;
            };
        }, []);
        return value;
    };
    return useCached;
};
