import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { logError } from '@/components/lib/log';

interface Cached<T> {
    /** The command answered or failed (a failure counts as no value). */
    loaded: boolean;
    value: T | null;
}

/**
 * Plumed fork: hooks for a command whose answer never changes while Plumed
 * runs (the administrator's files are read once at launch), so one request
 * serves every component. `useValue` returns `null` until the answer arrives
 * or when the request failed (logged, and tried again by the next component);
 * `useLoaded` tells when that is settled. Once answered, a component mounting
 * later gets the value on its first render, so `AdminPolicyGate` can hold the
 * app until then and nothing ever renders with a `null` it should not have.
 */
export const cachedCommandHook = <T>(command: string, what: string) => {
    let request: Promise<T> | null = null;
    let answer: { value: T } | null = null;

    const load = (): Promise<T> => {
        if (request == null) {
            request = invoke<T>(command);
            request.then(
                (value) => {
                    answer = { value };
                },
                (e: unknown) => {
                    logError(`Failed to load the ${what}`, e);
                    request = null;
                }
            );
        }
        return request;
    };

    const useCached = (): Cached<T> => {
        const [state, setState] = useState<Cached<T>>(() =>
            answer != null ? { loaded: true, value: answer.value } : { loaded: false, value: null }
        );
        useEffect(() => {
            if (answer != null) return;
            let alive = true;
            load().then(
                (value) => {
                    if (alive) setState({ loaded: true, value });
                },
                () => {
                    if (alive) setState({ loaded: true, value: null });
                }
            );
            return () => {
                alive = false;
            };
        }, []);
        return state;
    };

    return {
        useValue: (): T | null => useCached().value,
        useLoaded: (): boolean => useCached().loaded,
    };
};
