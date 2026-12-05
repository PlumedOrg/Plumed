import { useState } from 'react';
import { Bug, ExternalLink, FolderOpen, Loader2 } from 'lucide-react';
import { Button } from '@/components/button';
import { useTranslation } from '@/i18n';
import { openBugReport } from '@/features/bug-report/bug-report-store';

interface OfflineUpdateActionsProps {
    /** Opens the files to download in the system browser. */
    onOpenInBrowser: () => void;
    /** Asks for the downloaded files and installs them. */
    onOfflineUpdate: () => Promise<void>;
    'data-testid'?: string;
}

// Plumed fork (written with Claude Code): what a user can do when Plumed
// cannot download an update itself (model, rules, app): download it with the
// browser, then pick the downloaded files ("Offline update"), or, if that fails
// too, report a bug. Shared by every update failure.
export const OfflineUpdateActions = ({
    onOpenInBrowser,
    onOfflineUpdate,
    'data-testid': testId = 'offline-update',
}: OfflineUpdateActionsProps) => {
    const { t } = useTranslation();
    const [installing, setInstalling] = useState(false);

    const install = async () => {
        setInstalling(true);
        try {
            await onOfflineUpdate();
        } finally {
            setInstalling(false);
        }
    };

    return (
        <div className="flex flex-wrap gap-2" data-testid={testId}>
            <Button variant="secondary" size="sm" onClick={onOpenInBrowser} data-testid={`${testId}-browser`}>
                <ExternalLink />
                {t('Open in browser')}
            </Button>
            <Button
                variant="secondary"
                size="sm"
                disabled={installing}
                onClick={() => void install()}
                data-testid={`${testId}-install`}
            >
                {installing ? <Loader2 className="animate-spin" /> : <FolderOpen />}
                {t('Offline update')}
            </Button>
            <Button variant="secondary" size="sm" onClick={openBugReport} data-testid={`${testId}-bug-report`}>
                <Bug />
                {t('Report a bug')}
            </Button>
        </div>
    );
};
