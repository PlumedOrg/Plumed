import { describe, expect, it } from 'vitest';
import { errorLines, needsProxyLogin } from './error-lines.helpers';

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

describe('needsProxyLogin', () => {
    it('spots a proxy asking for a login', () => {
        expect(
            needsProxyLogin(
                'huggingface.co: client error (Connect): tunnel error: proxy authorization required; models.plumed.fr: ...'
            )
        ).toBe(true);
        expect(needsProxyLogin('github.com: HTTP 407')).toBe(true);
    });

    it('ignores other failures', () => {
        expect(needsProxyLogin('huggingface.co: HTTP 403; models.plumed.fr: connection timed out')).toBe(false);
        expect(needsProxyLogin('HTTP 4070 bytes')).toBe(false);
    });
});
