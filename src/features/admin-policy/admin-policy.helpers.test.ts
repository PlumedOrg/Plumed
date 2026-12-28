import { describe, expect, it } from 'vitest';
import {
    AdminPolicy,
    allowedSources,
    allowsPhoneMic,
    allowsSpeechMike,
    brandingApplied,
    contrastForeground,
    forbids,
    hidesRoute,
    hidesSettingsTab,
    isAdminLockedError,
    isInstitutional,
    locksMedicalDataUpdates,
    pinsPasteMethod,
    policyRestrictions,
} from './admin-policy.helpers';
import { OPEN_POLICY } from '@/features/admin-policy/admin-policy.fixtures';

const OPEN = OPEN_POLICY;

describe('hidesRoute', () => {
    it('hides nothing while the policy is not loaded or allows everything', () => {
        expect(hidesRoute(null, '/meeting')).toBe(false);
        expect(hidesRoute(OPEN, '/meeting')).toBe(false);
    });

    it('hides the page and its sub-routes, not routes that only share a prefix', () => {
        const policy = { ...OPEN, hidden_pages: ['meeting' as const] };
        expect(hidesRoute(policy, '/meeting')).toBe(true);
        expect(hidesRoute(policy, '/meeting/details')).toBe(true);
        expect(hidesRoute(policy, '/meetings')).toBe(false);
        expect(hidesRoute(policy, '/')).toBe(false);
    });
});

describe('hidesSettingsTab', () => {
    it('hides only the listed tabs', () => {
        const policy = { ...OPEN, hidden_settings_tabs: ['logs' as const] };
        expect(hidesSettingsTab(policy, 'logs')).toBe(true);
        expect(hidesSettingsTab(policy, 'general')).toBe(false);
        expect(hidesSettingsTab(null, 'logs')).toBe(false);
    });

    it('never hides General or About, even from a hand-made policy', () => {
        const policy = { ...OPEN, hidden_settings_tabs: ['general', 'about'] as unknown as AdminPolicy['hidden_settings_tabs'] };
        expect(hidesSettingsTab(policy, 'general')).toBe(false);
        expect(hidesSettingsTab(policy, 'about')).toBe(false);
    });
});

describe('allowedSources', () => {
    const sources = [{ id: 'mic' }, { id: 'phone' }, { id: 'file' }];

    it('keeps PhoneMic unless the policy forbids it', () => {
        expect(allowedSources(sources, null)).toEqual(sources);
        expect(allowedSources(sources, OPEN)).toEqual(sources);
        expect(allowedSources(sources, { ...OPEN, allow_phone_mic: false })).toEqual([{ id: 'mic' }, { id: 'file' }]);
    });
});

describe('allowsPhoneMic', () => {
    it('allows PhoneMic unless the policy forbids it', () => {
        expect(allowsPhoneMic(null)).toBe(true);
        expect(allowsPhoneMic(OPEN)).toBe(true);
        expect(allowsPhoneMic({ ...OPEN, allow_phone_mic: false })).toBe(false);
    });
});

describe('allowsSpeechMike', () => {
    it('shows the SpeechMike switch unless the policy forbids it', () => {
        expect(allowsSpeechMike(null)).toBe(true);
        expect(allowsSpeechMike(OPEN)).toBe(true);
        expect(allowsSpeechMike({ ...OPEN, allow_speechmike: false })).toBe(false);
    });
});

describe('locksMedicalDataUpdates', () => {
    it('locks the rules updates when forbidden or when a rules folder is imposed', () => {
        expect(locksMedicalDataUpdates(null)).toBe(false);
        expect(locksMedicalDataUpdates(OPEN)).toBe(false);
        expect(locksMedicalDataUpdates({ ...OPEN, allow_medical_data_updates: false })).toBe(true);
        expect(locksMedicalDataUpdates({ ...OPEN, rules_folder: '/etc/plumed/rules' })).toBe(true);
    });
});

describe('isInstitutional', () => {
    const status = { policy: 'none' as const, preset_applied: false, folder: '/etc/plumed', warnings: [] };

    it('counts an applied or unreadable policy and an applied preset, not a missing or ignored policy', () => {
        expect(isInstitutional(status)).toBe(false);
        expect(isInstitutional({ ...status, policy: 'untrusted' })).toBe(false);
        expect(isInstitutional({ ...status, policy: 'applied' })).toBe(true);
        expect(isInstitutional({ ...status, policy: 'unreadable' })).toBe(true);
        expect(isInstitutional({ ...status, preset_applied: true })).toBe(true);
    });
});

