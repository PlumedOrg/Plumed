import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AdminPolicy } from '../admin-policy.helpers';

// The policy is read once by the backend and never changes while Plumed runs,
// so one request serves every component.
let request: Promise<AdminPolicy> | null = null;

const loadPolicy = (): Promise<AdminPolicy> => {
    if (request == null) {
        request = invoke<AdminPolicy>('get_admin_policy');
        request.catch((e: unknown) => {
            console.error('Failed to load the administrator policy:', e);
            request = null;
        });
    }
    return request;
};

/** Plumed fork: the administrator's policy (`get_admin_policy`), `null` until loaded. */
export const useAdminPolicy = () => {
    const [policy, setPolicy] = useState<AdminPolicy | null>(null);
    useEffect(() => {
        let alive = true;
        loadPolicy()
            .then((loaded) => {
                if (alive) setPolicy(loaded);
            })
            .catch(() => undefined);
        return () => {
            alive = false;
        };
    }, []);
    return policy;
};
