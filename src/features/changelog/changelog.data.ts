// Plumed fork (written with Claude Code): the release notes of every version
// (changelog/<version>/CHANGELOG.md at the repository root), bundled at build
// time, for the "What's new" dialog shown after an update.

const FILES = import.meta.glob<string>('/changelog/*/CHANGELOG.md', {
    query: '?raw',
    import: 'default',
    eager: true,
});

export interface ChangelogEntry {
    version: string;
    markdown: string;
}

/**
 * Splits a version into numbers, then the pre-release part.
 * Example: parseVersion("1.5.0-beta.2") gives { main: [1, 5, 0], pre: ["beta", 2] }.
 */
const parseVersion = (version: string) => {
    const [main, pre] = version.split('-', 2);
    return {
        main: main.split('.').map(Number),
        pre: pre === undefined ? null : pre.split('.').map((part) => (/^\d+$/.test(part) ? Number(part) : part)),
    };
};

/**
 * Negative when `a` is older than `b`, zero when equal, positive when newer.
 * A release is newer than its betas: 1.4.0-beta.5 < 1.4.0 < 1.5.0-beta.1.
 */
export const compareVersions = (a: string, b: string): number => {
    const va = parseVersion(a);
    const vb = parseVersion(b);
    for (let i = 0; i < Math.max(va.main.length, vb.main.length); i++) {
        const diff = (va.main[i] ?? 0) - (vb.main[i] ?? 0);
        if (diff !== 0) return diff;
    }
    if (va.pre === null || vb.pre === null) return (va.pre === null ? 1 : 0) - (vb.pre === null ? 1 : 0);
    for (let i = 0; i < Math.max(va.pre.length, vb.pre.length); i++) {
        const pa = va.pre[i];
        const pb = vb.pre[i];
        if (pa === pb) continue;
        if (pa === undefined) return -1;
        if (pb === undefined) return 1;
        if (typeof pa === 'number' && typeof pb === 'number') return pa - pb;
        return String(pa) < String(pb) ? -1 : 1;
    }
    return 0;
};

/** Every bundled release note, newest first. */
export const CHANGELOG: ChangelogEntry[] = Object.entries(FILES)
    .map(([path, markdown]) => ({ version: path.split('/').slice(-2, -1)[0] ?? '', markdown }))
    .sort((a, b) => compareVersions(b.version, a.version));

/**
 * The notes of the versions after `from`, up to `to` included, newest first.
 * Example: changesBetween("1.4.0", "1.5.0-beta.2") gives the 1.5.0-beta.2 and 1.5.0-beta.1 notes.
 */
export const changesBetween = (from: string, to: string): ChangelogEntry[] =>
    CHANGELOG.filter((entry) => compareVersions(entry.version, from) > 0 && compareVersions(entry.version, to) <= 0);
