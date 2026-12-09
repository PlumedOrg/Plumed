import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { appendEntries, LogEntry, parseLogText } from '../logs.helpers';

/** Answer of the `read_log` command. */
interface LogChunk {
    text: string;
    next_offset: number;
    reset: boolean;
}

const POLL_INTERVAL_MS = 1000;

/** Follows the log file while mounted: its last lines first, then each new line within a second. */
export const useLogLines = () => {
    const [entries, setEntries] = useState<LogEntry[]>([]);
    const [error, setError] = useState<string | null>(null);
    const offset = useRef<number | null>(null);
    const nextId = useRef(0);
    const reading = useRef(false);
    // Bumped by `clear`, so a read started before it cannot bring the old lines back.
    const generation = useRef(0);

    const read = useCallback(async () => {
        if (reading.current) {
            return;
        }
        reading.current = true;
        const started = generation.current;
        try {
            const chunk = await invoke<LogChunk>('read_log', { offset: offset.current });
            if (started !== generation.current) {
                return;
            }
            offset.current = chunk.next_offset;
            const added = parseLogText(chunk.text, nextId.current);
            nextId.current += added.length;
            setEntries((previous) => appendEntries(chunk.reset ? [] : previous, added));
            setError(null);
        } catch (e: unknown) {
            setError(String(e));
        } finally {
            reading.current = false;
        }
    }, []);

    useEffect(() => {
        void read();
        const timer = setInterval(() => void read(), POLL_INTERVAL_MS);
        return () => clearInterval(timer);
    }, [read]);

    const clear = useCallback(async () => {
        generation.current += 1;
        await invoke('clear_log');
        offset.current = 0;
        setEntries([]);
    }, []);

    return { entries, error, clear };
};
