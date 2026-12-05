import { useState } from 'react';
import { ExternalLink, FolderOpen, Loader2 } from 'lucide-react';
import { Button } from '@/components/button';
import { useTranslation } from '@/i18n';
import { ReportBugButton } from '@/features/bug-report/report-bug-button/report-bug-button';

interface OfflineUpdateActionsProps {
    /** Opens the files to download in the system browser. */
    onOpenInBrowser: () => void;
    /** Asks for the downloaded files and installs them. */
    onOfflineUpdate: () => Promise<void>;
    /** Off where nothing failed yet (settings). */
    withBugReport?: boolean;
    'data-testid'?: string;
}

// Plumed fork (written with Claude Code): what a user can do when Plumed
// cannot download an update itself (model, rules, app): download it with the
// browser, then pick the downloaded files ("Offline update"), or, if that fails
// too, report a bug. Shared by every update failure.
export const OfflineUpdateActions = ({
    onOpenInBrowser,
    onOfflineUpdate,
    withBugReport = true,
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
            {withBugReport && <ReportBugButton data-testid={`${testId}-bug-report`} />}
        </div>
    );
};
