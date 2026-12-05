import { FolderOpen } from 'lucide-react';
import { Button } from '@/components/button';
import { useTranslation } from '@/i18n';
import { ReportBugButton } from '@/features/bug-report/report-bug-button/report-bug-button';
import { OfflineRequest, openOfflineUpdate } from './offline-update-store';

interface OfflineUpdateActionsProps {
    /** The row the window opens on (and the models to offer, if any). */
    request: OfflineRequest;
    /** Off where nothing failed yet (settings). */
    withBugReport?: boolean;
    'data-testid'?: string;
}

// Plumed fork (written with Claude Code): what the user can do when Plumed
// cannot download an update itself (model, rules, app): open the offline
// update window (direct links, then pick the downloaded files), or, if that
// fails too, report a bug. Shared by every update failure.
export const OfflineUpdateActions = ({
    request,
    withBugReport = true,
    'data-testid': testId = 'offline-update',
}: OfflineUpdateActionsProps) => {
    const { t } = useTranslation();
    return (
        <div className="flex flex-wrap gap-2" data-testid={testId}>
            <Button
                variant="secondary"
                size="sm"
                onClick={() => openOfflineUpdate(request)}
                data-testid={`${testId}-install`}
            >
                <FolderOpen />
                {t('Offline update')}
            </Button>
            {withBugReport && <ReportBugButton data-testid={`${testId}-bug-report`} />}
        </div>
    );
};
