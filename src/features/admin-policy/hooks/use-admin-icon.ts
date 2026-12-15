import { cachedCommandHook } from './use-cached-command';

/**
 * Plumed fork: the administrator's icon (policy key `icon`) as a data URL
 * (`get_admin_icon`), `null` until loaded or without one. Only ever render it
 * as an `<img src>`: an SVG shown that way cannot run scripts.
 */
export const { useValue: useAdminIcon, useLoaded: useAdminIconLoaded } = cachedCommandHook<string | null>(
    'get_admin_icon',
    'administrator icon'
);
