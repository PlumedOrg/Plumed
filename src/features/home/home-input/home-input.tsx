import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { FileAudio, Loader2, Mic, RadioTower, Smartphone, Square } from 'lucide-react';
import { toast } from 'react-toastify';
import { Page } from '@/components/page';
import { SOURCE_BUTTON, SourceOption, SourceSelector } from '@/components/source-selector';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { PhoneMicChoice } from '@/features/extensions/remote-mic/hooks/use-phone-mic-choice';
import { useProcessingState } from '../audio-visualizer/hooks/use-processing-state';
import { pickAudioFile } from '@/utils/pick-audio-file';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { allowedSources, allowsPhoneMic } from '@/features/admin-policy/admin-policy.helpers';
import { useDictationRecording } from './use-dictation-recording';
import { useHasMicrophone } from '@/components/hooks/use-has-microphone';

type HomeSource = 'mic' | 'phone' | 'file';

// Plumed fork (written with Mistral Vibe): the button stays clickable without
// a microphone; the attempt reaches the backend, which shows the window and
// emits no-microphone for the advice toast (useNoMicrophoneMessage).
const RecordButton = () => {
    const { t } = useTranslation();
    const recording = useDictationRecording();
    const { isProcessing } = useProcessingState(0);

    useEffect(() => {
        const unlisten = listen('dictation-copied', () => toast.success(t('Text copied to the clipboard')));
        return () => {
            unlisten.then((stop) => stop());
        };
    }, [t]);

    // icon only (author's choice), the words stay for screen readers and the tooltip
    if (isProcessing) {
        const label = t('Transcribing...');
        return (
            <Page.PrimaryButton
                className={SOURCE_BUTTON}
                disabled
                aria-label={label}
                title={label}
                data-testid="home-record-processing"
            >
                <Loader2 className="animate-spin" />
            </Page.PrimaryButton>
        );
    }
    const label = recording ? t('Stop recording') : t('Start recording');
    return (
        <Page.PrimaryButton
            className={SOURCE_BUTTON}
            onClick={() => void invoke('toggle_dictation_from_app')}
            aria-label={label}
            title={label}
            data-testid="home-record"
        >
            {recording ? <Square /> : <Mic />}
        </Page.PrimaryButton>
    );
};

const FileButton = () => {
    const { t } = useTranslation();
    const [busy, setBusy] = useState(false);

    const transcribe = async () => {
        const path = await pickAudioFile(t('Audio'));
        if (path == null) {
            return;
        }
        setBusy(true);
        try {
            const text = await invoke<string>('transcribe_audio_file', { path });
            if (text === '') {
                toast.info(t('No sound was heard'));
            } else {
                toast.success(t('Text copied to the clipboard'));
            }
        } catch (e) {
            // the Rust MEETING_BUSY error of transcribe_audio_file
            if (e === 'meeting-busy') {
                toast.error(t('Stop the meeting to use Dicter or the Tutorial again'));
                return;
            }
            // the Rust UPDATE_INSTALLING error of transcribe_audio_file
            if (e === 'update-installing') {
                toast.error(t('An update is being installed, Plumed restarts in a moment'));
                return;
            }
            toast.error(`${t('Could not transcribe the file')}: ${String(e)}`);
        } finally {
            setBusy(false);
        }
    };

    return (
        <Page.PrimaryButton
            className={SOURCE_BUTTON}
            onClick={() => void transcribe()}
            disabled={busy}
            data-testid="home-file"
        >
            {busy ? <Loader2 className="animate-spin" /> : <FileAudio />}
            {busy ? t('Transcribing...') : t('Choose an audio file')}
        </Page.PrimaryButton>
    );
};

// Plumed fork (written with Claude Code): where the Accueil dictation comes
// from, with a button for those who prefer it to the keyboard shortcut.
export const HomeInput = ({ phone }: { phone: PhoneMicChoice }) => {
    const { t } = useTranslation();
    const policy = useAdminPolicy();
    // the file is picked here; the microphone and PhoneMic follow the PhoneMic setting
    const [fileSource, setFileSource] = useState(false);
    // Plumed fork (written with Mistral Vibe): a PhoneMic enabled before the
    // policy forbade it must not keep showing the phone source and its icon.
    const source: HomeSource = fileSource ? 'file' : phone.enabled && allowsPhoneMic(policy) ? 'phone' : 'mic';

    const hasMicrophone = useHasMicrophone();
    // Plumed fork: PhoneMic is left out when the administrator's policy.json forbids it
    const options: SourceOption<HomeSource>[] = allowedSources(
        [
            { id: 'mic', icon: Mic, label: t('Microphone'), disabled: !hasMicrophone },
            { id: 'phone', icon: RadioTower, label: t('PhoneMic') },
            { id: 'file', icon: FileAudio, label: t('Audio file') },
        ],
        policy
    );

    const choose = (id: HomeSource) => {
        setFileSource(id === 'file');
        if (id === 'phone') {
            phone.selectPhone();
        } else if (id === 'mic') {
            phone.disablePhone();
        }
    };

    return (
        <div className="rounded-md border border-border bg-background p-4 space-y-4" data-testid="home-input">
            <SourceSelector options={options} value={source} onChange={choose} testIdPrefix="home-source" />
            <div className="flex flex-col items-center gap-2">
                {source === 'mic' && <RecordButton />}
                {source === 'phone' && (
                    <Page.PrimaryButton
                        className={SOURCE_BUTTON}
                        onClick={() => phone.setSessionOpen(true)}
                        data-testid="home-phone"
                    >
                        <Smartphone />
                        {t('Connect a phone')}
                    </Page.PrimaryButton>
                )}
                {source === 'file' && <FileButton />}
                <Typography.Paragraph className="text-xs text-muted-foreground text-center">
                    {source === 'mic' &&
                        hasMicrophone &&
                        t(
                            'With the shortcut, the text is written where the cursor is. With this button, it is copied to the clipboard.'
                        )}
                    {source === 'phone' && t('Each recording made on the phone is pasted where the cursor is.')}
                    {source === 'file' && t('The text is corrected like a dictation and copied to the clipboard.')}
                </Typography.Paragraph>
            </div>
        </div>
    );
};
