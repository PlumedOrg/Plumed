import { describe, expect, it } from 'vitest';
import { ChangelogEntry, changesIn, notesToOffer, splitNotes } from './changelog.helpers';

const section = (version: string, line = `- change of ${version}`) =>
    `# Plumed ${version} (2026-12-10)\n\nChangements :\n\n${line}`;

// What scripts/release_notes.py writes in latest.json: whole changelogs, newest
// first, joined by a blank line.
const joined = (...versions: string[]) => versions.map((version) => section(version)).join('\n\n');

const versionsOf = (entries: ChangelogEntry[]) => entries.map((entry) => entry.version);

describe('splitNotes', () => {
    it('splits joined changelogs on their titles, keeping each one whole', () => {
        const entries = splitNotes(joined('1.12.0', '1.11.1', '1.11.0'));
        expect(versionsOf(entries)).toEqual(['1.12.0', '1.11.1', '1.11.0']);
        expect(entries[1]?.markdown).toBe(section('1.11.1'));
    });

    it('keeps a single changelog as one entry', () => {
        expect(splitNotes(section('1.11.1'))).toEqual([{ version: '1.11.1', markdown: section('1.11.1') }]);
    });

    it('gives nothing for notes without a leading title (hand-written notes)', () => {
        expect(splitNotes('- **Fixed** the overlay\n- Faster')).toEqual([]);
        expect(splitNotes('Intro\n# Plumed 1.0.0 (date)\n- a')).toEqual([]);
        expect(splitNotes('')).toEqual([]);
    });

    it('ignores surrounding blank lines and Windows line endings in titles', () => {
        const entries = splitNotes(`\n\n${section('1.2.0')}\r\n\n${section('1.1.0')}\n\n`);
        expect(versionsOf(entries)).toEqual(['1.2.0', '1.1.0']);
    });

    it('does not split on other level one titles or on "Plumed" inside a line', () => {
        const notes = `${section('1.2.0')}\n- # Plumed 9.9.9 is not a title\n# Autre titre`;
        expect(versionsOf(splitNotes(notes))).toEqual(['1.2.0']);
    });
});

describe('changesIn', () => {
    const entries = splitNotes(joined('1.5.0', '1.5.0-beta.2', '1.5.0-beta.1', '1.4.0', '1.3.0'));

    it('keeps the versions after `from` up to `to`, newest first', () => {
        expect(versionsOf(changesIn(entries, '1.3.0', '1.4.0'))).toEqual(['1.4.0']);
        expect(versionsOf(changesIn(entries, '1.0.0', '1.4.0'))).toEqual(['1.4.0', '1.3.0']);
    });

    it('drops the betas of a listed release', () => {
        expect(versionsOf(changesIn(entries, '1.3.0', '1.5.0'))).toEqual(['1.5.0', '1.4.0']);
    });

    it('keeps the betas while their release is not listed', () => {
        expect(versionsOf(changesIn(entries, '1.4.0', '1.5.0-beta.2'))).toEqual(['1.5.0-beta.2', '1.5.0-beta.1']);
        expect(versionsOf(changesIn(entries, '1.5.0-beta.1', '1.5.0-beta.2'))).toEqual(['1.5.0-beta.2']);
    });

    it('sorts entries given in any order', () => {
        const shuffled = [entries[3], entries[0], entries[4]].filter((entry) => entry != null);
        expect(versionsOf(changesIn(shuffled, '1.0.0', '2.0.0'))).toEqual(['1.5.0', '1.4.0', '1.3.0']);
    });
});

describe('notesToOffer', () => {
    const notes = joined('1.12.0', '1.11.1', '1.11.0', '1.10.1', '1.10.0');

    it('shows every version between the running one and the offered one', () => {
        expect(versionsOf(notesToOffer(notes, '1.10.1', '1.12.0'))).toEqual(['1.12.0', '1.11.1', '1.11.0']);
        expect(versionsOf(notesToOffer(notes, '1.10.0', '1.12.0'))).toEqual(['1.12.0', '1.11.1', '1.11.0', '1.10.1']);
    });

    it('shows only the newest version to a user one version behind', () => {
        expect(versionsOf(notesToOffer(notes, '1.11.1', '1.12.0'))).toEqual(['1.12.0']);
    });

    it('shows a beta user only the newer betas, and the release over its betas', () => {
        const beta = joined('1.12.0-beta.3', '1.12.0-beta.2', '1.12.0-beta.1', '1.11.1');
        expect(versionsOf(notesToOffer(beta, '1.12.0-beta.1', '1.12.0-beta.3'))).toEqual([
            '1.12.0-beta.3',
            '1.12.0-beta.2',
        ]);
        const release = joined('1.12.0', '1.12.0-beta.2', '1.12.0-beta.1', '1.11.1');
        expect(versionsOf(notesToOffer(release, '1.12.0-beta.1', '1.12.0'))).toEqual(['1.12.0']);
        expect(versionsOf(notesToOffer(release, '1.11.0', '1.12.0'))).toEqual(['1.12.0', '1.11.1']);
    });

    it('never shows notes newer than the offered version', () => {
        expect(versionsOf(notesToOffer(notes, '1.10.1', '1.11.1'))).toEqual(['1.11.1', '1.11.0']);
    });

    it('falls back to the newest part when nothing falls in between', () => {
        expect(versionsOf(notesToOffer(notes, '1.12.0', '1.12.0'))).toEqual(['1.12.0']);
        expect(versionsOf(notesToOffer(notes, '1.13.0', '1.12.0'))).toEqual(['1.12.0']);
    });

    it('shows hand-written notes whole, under the offered version', () => {
        expect(notesToOffer('  - **Corrigé** : le journal\n', '1.11.0', '1.11.1')).toEqual([
            { version: '1.11.1', markdown: '- **Corrigé** : le journal' },
        ]);
    });

    it('shows nothing for empty notes', () => {
        expect(notesToOffer('', '1.11.0', '1.11.1')).toEqual([]);
        expect(notesToOffer(' \n ', '1.11.0', '1.11.1')).toEqual([]);
    });
});
