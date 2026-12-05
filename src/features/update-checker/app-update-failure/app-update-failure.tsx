import { ErrorLines } from '@/components/error-lines';
import { useTranslation } from '@/i18n';
import { AppOfflineActions } from '../app-offline-actions/app-offline-actions';

interface AppUpdateFailureProps {
    /** Why the online install failed. */
    detail: string;
}

// Plumed fork (written with Claude Code): a failed app update, with the way
// out when Plumed cannot download the installer: download it in the browser,
// then "Offline update", else report a bug.
export const AppUpdateFailure = ({ detail }: AppUpdateFailureProps) => {
    const { t } = useTranslation();
    return (
        <div className="space-y-2">
            <ErrorLines
                title={t('The update could not be installed.')}
                detail={detail}
                data-testid="app-update-error"
            />
            <AppOfflineActions data-testid="app-update-offline" />
        </div>
    );
};
