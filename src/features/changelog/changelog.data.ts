// Plumed fork (written with Claude Code): the release notes of every version
// (changelog/<version>/CHANGELOG.md at the repository root), bundled at build
// time, for the "What's new" dialog shown after an update.

import { compareVersions } from './compare-versions';

const FILES = import.meta.glob<string>('/changelog/*/CHANGELOG.md', {
    query: '?raw',
    import: 'default',
    eager: true,
});

export interface ChangelogEntry {
    version: string;
    markdown: string;
}

/** Every bundled release note, newest first. */
export const CHANGELOG: ChangelogEntry[] = Object.entries(FILES)
    .map(([path, markdown]) => ({ version: path.split('/').slice(-2, -1)[0] ?? '', markdown }))
    .sort((a, b) => compareVersions(b.version, a.version));

/**
 * The notes of the versions after `from`, up to `to` included, newest first.
 * The betas of a release that is also listed are left out: its notes sum them up.
 * Example: changesBetween("1.4.0", "1.5.0-beta.2") gives the 1.5.0-beta.2 and 1.5.0-beta.1 notes,
 * changesBetween("1.4.0", "1.5.0") gives only the 1.5.0 notes.
 */
export const changesBetween = (from: string, to: string): ChangelogEntry[] => {
    const inRange = CHANGELOG.filter(
        (entry) => compareVersions(entry.version, from) > 0 && compareVersions(entry.version, to) <= 0
    );
    const releases = new Set(inRange.map((entry) => entry.version).filter((version) => !version.includes('-')));
    return inRange.filter((entry) => {
        const [release, pre] = entry.version.split('-', 2);
        return pre === undefined || !releases.has(release ?? '');
    });
};
