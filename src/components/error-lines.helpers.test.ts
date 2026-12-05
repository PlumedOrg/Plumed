import { describe, expect, it } from 'vitest';
import { errorLines } from './error-lines.helpers';

describe('errorLines', () => {
    it('gives one line per source', () => {
        expect(errorLines('huggingface.co: HTTP 403; models.plumed.fr: connection timed out')).toEqual([
            'huggingface.co: HTTP 403',
            'models.plumed.fr: connection timed out',
        ]);
    });

    it('keeps a single error whole and drops empty parts', () => {
        expect(errorLines('disk full')).toEqual(['disk full']);
        expect(errorLines(' a ;  ; b ')).toEqual(['a', 'b']);
        expect(errorLines('')).toEqual([]);
    });
});
