import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { useNoMicrophoneMessage } from '@/components/hooks/use-no-microphone-message';

export const RecordingErrorListener = () => {
    const { t } = useTranslation();
    const noMicrophoneMessage = useNoMicrophoneMessage();

    useEffect(() => {
        // Plumed fork (written with Mistral Vibe): a recording attempted without
        // any microphone; the backend showed the window, say what to do.
        const unlistenNoMicrophone = listen('no-microphone', () => {
            toast.error(noMicrophoneMessage, { autoClose: 8000 });
        });
        const unlistenRecordingError = listen<string>('recording-error', (event) => {
            const micName = event.payload;
            toast.error(
                micName
                    ? t('Microphone "{{mic}}" is unavailable.', {
                          mic: micName,
                      })
                    : t('Microphone unavailable. Please check your device connection.')
            );
        });
        const unlistenPasteFailed = listen('paste-failed', () => {
            toast.error(
                t(
                    'Automatic paste failed. The transcription is saved in Dicter history, where you can copy it manually.'
                ),
                { toastId: 'paste-failed', autoClose: 8000 }
            );
        });
        const unlistenClipboardRestoreFailed = listen('clipboard-restore-failed', () => {
            toast.warning(
                t(
                    'The text was pasted, but Plumed could not restore the previous clipboard content. The transcript may still be in the clipboard.'
                ),
                { toastId: 'clipboard-restore-failed', autoClose: 8000 }
            );
        });

        return () => {
            unlistenNoMicrophone.then((fn) => fn());
            unlistenRecordingError.then((fn) => fn());
            unlistenPasteFailed.then((fn) => fn());
            unlistenClipboardRestoreFailed.then((fn) => fn());
        };
    }, [t, noMicrophoneMessage]);

    return null;
};
