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

        return () => {
            unlistenNoMicrophone.then((fn) => fn());
            unlistenRecordingError.then((fn) => fn());
        };
    }, [t, noMicrophoneMessage]);

    return null;
};
