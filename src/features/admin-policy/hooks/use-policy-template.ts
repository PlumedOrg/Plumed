import { cachedCommandHook } from './use-cached-command';

/** Plumed fork: every `policy.json` key with its default value, as JSON (`get_policy_template`), `null` until loaded. */
export const { useValue: usePolicyTemplate } = cachedCommandHook<string>('get_policy_template', 'policy template');
