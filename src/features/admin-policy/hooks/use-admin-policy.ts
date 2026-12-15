import { AdminPolicy } from '../admin-policy.helpers';
import { cachedCommandHook } from './use-cached-command';

/**
 * Plumed fork: the administrator's policy (`get_admin_policy`), `null` until
 * loaded (`AdminPolicyGate` holds the app until `useAdminPolicyLoaded`).
 */
export const { useValue: useAdminPolicy, useLoaded: useAdminPolicyLoaded } = cachedCommandHook<AdminPolicy>(
    'get_admin_policy',
    'administrator policy'
);
