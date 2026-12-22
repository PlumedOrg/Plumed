import { describe, expect, it } from 'vitest';
import { frozenMs } from './freeze-log';

describe('frozenMs', () => {
    it('ignores the usual timer jitter', () => {
        expect(frozenMs(4, true)).toBeNull();
        expect(frozenMs(499, true)).toBeNull();
    });

    it('reports a noticeable freeze of a visible window', () => {
        expect(frozenMs(2400.4, true)).toBe(2400);
    });

    it('ignores hidden windows and a computer waking up', () => {
        expect(frozenMs(2400, false)).toBeNull();
        expect(frozenMs(3_600_000, true)).toBeNull();
    });
});
