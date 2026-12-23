import { MicOff } from 'lucide-react';
import { useTranslation } from '@/i18n';

// Plumed fork (written with Claude Code): shown under the greyed out
// Microphone source of Dicter and Réunion when no microphone is found.
export const NoMicrophoneNote = () => {
    const { t } = useTranslation();
    return (
        <p className="flex items-center justify-center gap-2 text-sm text-center" data-testid="no-microphone-note">
            <MicOff className="w-4 h-4 shrink-0 text-warning" aria-hidden="true" />
            <span>
                {t('No microphone found. Plug in a USB or headset microphone: cheap ones do the job very well.')}
            </span>
        </p>
    );
};
