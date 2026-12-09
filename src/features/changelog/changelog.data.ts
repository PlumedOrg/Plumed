// Plumed fork (written with Claude Code): the release notes of every version
// (changelog/<version>/CHANGELOG.md at the repository root), bundled at build
// time, for the "What's new" dialog shown after an update.

import { ChangelogEntry, changesIn } from './changelog.helpers';
import { compareVersions } from './compare-versions';

const FILES = import.meta.glob<string>('/changelog/*/CHANGELOG.md', {
    query: '?raw',
    import: 'default',
    eager: true,
});

/** Every bundled release note, newest first. */
export const CHANGELOG: ChangelogEntry[] = Object.entries(FILES)
    .map(([path, markdown]) => ({ version: path.split('/').slice(-2, -1)[0] ?? '', markdown }))
    .sort((a, b) => compareVersions(b.version, a.version));

/**
 * The bundled notes of the versions after `from`, up to `to` included, newest first (see `changesIn`).
 * Example: changesBetween("1.4.0", "1.5.0") gives only the 1.5.0 notes, not its betas.
 */
export const changesBetween = (from: string, to: string): ChangelogEntry[] => changesIn(CHANGELOG, from, to);
