import { Users } from 'lucide-react';
import { ExtensionPageLayout } from '@/features/extensions/extension-page-layout/extension-page-layout';
import { ExtensionHeader } from '@/features/extensions/extension-header/extension-header';
import { useTranslation } from '@/i18n';
import { usePhoneMicChoice } from '@/features/extensions/remote-mic/hooks/use-phone-mic-choice';
import { PhoneMicDialogs } from '@/features/extensions/remote-mic/phone-mic-dialogs/phone-mic-dialogs';
import { NoMicrophonePrompt } from '@/features/extensions/remote-mic/no-microphone-prompt/no-microphone-prompt';
import { useMeeting } from './hooks/use-meeting';
import { AudioVisualizer } from '@/features/home/audio-visualizer/audio-visualizer';
import { MeetingBackupSettings } from './meeting-backup-settings/meeting-backup-settings';
import { MeetingControls } from './meeting-controls/meeting-controls';
import { MeetingModelGate } from './meeting-model-gate/meeting-model-gate';
import { MeetingStatusBar } from './meeting-status-bar/meeting-status-bar';
import { MeetingTranscript } from './meeting-transcript/meeting-transcript';
import { LogLevelWarning } from '@/features/log-level-warning/log-level-warning';

// Plumed fork (written with Claude Code): the Réunion page, a meeting
// transcript with its speakers, from the microphone, PhoneMic or a file.
export const MeetingPage = () => {
    const { t } = useTranslation();
    const meeting = useMeeting();
    const phone = usePhoneMicChoice();

    return (
        <ExtensionPageLayout colorScheme="standard" isActive>
            <ExtensionHeader
                icon={Users}
                title={t('Meeting')}
                colorScheme="standard"
                titleTestId="meeting-title"
                subtitle={t(
                    'Transcribe a meeting, up to 4 hours, and tell its speakers apart. Everything runs on this computer.'
                )}
                badge={t('Experimental')}
            />
            <LogLevelWarning />
            <MeetingModelGate>
                <MeetingControls meeting={meeting} phone={phone} />
                {/* The microphone level, as on Dicter, to see that the recording hears something.
                    A file has no live level. */}
                {meeting.file === null && (
                    <div className="rounded-md border border-border bg-background p-2">
                        <AudioVisualizer className="h-24" />
                    </div>
                )}
                <MeetingBackupSettings running={meeting.running} />
                <MeetingTranscript lines={meeting.lines} anchors={meeting.anchors} />
                <MeetingStatusBar meeting={meeting} />
            </MeetingModelGate>
            <PhoneMicDialogs choice={phone} />
            <NoMicrophonePrompt onUsePhone={phone.selectPhone} />
        </ExtensionPageLayout>
    );
};