describe('policyRestrictions', () => {
    it('lists nothing for a policy that allows everything', () => {
        expect(policyRestrictions(OPEN)).toEqual([]);
    });

    it('says when usage statistics are only sent weekly', () => {
        expect(policyRestrictions({ ...OPEN, telemetry: 'weekly' })).toEqual([
            { text: 'Usage statistics are sent at most once a week.' },
        ]);
    });

    it('lists what the policy sets, in the order of the Settings tabs, with imposed places as details', () => {
        const policy: AdminPolicy = {
            ...OPEN,
            hidden_pages: ['meeting'],
            hidden_settings_tabs: ['logs'],
            allow_speechmike: false,
            app_update_channel: 'disabled',
            rules_folder: '/srv/rules',
            update_mirror: 'https://mirror.example',
            telemetry: 'no_i_really_dont_want_to_contribute_to_the_plumed_dev_statistics',
            phone_mic_relay: 'https://relay.example',
            model_folder: '/srv/model',
            allow_local_api: false,
            allow_cli_import: false,
        };
        expect(policyRestrictions(policy)).toEqual([
            { text: 'The Meeting page is hidden.' },
            { text: 'Some settings tabs are hidden.' },
            { text: 'Philips SpeechMike buttons are turned off.' },
            { text: 'Automatic app update checks are turned off.' },
            { text: 'Medical rules come from a folder set by the administrator:', detail: '/srv/rules' },
            { text: 'Downloads and updates come from a server set by the administrator:', detail: 'https://mirror.example' },
            { text: 'Usage statistics are turned off.' },
            { text: 'PhoneMic relay set by the administrator:', detail: 'https://relay.example' },
            { text: 'Speech model set by the administrator:', detail: '/srv/model' },
            { text: 'The local transcription API is turned off.' },
            { text: 'Importing settings from the command line is turned off.' },
        ]);
    });

    it('names only the command line lock when it also covers import', () => {
        const policy: AdminPolicy = { ...OPEN, allow_cli_import: false, allow_command_line: false };
        expect(policyRestrictions(policy)).toEqual([{ text: 'The plumed command line is turned off.' }]);
    });

    it('lists the privacy locks after the SpeechMike', () => {
        const policy: AdminPolicy = {
            ...OPEN,
            allow_speechmike: false,
            paste_method: 'direct',
            allow_clipboard_copy: false,
            allow_saved_history: false,
            allow_kept_recordings: false,
            allow_debug_logs: false,
            allow_meeting_backup: false,
            allow_decoding_details: false,
        };
        expect(policyRestrictions(policy)).toEqual([
            { text: 'Philips SpeechMike buttons are turned off.' },
            { text: 'Text insertion: Direct (type text).' },
            { text: 'Transcriptions are not left in the clipboard.' },
            { text: 'The history stays in memory only.' },
            { text: 'Audio recordings are deleted after transcription.' },
            { text: 'Debug and trace logs are turned off.' },
            { text: 'The meeting backup is turned off.' },
            { text: 'Decoding details are turned off.' },
        ]);
    });

    it('says the rules updates are off only when no rules folder replaces them', () => {
        expect(policyRestrictions({ ...OPEN, allow_medical_data_updates: false })).toEqual([
            { text: 'Medical rules updates are turned off.' },
        ]);
        expect(policyRestrictions({ ...OPEN, allow_phone_mic: false, app_update_channel: 'stable' })).toEqual([
            { text: 'App updates: stable versions only.' },
            { text: 'PhoneMic is turned off.' },
        ]);
    });
});

describe('contrastForeground', () => {
    it('puts white on dark colors and black on light ones', () => {
        expect(contrastForeground('#000000')).toBe('#ffffff');
        expect(contrastForeground('#ffffff')).toBe('#000000');
        expect(contrastForeground('#1e3a8a')).toBe('#ffffff');
        expect(contrastForeground('#ffd700')).toBe('#000000');
    });

    it('picks the higher WCAG contrast near the middle and ignores case', () => {
        // #777777: luminance 0.184, contrast 4.69 with black and 4.48 with white.
        expect(contrastForeground('#777777')).toBe('#000000');
        // #757575: luminance 0.178, contrast 4.56 with black and 4.61 with white.
        expect(contrastForeground('#757575')).toBe('#ffffff');
        expect(contrastForeground('#FFD700')).toBe('#000000');
    });
});

describe('brandingApplied', () => {
    it('lists nothing without branding, and a name alone is not listed', () => {
        expect(brandingApplied(OPEN)).toEqual([]);
        expect(brandingApplied({ ...OPEN, institution_name: 'CH Vauclaire' })).toEqual([]);
    });

    it('lists the icon and the color', () => {
        expect(
            brandingApplied({ ...OPEN, icon: '/etc/plumed/logo.png', primary_color: '#1e3a8a' })
        ).toEqual(['custom icon', 'custom color']);
    });
});

describe('privacy locks', () => {
    it('forbid nothing while no policy could be read or the policy allows everything', () => {
        expect(forbids(null, 'allow_debug_logs')).toBe(false);
        expect(forbids(OPEN, 'allow_saved_history')).toBe(false);
        expect(pinsPasteMethod(null)).toBe(false);
        expect(pinsPasteMethod(OPEN)).toBe(false);
    });

    it('forbid only the key the policy turns off', () => {
        const policy: AdminPolicy = { ...OPEN, allow_kept_recordings: false };
        expect(forbids(policy, 'allow_kept_recordings')).toBe(true);
        expect(forbids(policy, 'allow_clipboard_copy')).toBe(false);
        expect(pinsPasteMethod({ ...OPEN, paste_method: 'ctrl_v' })).toBe(true);
    });

    it('recognize the error of a locked setting only', () => {
        expect(isAdminLockedError('Locked by the administrator (policy.json)')).toBe(true);
        expect(isAdminLockedError('Failed to save settings')).toBe(false);
        expect(isAdminLockedError(new Error('Locked by the administrator (policy.json)'))).toBe(false);
    });
});
