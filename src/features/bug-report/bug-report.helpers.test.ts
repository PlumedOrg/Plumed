import { describe, expect, it } from 'vitest';
import { newIssueUrl } from './bug-report.helpers';

describe('newIssueUrl', () => {
    it('prefills the bug report form with the version and the debug information', () => {
        const toml = '[app]\nversion = "1.9.0"\n\n[connections]\n"github.com" = "ok (120 ms)"\n';
        const url = new URL(newIssueUrl('1.9.0', toml));
        expect(url.origin + url.pathname).toBe('https://github.com/PlumedOrg/Plumed/issues/new');
        expect(url.searchParams.get('template')).toBe('bug_report.yml');
        expect(url.searchParams.get('version')).toBe('1.9.0');
        expect(url.searchParams.get('debug')).toBe(toml);
    });
});
