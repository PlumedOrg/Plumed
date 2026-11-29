import { describe, expect, it } from 'vitest';
import { formatPercent } from './format-percent';

describe('formatPercent', () => {
    it('writes the number then % without a space', () => {
        expect(formatPercent(75)).toBe('75%');
        expect(formatPercent(0)).toBe('0%');
    });
});
