// Plumed fork (written with Claude Code): for tests, the policy an empty
// policy.json gives (every lockable feature allowed, nothing imposed), as
// `Policy::default()` in src-tauri/src/admin/policy.rs.

import type { AdminPolicy } from './admin-policy.helpers';

export const OPEN_POLICY: AdminPolicy = {
    app_update_channel: null,
    telemetry: 'daily',
    allow_phone_mic: true,
    allow_local_api: true,
    allow_medical_data_updates: true,
    allow_cli_import: true,
    allow_command_line: true,
    allow_speechmike: true,
    allow_debug_logs: true,
    allow_saved_history: true,
    allow_kept_recordings: true,
    allow_meeting_backup: true,
    allow_clipboard_copy: true,
    allow_decoding_details: true,
    paste_method: null,
    hidden_pages: [],
    hidden_settings_tabs: [],
    health_endpoint: false,
    phone_mic_relay: null,
    update_mirror: null,
    model_folder: null,
    allow_non_plumed_models: false,
    rules_folder: null,
    institution_name: null,
    icon: null,
    primary_color: null,
};

/** The open policy with a PhoneMic relay imposed (or none), for tests. */
export const policyWithRelay = (relay: string | null): AdminPolicy => ({ ...OPEN_POLICY, phone_mic_relay: relay });
