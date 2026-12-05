import { ErrorLines } from '@/components/error-lines';
import { useTranslation } from '@/i18n';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';
import { useOfflineModelInstall } from '../hooks/use-offline-model-install';
import { downloadErrorParts, offlineInstallErrorParts } from '../model.helpers';

interface ModelDownloadFailureProps {
    /** Why the download failed (`useModelDownload().error`). */
    error: unknown;
    /** The models the user can install from downloaded files instead. */
    variants: string[];
    onInstalled: () => void;
}

// Plumed fork (written with Claude Code): a failed model download, with the
// way out when Plumed cannot reach any source: download in the browser, then
// "Offline update", else report a bug. Shared by the startup wizard, Settings >
// Model and the Réunion page.
export const ModelDownloadFailure = ({ error, variants, onInstalled }: ModelDownloadFailureProps) => {
    const { t, i18n } = useTranslation();
    const offline = useOfflineModelInstall(variants, onInstalled);
    const parts =
        offline.error != null ? offlineInstallErrorParts(offline.error, t) : downloadErrorParts(error, t, i18n.language);
    return (
        <div className="space-y-2">
            <ErrorLines {...parts} data-testid="model-download-error" />
            <OfflineUpdateActions
                onOpenInBrowser={() =>
                    void offline.openInBrowser().catch((e) => console.error('Failed to open the model links:', e))
                }
                onOfflineUpdate={offline.install}
                data-testid="model-offline"
            />
        </div>
    );
};
