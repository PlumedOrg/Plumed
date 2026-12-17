import { describe, expect, it } from 'vitest';
import { isDebugOrTraceLevel, logsUserText } from './log-level.helpers';

describe('logsUserText', () => {
    it('flags only trace', () => {
        expect(logsUserText('TRACE')).toBe(true);
        for (const level of ['off', 'error', 'warn', 'info', 'debug']) {
            expect(logsUserText(level)).toBe(false);
        }
    });
});

describe('isDebugOrTraceLevel', () => {
    it('flags only debug and trace', () => {
        expect(isDebugOrTraceLevel('debug')).toBe(true);
        expect(isDebugOrTraceLevel('TRACE')).toBe(true);
        for (const level of ['off', 'error', 'warn', 'info']) {
            expect(isDebugOrTraceLevel(level)).toBe(false);
        }
    });
});
