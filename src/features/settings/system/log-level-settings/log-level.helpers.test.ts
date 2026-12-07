import { describe, expect, it } from 'vitest';
import { isSensitiveLogLevel } from './log-level.helpers';

describe('isSensitiveLogLevel', () => {
    it('flags only debug and trace', () => {
        expect(isSensitiveLogLevel('debug')).toBe(true);
        expect(isSensitiveLogLevel('TRACE')).toBe(true);
        for (const level of ['off', 'error', 'warn', 'info']) {
            expect(isSensitiveLogLevel(level)).toBe(false);
        }
    });
});
