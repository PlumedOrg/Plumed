import { listen } from '@tauri-apps/api/event';
import { useEffect, useState } from 'react';
import { i18n } from '@/i18n';

const DISMISS_MS = 4000;

// Plumed fork (written with Claude Code): 'notice' is shown in purple, for
// outcomes that are not a failure of the app (nothing was heard).
export interface OverlayError {
    message: string;
    kind: 'error' | 'notice';
}

const failure = (message: string): OverlayError => ({ message, kind: 'error' });

export const useOverlayError = () => {
    const [error, setError] = useState<OverlayError | null>(null);

    useEffect(() => {
        const unlistenRecordingError = listen<string>('recording-error', () => {
            setError(failure(i18n.t('Mic error')));
        });
        const unlistenChunkError = listen<string>('transcription-chunk-error', () => {
            setError(failure(i18n.t('Transcription partial')));
        });
        // Plumed fork (written with Claude Code): dictation is refused while
        // the Réunion page transcribes a meeting.
        const unlistenMeetingBusy = listen('meeting-busy', () => {
            setError(failure(i18n.t('Meeting mode is listening')));
        });
        // Plumed fork (written with Claude Code): dictation is refused while
        // an app update installs (`app_update::quiet`).
        const unlistenUpdateInstalling = listen('update-installing', () => {
            setError(failure(i18n.t('Update installing')));
        });
        const unlistenNoSpeech = listen('no-speech-heard', () => {
            setError({ message: i18n.t('No sound was heard'), kind: 'notice' });
        });
        // a new dictation replaces whatever message is still showing
        const unlistenSessionStart = listen('overlay-session-start', () => setError(null));
        const unlistenMicSilent = listen('mic-silent', () => {
            setError(failure(i18n.t('Mic muted or blocked')));
        });
        // Plumed fork (written with Claude Code): the microphone stopped
        // sending audio and could not be reopened (`audio::revivable_input`).
        const unlistenMicLost = listen('mic-lost', () => {
            setError(failure(i18n.t('Mic lost, try again')));
        });
        const unlistenPasteBlockedElevated = listen('paste-blocked-elevated', () => {
            setError(failure(i18n.t('Admin app, press Ctrl+V')));
        });
        return () => {
            unlistenNoSpeech.then((u) => u());
            unlistenSessionStart.then((u) => u());
            unlistenMeetingBusy.then((u) => u());
            unlistenUpdateInstalling.then((u) => u());
            unlistenRecordingError.then((u) => u());
            unlistenChunkError.then((u) => u());
            unlistenMicSilent.then((u) => u());
            unlistenMicLost.then((u) => u());
            unlistenPasteBlockedElevated.then((u) => u());
        };
    }, []);

    useEffect(() => {
        if (error == null) return;
        const timer = setTimeout(() => setError(null), DISMISS_MS);
        return () => clearTimeout(timer);
    }, [error]);

    return error;
};
