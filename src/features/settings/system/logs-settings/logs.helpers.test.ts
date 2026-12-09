import { describe, expect, it } from 'vitest';
import {
    appendEntries,
    filterEntries,
    LogEntry,
    LogLevel,
    MAX_ENTRIES,
    parseLogText,
    shortTarget,
} from './logs.helpers';

const TEXT = [
    '[2026-12-08][18:12:35][INFO][murmure_lib::remote_mic::session] Remote mic: the relay dropped the room',
    '[2026-12-08][18:12:36][ERROR][tauri_plugin_updater::updater] update endpoint failed',
    'second line of the error',
    '[2026-12-08][18:12:37][DEBUG][murmure_lib] Model loaded',
    '',
].join('\n');

describe('parseLogText', () => {
    it('reads the fields and joins continuation lines', () => {
        const entries = parseLogText(TEXT, 10);
        expect(entries.map((e) => [e.id, e.level, e.time])).toEqual([
            [10, 'INFO', '18:12:35'],
            [11, 'ERROR', '18:12:36'],
            [12, 'DEBUG', '18:12:37'],
        ]);
        expect(entries[0].target).toBe('murmure_lib::remote_mic::session');
        expect(entries[1].message).toBe('update endpoint failed\nsecond line of the error');
    });

    it('keeps a leading line that is not in the log format', () => {
        const [first] = parseLogText('rest of a cut entry\n', 0);
        expect(first).toMatchObject({ level: null, message: 'rest of a cut entry' });
    });
});

describe('filterEntries', () => {
    const entries = parseLogText(TEXT, 0);

    it('keeps the chosen levels', () => {
        const levels = new Set<LogLevel>(['ERROR', 'INFO']);
        expect(filterEntries(entries, levels, '').map((e) => e.level)).toEqual(['INFO', 'ERROR']);
    });

    it('matches the message and the target, case ignored', () => {
        const all = new Set<LogLevel>(['ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE']);
        expect(filterEntries(entries, all, 'RELAY').map((e) => e.id)).toEqual([0]);
        expect(filterEntries(entries, all, 'updater').map((e) => e.id)).toEqual([1]);
        expect(filterEntries(entries, all, 'second line').map((e) => e.id)).toEqual([1]);
    });
});

describe('appendEntries', () => {
    it('keeps the newest entries only', () => {
        const many: LogEntry[] = Array.from({ length: MAX_ENTRIES + 3 }, (_, id) => ({
            id,
            date: '',
            time: '',
            level: 'INFO',
            target: '',
            message: '',
        }));
        const kept = appendEntries([], many);
        expect(kept).toHaveLength(MAX_ENTRIES);
        expect(kept[0].id).toBe(3);
    });
});

describe('shortTarget', () => {
    it('drops our crate prefix only', () => {
        expect(shortTarget('murmure_lib::remote_mic::session')).toBe('remote_mic::session');
        expect(shortTarget('tauri_plugin_updater::updater')).toBe('tauri_plugin_updater::updater');
    });
});
