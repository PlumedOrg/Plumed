import { describe, expect, it } from 'vitest';
import { migrateRule } from './types';

const base = {
    id: 'rule',
    trigger: 'un à 2',
    replacement: '1 à 2',
    enabled: true,
};

describe('migrateRule', () => {
    it('preserves the post-conversion flag in current and legacy rules', () => {
        expect(
            migrateRule({ ...base, match_mode: 'regex', after_number_conversion: true })
                .after_number_conversion
        ).toBe(true);
        expect(
            migrateRule({ ...base, exact_match: false, after_number_conversion: true })
                .after_number_conversion
        ).toBe(true);
    });

    it('leaves the flag absent on older rules', () => {
        expect(migrateRule({ ...base, exact_match: true }).after_number_conversion).toBeUndefined();
    });
});
