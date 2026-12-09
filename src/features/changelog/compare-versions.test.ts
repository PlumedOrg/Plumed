import { describe, expect, it } from 'vitest';
import order from '../../../scripts/fixtures/version-order.json';
import { compareVersions } from './compare-versions';

describe('compareVersions', () => {
    it('sorts the shared fixture in its order (same as scripts/release_notes.py)', () => {
        const shuffled = [...order.ascending].reverse();
        expect(shuffled.sort(compareVersions)).toEqual(order.ascending);
    });

    it('compares every pair of the fixture consistently', () => {
        order.ascending.forEach((a, i) => {
            order.ascending.forEach((b, j) => {
                expect(Math.sign(compareVersions(a, b))).toBe(Math.sign(i - j));
            });
        });
    });

    it('puts a release after its betas and numbers numerically', () => {
        expect(compareVersions('1.4.0', '1.4.0-beta.5')).toBeGreaterThan(0);
        expect(compareVersions('1.10.0', '1.9.6')).toBeGreaterThan(0);
        expect(compareVersions('0.2.0-beta.10', '0.2.0-beta.2')).toBeGreaterThan(0);
        expect(compareVersions('1.11.1', '1.11.1')).toBe(0);
    });
});
