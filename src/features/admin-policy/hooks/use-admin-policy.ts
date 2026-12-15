import { AdminPolicy } from '../admin-policy.helpers';
import { cachedCommandHook } from './use-cached-command';

/** Plumed fork: the administrator's policy (`get_admin_policy`), `null` until loaded. */
export const useAdminPolicy = cachedCommandHook<AdminPolicy>('get_admin_policy', 'administrator policy');
