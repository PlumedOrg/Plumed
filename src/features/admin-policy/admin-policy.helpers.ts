// Plumed fork (written with Claude Code): the administrator's policy.json as
// `get_admin_policy` returns it (src-tauri/src/admin/policy.rs). The backend
// enforces it; the interface only hides and greys out what it forbids.

import { AppUpdateChannel } from '@/features/settings/settings.types';

export type AdminPage = 'tutorial' | 'meeting' | 'corrections';

export type AdminSettingsTab =
    | 'shortcuts'
    | 'audio'
    | 'online'
    | 'model'
    | 'overlay'
    | 'import-export'
    | 'advanced'
    | 'about'
    | 'logs';

export interface AdminPolicy {
    app_update_channel: AppUpdateChannel | null;
    allow_telemetry: boolean;
    allow_phone_mic: boolean;
    allow_local_api: boolean;
    allow_medical_data_updates: boolean;
    allow_cli_import: boolean;
    allow_speechmike: boolean;
    hidden_pages: AdminPage[];
    hidden_settings_tabs: AdminSettingsTab[];
    health_endpoint: boolean;
    /** PhoneMic relay every user must use (a normalized origin), or null. */
    phone_mic_relay: string | null;
    update_mirror: string | null;
    /** Folder of the speech model every user must use, or null. */
    model_folder: string | null;
    allow_non_plumed_models: boolean;
    /** Folder of the signed rules sets installed at launch, or null (locks the rules updates). */
    rules_folder: string | null;
}

/** The route of each page a policy can hide. */
export const PAGE_ROUTES: Record<AdminPage, string> = {
    tutorial: '/tutorial',
    meeting: '/meeting',
    corrections: '/corrections',
};

/** Whether the policy hides the page at `path` (`null` policy: not loaded yet, hides nothing). */
export const hidesRoute = (policy: AdminPolicy | null, path: string): boolean =>
    policy != null &&
    policy.hidden_pages.some((page) => path === PAGE_ROUTES[page] || path.startsWith(`${PAGE_ROUTES[page]}/`));

/** Whether the policy hides a settings tab (`general` can never be hidden). */
export const hidesSettingsTab = (policy: AdminPolicy | null, tab: string): boolean =>
    policy != null && policy.hidden_settings_tabs.some((hidden) => hidden === tab);

/** Audio source choices without PhoneMic when the policy forbids it. */
export const allowedSources = <T extends { id: string }>(options: T[], policy: AdminPolicy | null): T[] =>
    policy != null && !policy.allow_phone_mic ? options.filter((option) => option.id !== 'phone') : options;

/** Whether the policy locks the rules updates (forbidden, or imposed through `rules_folder`). */
export const locksMedicalDataUpdates = (policy: AdminPolicy | null): boolean =>
    policy != null && (!policy.allow_medical_data_updates || policy.rules_folder != null);
