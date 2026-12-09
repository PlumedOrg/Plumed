// Plumed fork (written with Claude Code): picks the release notes a user has
// not seen yet, from the bundled changelogs ("What's new" dialog) or from the
// notes of an app update (its dialog), which scripts/release_notes.py builds
// by joining several changelogs, each starting with "# Plumed <version>".

import { compareVersions } from './compare-versions';

export interface ChangelogEntry {
    version: string;
    markdown: string;
}

const HEADER = /^# Plumed (\S+)/;

/**
 * Splits joined release notes on their "# Plumed <version>" titles, in the
 * order they come. Empty when the notes do not start with such a title (notes
 * written by hand, published before 1.11.2).
 * Example: splitNotes("# Plumed 1.2.0 (date)\n- a\n# Plumed 1.1.0 (date)\n- b")
 * gives [{ version: "1.2.0", markdown: "# Plumed 1.2.0 (date)\n- a" },
 * { version: "1.1.0", markdown: "# Plumed 1.1.0 (date)\n- b" }].
 */
export const splitNotes = (notes: string): ChangelogEntry[] => {
    const entries: { version: string; lines: string[] }[] = [];
    for (const line of notes.trim().split('\n')) {
        const version = HEADER.exec(line.trim())?.[1];
        if (version != null) {
            entries.push({ version, lines: [line] });
            continue;
        }
        const last = entries[entries.length - 1];
        if (last == null) return [];
        last.lines.push(line);
    }
    return entries.map(({ version, lines }) => ({ version, markdown: lines.join('\n').trim() }));
};

/**
 * The entries after `from`, up to `to` included, newest first.
 * The betas of a release that is also listed are left out: its notes sum them up.
 * Example: with entries 1.5.0, 1.5.0-beta.2, 1.5.0-beta.1 and 1.4.0,
 * changesIn(entries, "1.4.0", "1.5.0-beta.2") gives 1.5.0-beta.2 and 1.5.0-beta.1,
 * changesIn(entries, "1.4.0", "1.5.0") gives only 1.5.0.
 */
export const changesIn = (entries: ChangelogEntry[], from: string, to: string): ChangelogEntry[] => {
    const inRange = entries
        .filter((entry) => compareVersions(entry.version, from) > 0 && compareVersions(entry.version, to) <= 0)
        .sort((a, b) => compareVersions(b.version, a.version));
    const releases = new Set(inRange.map((entry) => entry.version).filter((version) => !version.includes('-')));
    return inRange.filter((entry) => {
        const [release, pre] = entry.version.split('-', 2);
        return pre === undefined || !releases.has(release ?? '');
    });
};

/**
 * The parts of an update's notes to show to a user running `current`, offered `offered`:
 * the notes of every version in between (several updates at once), not only the newest.
 * Notes without version titles are shown whole, and so is the newest part if
 * none falls in between (a reinstall of the same version, say).
 * Example: notes for 1.12.0, 1.11.1, 1.11.0 and 1.10.1, current "1.11.0",
 * offered "1.12.0" gives the 1.12.0 and 1.11.1 parts.
 */
export const notesToOffer = (notes: string, current: string, offered: string): ChangelogEntry[] => {
    if (notes.trim() === '') return [];
    const entries = splitNotes(notes);
    if (entries.length === 0) return [{ version: offered, markdown: notes.trim() }];
    const unseen = changesIn(entries, current, offered);
    return unseen.length > 0 ? unseen : entries.slice(0, 1);
};
