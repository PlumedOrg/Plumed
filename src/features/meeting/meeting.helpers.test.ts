import { describe, expect, it } from 'vitest';
import { formatDuration, formatLine, lineTimestamp, speakerLetter, speakerName } from './meeting.helpers';
import { TimestampOptions } from './meeting.types';

const options = (overrides: Partial<TimestampOptions> = {}): TimestampOptions => ({
    enabled: true,
    startClock: '',
    offsetSecs: 0,
    anchors: [],
    ...overrides,
});

describe('formatDuration', () => {
    it('writes hours, minutes and seconds', () => {
        expect(formatDuration(3725.4)).toBe('01:02:05');
        expect(formatDuration(-3)).toBe('00:00:00');
    });
});

describe('lineTimestamp', () => {
    it('uses the start clock when given, wrapping past midnight', () => {
        expect(lineTimestamp(65, options({ startClock: '14:00' }))).toBe('14:01:05');
        expect(lineTimestamp(120, options({ startClock: '23:59' }))).toBe('00:01:00');
        expect(lineTimestamp(0, options({ startClock: '00:00', offsetSecs: -60 }))).toBe('23:59:00');
    });

    it('uses the clock time of the recording holding the line', () => {
        const wallMs = new Date(2026, 10, 29, 14, 3, 10).getTime();
        const anchors = [
            { audioSecs: 0, wallMs: null },
            { audioSecs: 100, wallMs },
        ];
        expect(lineTimestamp(165, options({ anchors }))).toBe('14:04:15');
        // before the microphone recording: a file, no clock time
        expect(lineTimestamp(50, options({ anchors }))).toBe('00:00:50');
    });

    it('falls back to the time since the start, shifted by the offset', () => {
        expect(lineTimestamp(65, options({ offsetSecs: 10 }))).toBe('00:01:15');
    });

    it('maps the real time across a gap between recordings', () => {
        // microphone 14:00:00-14:00:10 (10 s of timeline), a 30 s pause the
        // backend inserted (timeline 10-40 s), then a recording from 14:00:40
        const first = new Date(2026, 10, 29, 14, 0, 0).getTime();
        const second = new Date(2026, 10, 29, 14, 0, 40).getTime();
        const anchors = [
            { audioSecs: 0, wallMs: first },
            { audioSecs: 40, wallMs: second },
        ];
        // 5 s into the second recording: timeline 45 s, wall 14:00:45
        expect(lineTimestamp(45, options({ anchors }))).toBe('14:00:45');
        // still in the first recording
        expect(lineTimestamp(5, options({ anchors }))).toBe('14:00:05');
    });
});

describe('speakers', () => {
    it('names A to Z then numbers', () => {
        expect(speakerLetter(0)).toBe('A');
        expect(speakerLetter(25)).toBe('Z');
        expect(speakerLetter(26)).toBe('27');
    });

    it('prefers a given name, ignoring blank ones', () => {
        expect(speakerName(['Paul', '  '], 0)).toBe('Paul');
        expect(speakerName(['Paul', '  '], 1)).toBe('B');
    });

    it('formats a line with or without its time', () => {
        const line = { speaker: 0, start: 65, end: 70, text: 'bla' };
        expect(formatLine(line, ['Paul'], options())).toBe('- [00:01:05] Paul: bla');
        expect(formatLine(line, [], options({ enabled: false }))).toBe('- A: bla');
    });
});
