import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { pickAudioFile } from '@/utils/pick-audio-file';
import { setMeetingRunning, useMeetingRunning } from './use-meeting-running';
import { ClockAnchor, IndexedLine, MeetingLine, MeetingSnapshot, MeetingSource, WallAnchor } from '../meeting.types';

const FAILED = Symbol('failed');

/** A file being transcribed: the progress bar goes from `base` to `base + duration`. */
interface FileProgress {
    base: number;
    duration: number | null;
}

// Plumed fork (written with Claude Code): follows the Rust meeting and exposes
// its commands. Lines arrive about 30 s behind the audio (diarization delay).
/**
 * The recordings' clock times, kept outside the component so leaving the page
 * and coming back keeps them (the Rust meeting lives on); lost when the app
 * restarts, the lines then show their time since the start.
 */
let savedAnchors: ClockAnchor[] = [];

export const useMeeting = () => {
    const { t } = useTranslation();
    const [lines, setLines] = useState<MeetingLine[]>([]);
    const [processedSecs, setProcessedSecs] = useState(0);
    const running = useMeetingRunning();
    const [starting, setStarting] = useState(false);
    const [stopping, setStopping] = useState(false);
    const [file, setFile] = useState<FileProgress | null>(null);
    const [anchors, setAnchors] = useState<ClockAnchor[]>(savedAnchors);

    const addAnchor = (anchor: ClockAnchor) => {
        savedAnchors = [...savedAnchors, anchor];
        setAnchors(savedAnchors);
    };

    // Only setters and module state: safe to call from the listeners below.
    const forgetLocally = () => {
        setLines([]);
        setProcessedSecs(0);
        setMeetingRunning(false);
        setStopping(false);
        setFile(null);
        savedAnchors = [];
        setAnchors([]);
    };

    useEffect(() => {
        invoke<MeetingSnapshot>('meeting_snapshot').then((snapshot) => {
            setLines(snapshot.lines);
            setProcessedSecs(snapshot.processed_secs);
            setMeetingRunning(snapshot.running);
        });
        const subscriptions = [
            listen<IndexedLine[]>('meeting-lines', (event) =>
                setLines((previous) => {
                    const next = [...previous];
                    for (const { index, ...line } of event.payload) {
                        next[index] = line;
                    }
                    return next;
                })
            ),
            // voices were merged: past lines changed and joined
            listen<MeetingLine[]>('meeting-lines-reset', (event) => setLines(event.payload)),
            listen<number>('meeting-progress', (event) => setProcessedSecs(event.payload)),
            // the backend inserts the real time between recordings in the
            // timeline and re-syncs the wall-clock timestamps here
            listen<WallAnchor>('meeting-anchor', (event) =>
                addAnchor({ audioSecs: event.payload.audio_secs, wallMs: event.payload.wall_ms })
            ),
            listen('meeting-idle', () => setStopping(false)),
            // Plumed: the backend forgot the transcript, idle for an hour (`retention.rs`)
            listen('meeting-forgotten', forgetLocally),
        ];
        return () => {
            subscriptions.forEach((subscription) => void subscription.then((stop) => stop()));
        };
    }, []);

    const run = async (command: string, args?: Record<string, unknown>): Promise<unknown> => {
        setStarting(true);
        try {
            const result = await invoke(command, args);
            setMeetingRunning(true);
            return result;
        } catch (e) {
            toast.error(`${t('Could not start the meeting')}: ${String(e)}`);
            return FAILED;
        } finally {
            setStarting(false);
        }
    };

    const start = async (source: MeetingSource) => {
        if (source !== 'file') {
            setFile(null);
            // no click-time anchor here: the backend emits `meeting-anchor`
            // with the exact clock time (it inserts the real time between
            // recordings in the timeline, which a click anchor would count twice)
            if (source === 'phone') {
                await run('meeting_start_phone');
            } else {
                await run('meeting_start_mic', { systemAudio: source === 'system' });
            }
            return;
        }
        const path = await pickAudioFile(t('Audio'));
        if (path == null) {
            return;
        }
        const base = processedSecs;
        const duration = await run('meeting_start_file', { path });
        if (duration !== FAILED) {
            setFile({ base, duration: duration as number | null });
            addAnchor({ audioSecs: base, wallMs: null });
        }
    };

    const stop = async () => {
        setStopping(true);
        await invoke('meeting_stop');
    };

    const reset = async () => {
        await invoke('meeting_reset');
        forgetLocally();
    };

    return { lines, processedSecs, running, starting, stopping, file, anchors, start, stop, reset };
};

export type Meeting = ReturnType<typeof useMeeting>;
