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
    | 'logs';

/** How often usage statistics may be sent; the long value forbids them. */
export type TelemetryFrequency =
    | 'daily'
    | 'weekly'
    | 'no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics';

export interface AdminPolicy {
    app_update_channel: AppUpdateChannel | null;
    telemetry: TelemetryFrequency;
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
    /** Branding (locks nothing): the institution's name shown in the sidebar header, or null. */
    institution_name: string | null;
    /** Path of the institution's icon (read through `get_admin_icon`), or null. */
    icon: string | null;
    /** Primary color as `#rrggbb`, or null. */
    primary_color: string | null;
}

/** Whether the policy forbids usage statistics (`null` policy: none could be read, forbids nothing). */
export const forbidsTelemetry = (policy: AdminPolicy | null): boolean =>
    policy != null && policy.telemetry === 'no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics';

/** The route of each page a policy can hide. */
export const PAGE_ROUTES: Record<AdminPage, string> = {
    tutorial: '/tutorial',
    meeting: '/meeting',
    corrections: '/corrections',
};

/** Whether the policy hides the page at `path` (`null` policy: none could be read, hides nothing). */
export const hidesRoute = (policy: AdminPolicy | null, path: string): boolean =>
    policy != null &&
    policy.hidden_pages.some((page) => path === PAGE_ROUTES[page] || path.startsWith(`${PAGE_ROUTES[page]}/`));

/** Tabs no policy can hide: General, and About (author, credits, licenses). */
const ALWAYS_SHOWN_TABS = new Set(['general', 'about']);

/** Whether the policy hides a settings tab (`general` and `about` can never be hidden). */
export const hidesSettingsTab = (policy: AdminPolicy | null, tab: string): boolean =>
    policy != null && !ALWAYS_SHOWN_TABS.has(tab) && policy.hidden_settings_tabs.some((hidden) => hidden === tab);

/** Audio source choices without PhoneMic when the policy forbids it. */
export const allowedSources = <T extends { id: string }>(options: T[], policy: AdminPolicy | null): T[] =>
    policy != null && !policy.allow_phone_mic ? options.filter((option) => option.id !== 'phone') : options;

/** Whether the Philips SpeechMike switch shows (Windows only, decided by the caller): unless the policy forbids it. */
export const allowsSpeechMike = (policy: AdminPolicy | null): boolean => policy == null || policy.allow_speechmike;

/** Whether the policy locks the rules updates (forbidden, or imposed through `rules_folder`). */
export const locksMedicalDataUpdates = (policy: AdminPolicy | null): boolean =>
    policy != null && (!policy.allow_medical_data_updates || policy.rules_folder != null);

/** What became of policy.json at launch (`PolicyStatus` in policy.rs). */
export type PolicyStatus = 'none' | 'applied' | 'unreadable' | 'untrusted';

/** `get_admin_status`: whether an administrator manages this computer. */
export interface AdminStatus {
    policy: PolicyStatus;
    /** The administrator's preset.murmure is the one applied to these settings. */
    preset_applied: boolean;
    /** The machine folder where the administrator's files go. */
    folder: string | null;
    /** Problems met with the administrator's files (ignored key or file, refused folder), as logged. */
    warnings: string[];
}

/** Whether the institution manages Plumed (a policy, even one that could not be read, or a preset). */
export const isInstitutional = (status: AdminStatus): boolean =>
    status.policy === 'applied' || status.policy === 'unreadable' || status.preset_applied;

/** One thing the policy sets: an English sentence (a translation key) and, for an imposed place, its path or address. */
export interface Restriction {
    text: string;
    detail?: string;
}

const HIDDEN_PAGE_TEXT: Record<AdminPage, string> = {
    tutorial: 'The Tutorial page is hidden.',
    meeting: 'The Meeting page is hidden.',
    corrections: 'The Corrections page is hidden.',
};

const CHANNEL_TEXT: Record<AppUpdateChannel, string> = {
    stable: 'App updates: stable versions only.',
    beta: 'App updates: beta versions included.',
    disabled: 'Automatic app update checks are turned off.',
};

/** What the policy sets, in the order of the Settings tabs, for the institutional mode card. */
export const policyRestrictions = (policy: AdminPolicy): Restriction[] => {
    const restrictions: Restriction[] = [];
    const add = (when: boolean, text: string, detail: string | null = null) => {
        if (when) restrictions.push(detail == null ? { text } : { text, detail });
    };
    policy.hidden_pages.forEach((page) => add(true, HIDDEN_PAGE_TEXT[page]));
    add(policy.hidden_settings_tabs.length > 0, 'Some settings tabs are hidden.');
    add(!policy.allow_speechmike, 'Philips SpeechMike buttons are turned off.');
    if (policy.app_update_channel != null) add(true, CHANNEL_TEXT[policy.app_update_channel]);
    add(
        policy.rules_folder != null,
        'Medical rules come from a folder set by the administrator:',
        policy.rules_folder,
    );
    add(policy.rules_folder == null && !policy.allow_medical_data_updates, 'Medical rules updates are turned off.');
    add(
        policy.update_mirror != null,
        'Downloads and updates come from a server set by the administrator:',
        policy.update_mirror,
    );
    add(forbidsTelemetry(policy), 'Usage statistics are turned off.');
    add(policy.telemetry === 'weekly', 'Usage statistics are sent at most once a week.');
    add(!policy.allow_phone_mic, 'PhoneMic is turned off.');
    add(policy.phone_mic_relay != null, 'PhoneMic relay set by the administrator:', policy.phone_mic_relay);
    add(policy.model_folder != null, 'Speech model set by the administrator:', policy.model_folder);
    add(!policy.allow_local_api, 'The local transcription API is turned off.');
    add(!policy.allow_cli_import, 'Importing settings from the command line is turned off.');
    return restrictions;
};

/** Relative luminance of one sRGB channel (0 to 255), as WCAG defines it. */
const channelLuminance = (value: number): number => {
    const c = value / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};

/** WCAG relative luminance of a `#rrggbb` color. */
const luminance = (hex: string): number => {
    const [r, g, b] = [1, 3, 5].map((start) => channelLuminance(parseInt(hex.slice(start, start + 2), 16)));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

/** WCAG contrast ratio of two luminances. */
const contrast = (a: number, b: number): number => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);

/** Black or white, whichever reads better on the `#rrggbb` background (higher WCAG contrast). */
export const contrastForeground = (hex: string): '#000000' | '#ffffff' => {
    const background = luminance(hex);
    return contrast(background, 0) >= contrast(background, 1) ? '#000000' : '#ffffff';
};

/** The branding the policy applies, as English sentences (translation keys), for the institutional mode card. */
export const brandingApplied = (policy: AdminPolicy): string[] => {
    const applied: string[] = [];
    if (policy.icon != null) {
        applied.push('custom icon');
    }
    if (policy.primary_color != null) {
        applied.push('custom color');
    }
    return applied;
};
