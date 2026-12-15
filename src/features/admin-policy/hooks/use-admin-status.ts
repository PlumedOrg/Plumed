import { AdminStatus } from '../admin-policy.helpers';
import { cachedCommandHook } from './use-cached-command';

/** Plumed fork: whether an administrator manages this computer (`get_admin_status`), `null` until loaded. */
export const { useValue: useAdminStatus } = cachedCommandHook<AdminStatus>('get_admin_status', 'administrator status');
