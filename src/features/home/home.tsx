import { AudioVisualizer } from './audio-visualizer/audio-visualizer';
import { History } from './history/history';
import { Page } from '@/components/page';
import { Statistics } from './statistics/statistics';
import { WaylandCliOnboardingCard } from '../onboarding/wayland-cli-onboarding-card/wayland-cli-onboarding-card';
import { WaylandClipboardFallbackCard } from '../onboarding/wayland-clipboard-fallback-card/wayland-clipboard-fallback-card';
import { useIsWayland } from '@/components/hooks/use-linux-session-type';
import { RecordLabel } from '@/components/record-label';
import { MicLabel } from './mic-label/mic-label';
import { MicDisconnectedBanner } from './mic-disconnected-banner/mic-disconnected-banner';
import { MedicalDataPrompt } from '../onboarding/medical-data-prompt/medical-data-prompt';
import { MeetingBackupPrompt } from '../meeting/meeting-backup-prompt/meeting-backup-prompt';
import { HomeInput } from './home-input/home-input';
import { LogLevelWarning } from '../log-level-warning/log-level-warning';
import { usePhoneMicChoice } from '../extensions/remote-mic/hooks/use-phone-mic-choice';
import { PhoneMicDialogs } from '../extensions/remote-mic/phone-mic-dialogs/phone-mic-dialogs';
import { NoMicrophonePrompt } from '../extensions/remote-mic/no-microphone-prompt/no-microphone-prompt';
import { MedicalDataCheckFailureNotice } from '../medical-data/medical-data-check-failure-notice/medical-data-check-failure-notice';

export const Home = () => {
    const isWayland = useIsWayland();
    const phone = usePhoneMicChoice();

    return (
        <main className="space-y-4 relative">
            <Page.Header className="space-y-4">
                <Statistics />
            </Page.Header>
            {isWayland && <WaylandCliOnboardingCard />}
            <MicDisconnectedBanner />
            <LogLevelWarning />
            <MedicalDataPrompt />
            <MeetingBackupPrompt />
            <MedicalDataCheckFailureNotice />

            <div className="space-y-4">
                <div className="space-y-2 flex flex-col items-center">
                    <div className="w-full rounded-md border border-border bg-background p-2 space-y-4 relative">
                        <AudioVisualizer className="h-44" />
                        <MicLabel />
                        <RecordLabel />
                    </div>
                </div>

                <HomeInput phone={phone} />

                {isWayland && <WaylandClipboardFallbackCard />}

                <div className="flex justify-center pt-4">
                    <History />
                </div>
            </div>
            <PhoneMicDialogs choice={phone} />
            <NoMicrophonePrompt onUsePhone={phone.selectPhone} />
        </main>
    );
};
