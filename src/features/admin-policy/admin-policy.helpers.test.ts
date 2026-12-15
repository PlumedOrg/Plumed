import { describe, expect, it } from 'vitest';
import {
    AdminPolicy,
    allowedSources,
    hidesRoute,
    hidesSettingsTab,
    locksMedicalDataUpdates,
} from './admin-policy.helpers';

const OPEN: AdminPolicy = {
    app_update_channel: null,
    allow_telemetry: true,
    allow_phone_mic: true,
    allow_local_api: true,
    allow_medical_data_updates: true,
    allow_cli_import: true,
    allow_speechmike: true,
    hidden_pages: [],
    hidden_settings_tabs: [],
    health_endpoint: false,
    phone_mic_relay: null,
    update_mirror: null,
    model_folder: null,
    allow_non_plumed_models: false,
    rules_folder: null,
};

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
});

describe('allowedSources', () => {
    const sources = [{ id: 'mic' }, { id: 'phone' }, { id: 'file' }];

    it('keeps PhoneMic unless the policy forbids it', () => {
        expect(allowedSources(sources, null)).toEqual(sources);
        expect(allowedSources(sources, OPEN)).toEqual(sources);
        expect(allowedSources(sources, { ...OPEN, allow_phone_mic: false })).toEqual([{ id: 'mic' }, { id: 'file' }]);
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
