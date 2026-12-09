// Plumed fork (written with Claude Code): parsing and filtering of the log file
// lines shown in Settings > Logs.

export const LOG_LEVELS = ['ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE'] as const;
export type LogLevel = (typeof LOG_LEVELS)[number];

export interface LogEntry {
    id: number;
    date: string;
    time: string;
    /** `null` for a line that is not in the log format (the rest of an entry cut by a read). */
    level: LogLevel | null;
    target: string;
    message: string;
}

/** Text color of each level (no grey: TRACE is violet). */
export const LEVEL_COLORS: Record<LogLevel, string> = {
    ERROR: 'text-red-400',
    WARN: 'text-amber-400',
    INFO: 'text-sky-400',
    DEBUG: 'text-emerald-400',
    TRACE: 'text-violet-400',
};

/** Entries kept in the page; older ones are dropped (the file keeps them). */
export const MAX_ENTRIES = 5000;

// tauri-plugin-log's file format: `[2026-12-08][18:12:35][INFO][murmure_lib::remote_mic::session] message`.
const LINE = /^\[(\d{4}-\d{2}-\d{2})\]\[(\d{2}:\d{2}:\d{2})\]\[(ERROR|WARN|INFO|DEBUG|TRACE)\]\[([^\]]*)\] ?(.*)$/;

/** Our own crate's prefix, left out of the shown target. */
const OWN_CRATE = 'murmure_lib::';

export const shortTarget = (target: string): string =>
    target.startsWith(OWN_CRATE) ? target.slice(OWN_CRATE.length) : target;

/**
 * Splits whole lines of the log file into entries, ids counting from `firstId`.
 * A line not in the log format continues the previous entry (multi-line messages).
 */
export const parseLogText = (text: string, firstId: number): LogEntry[] => {
    const entries: LogEntry[] = [];
    for (const line of text.split('\n')) {
        if (line === '') {
            continue;
        }
        const match = LINE.exec(line);
        const previous = entries.length > 0 ? entries[entries.length - 1] : undefined;
        if (match != null) {
            const [, date, time, level, target, message] = match;
            entries.push({ id: firstId + entries.length, date, time, level: level as LogLevel, target, message });
        } else if (previous != null) {
            previous.message += `\n${line}`;
        } else {
            entries.push({ id: firstId, date: '', time: '', level: null, target: '', message: line });
        }
    }
    return entries;
};

/** `previous` followed by `added`, keeping the last `MAX_ENTRIES`. */
export const appendEntries = (previous: LogEntry[], added: LogEntry[]): LogEntry[] => {
    if (added.length === 0) {
        return previous;
    }
    return [...previous, ...added].slice(-MAX_ENTRIES);
};

/** Entries of the chosen levels whose message or target contains `query` (case ignored). */
export const filterEntries = (entries: LogEntry[], levels: ReadonlySet<LogLevel>, query: string): LogEntry[] => {
    const needle = query.trim().toLowerCase();
    return entries.filter(
        (entry) =>
            (entry.level == null || levels.has(entry.level)) &&
            (needle === '' ||
                entry.message.toLowerCase().includes(needle) ||
                entry.target.toLowerCase().includes(needle))
    );
};
