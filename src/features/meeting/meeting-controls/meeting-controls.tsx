import { useState } from 'react';
import { FileAudio, Mic, MonitorSpeaker, RadioTower, Smartphone, Square, Trash2 } from 'lucide-react';
import { toast } from 'react-toastify';
import { Page } from '@/components/page';
import { SOURCE_BUTTON, SourceOption, SourceSelector } from '@/components/source-selector';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { Meeting } from '../hooks/use-meeting';
import { formatDuration } from '../meeting.helpers';
import { MeetingSource } from '../meeting.types';
import { PhoneMicChoice } from '@/features/extensions/remote-mic/hooks/use-phone-mic-choice';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { allowedSources, allowsPhoneMic } from '@/features/admin-policy/admin-policy.helpers';
import { useHasMicrophone } from '@/components/hooks/use-has-microphone';
import { useNoMicrophoneMessage } from '@/components/hooks/use-no-microphone-message';

// Plumed fork (written with Claude Code): source, start / stop, progress and
// "new meeting" of the Réunion page. Starting again continues the meeting.
export const MeetingControls = ({ meeting, phone }: { meeting: Meeting; phone: PhoneMicChoice }) => {
    const { t } = useTranslation();
    const policy = useAdminPolicy();
    // the computer sound is mixed into the microphone, so it needs one too
    const hasMicrophone = useHasMicrophone();
    // Plumed fork: PhoneMic is left out when the administrator's policy.json forbids it
    const sources: SourceOption<MeetingSource>[] = allowedSources(
        [
            { id: 'mic', icon: Mic, label: t('Microphone'), disabled: !hasMicrophone },
            {
                id: 'system',
                icon: MonitorSpeaker,
                label: t('Computer sound + microphone'),
                disabled: !hasMicrophone,
            },
            { id: 'phone', icon: RadioTower, label: t('PhoneMic') },
            { id: 'file', icon: FileAudio, label: t('Audio file') },
        ],
        policy
    );
    const [picked, setPicked] = useState<MeetingSource>('mic');
    // PhoneMic chosen but its relay choice cancelled, or forbidden by the
    // policy: back to the microphone, so no phone icon shows either.
    const source =
        picked === 'phone' && (!allowsPhoneMic(policy) || (!phone.enabled && !phone.choosingRelay)) ? 'mic' : picked;
    const [confirmingReset, setConfirmingReset] = useState(false);
    const { running, starting, stopping, file, processedSecs, lines } = meeting;
    const busy = running || starting;
    const missingMicrophone = !hasMicrophone && (source === 'mic' || source === 'system');
    const hasMeeting = lines.length > 0 || processedSecs > 0;
    // Plumed fork (written with Mistral Vibe): the advice shown on a start
    // attempt without a microphone, instead of a raw start error.
    const noMicrophoneMessage = useNoMicrophoneMessage();

    const fileShare =
        file?.duration != null && file.duration > 0 ? Math.min(1, (processedSecs - file.base) / file.duration) : null;

    const choose = (id: MeetingSource) => {
        setPicked(id);
        if (id === 'phone') {
            phone.selectPhone();
        } else if (id === 'mic') {
            phone.disablePhone();
        }
    };

    const reset = () => {
        if (!confirmingReset) {
            setConfirmingReset(true);
            return;
        }
        setConfirmingReset(false);
        void meeting.reset();
    };

    return (
        <div className="rounded-md border border-border bg-background p-4 space-y-4">
            <SourceSelector
                options={sources}
                value={source}
                onChange={choose}
                disabled={busy}
                testIdPrefix="meeting-source"
            />
            {source === 'system' && (
                <Typography.Paragraph className="text-xs text-muted-foreground">
                    {t(
                        'Records what the computer plays (a video call) together with your microphone. Wear headphones so the other participants are not heard twice.'
                    )}
                </Typography.Paragraph>
            )}
            <div className="flex flex-wrap items-center justify-center gap-3">
                {running && !stopping ? (
                    <Page.PrimaryButton
                        className={SOURCE_BUTTON}
                        onClick={() => void meeting.stop()}
                        data-testid="meeting-stop"
                    >
                        <Square />
                        {t('Stop')}
                    </Page.PrimaryButton>
                ) : (
                    <Page.PrimaryButton
                        className={SOURCE_BUTTON}
                        onClick={() => {
                            if (missingMicrophone) {
                                toast.error(noMicrophoneMessage, { autoClose: 8000 });
                                return;
                            }
                            void meeting.start(source);
                        }}
                        disabled={busy}
                        data-testid="meeting-start"
                    >
                        {source === 'file' ? <FileAudio /> : <Mic />}
                        {hasMeeting ? t('Continue the meeting') : t('Start the meeting')}
                    </Page.PrimaryButton>
                )}
                {source === 'phone' && (
                    <Page.SecondaryButton onClick={() => phone.setSessionOpen(true)} data-testid="meeting-phone">
                        <Smartphone />
                        {t('Connect a phone')}
                    </Page.SecondaryButton>
                )}
                {hasMeeting && !busy && (
                    <Page.SecondaryButton onClick={reset} data-testid="meeting-reset">
                        <Trash2 />
                        {confirmingReset
                            ? t('Click again to erase the meeting (transcript, audio and backup)')
                            : t('New meeting')}
                    </Page.SecondaryButton>
                )}
            </div>
            {(running || hasMeeting) && (
                <div className="space-y-1" data-testid="meeting-progress">
                    {fileShare != null && running && (
                        <div className="h-2 w-full overflow-hidden rounded bg-surface-border">
                            <div
                                className="h-full bg-sky-400 transition-[width]"
                                style={{ width: `${fileShare * 100}%` }}
                            />
                        </div>
                    )}
                    <div className="flex flex-wrap items-baseline gap-3">
                        <span
                            className="font-mono text-4xl tabular-nums text-foreground"
                            data-testid="meeting-duration"
                        >
                            {formatDuration(processedSecs)}
                        </span>
                        <span className="text-sm text-muted-foreground">{t('transcribed')}</span>
                    </div>
                    <Typography.Paragraph className="text-xs text-muted-foreground">
                        {stopping && t('Finishing the transcription...')}
                        {running && !stopping && t('Speakers appear about 30 s after they speak.')}
                    </Typography.Paragraph>
                </div>
            )}
        </div>
    );
};
