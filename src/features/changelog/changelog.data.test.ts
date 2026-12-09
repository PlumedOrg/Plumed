import { describe, expect, it } from 'vitest';
import { CHANGELOG, changesBetween } from './changelog.data';
import { notesToOffer, splitNotes } from './changelog.helpers';

const versions = CHANGELOG.map((entry) => entry.version);

describe('bundled changelogs', () => {
    it('are all bundled', () => {
        expect(versions.length).toBeGreaterThan(30);
        expect(versions).toContain('1.11.1');
        expect(versions).toContain('0.2.0-beta.1');
    });

    it('each start with "# Plumed <its folder version> (" and have no other title', () => {
        for (const entry of CHANGELOG) {
            const lines = entry.markdown.trim().split('\n');
            expect(lines[0], entry.version).toMatch(new RegExp(`^# Plumed ${entry.version.replace(/\./g, '\\.')} \\(`));
            expect(
                lines.slice(1).filter((line) => line.startsWith('# ')),
                entry.version
            ).toEqual([]);
        }
    });

    it('each split back to themselves, so joined changelogs split per version', () => {
        for (const entry of CHANGELOG) {
            expect(splitNotes(entry.markdown)).toEqual([{ version: entry.version, markdown: entry.markdown.trim() }]);
        }
        const joined = CHANGELOG.map((entry) => entry.markdown.trim()).join('\n\n');
        expect(splitNotes(joined).map((entry) => entry.version)).toEqual(versions);
    });

    it('are sorted newest first', () => {
        expect(versions[0]).not.toContain('-');
        expect(versions[versions.length - 1]).toBe('0.2.0-beta.1');
    });

    it('give the right notes for a real multi-version update (1.10.1 to 1.11.1)', () => {
        expect(changesBetween('1.10.1', '1.11.1').map((entry) => entry.version)).toEqual(['1.11.1', '1.11.0']);
        const notes = CHANGELOG.map((entry) => entry.markdown).join('\n\n');
        expect(notesToOffer(notes, '1.10.1', '1.11.1').map((entry) => entry.version)).toEqual(['1.11.1', '1.11.0']);
    });

    it('leave out the betas of a release ("What\'s new" after 1.9.6 to 1.10.0)', () => {
        expect(changesBetween('1.9.6', '1.10.0').map((entry) => entry.version)).toEqual(['1.10.0']);
    });
});
