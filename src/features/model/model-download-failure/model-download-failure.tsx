import { ErrorLines } from '@/components/error-lines';
import { useTranslation } from '@/i18n';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';
import { downloadErrorParts } from '../model.helpers';

interface ModelDownloadFailureProps {
    /** Why the download failed (`useModelDownload().error`). */
    error: unknown;
    /** The models the user can install from downloaded files instead. */
    variants: string[];
    onInstalled: () => void;
}

// Plumed fork (written with Claude Code): a failed model download, with the
// way out when Plumed cannot reach any source: the offline update window on
// its models row, else report a bug. Shared by the startup wizard, Settings >
// Model and the Réunion page.
export const ModelDownloadFailure = ({ error, variants, onInstalled }: ModelDownloadFailureProps) => {
    const { t, i18n } = useTranslation();
    return (
        <div className="space-y-2">
            <ErrorLines {...downloadErrorParts(error, t, i18n.language)} data-testid="model-download-error" />
            <OfflineUpdateActions
                request={{ focus: 'models', models: { variants, onInstalled } }}
                data-testid="model-offline"
            />
        </div>
    );
};
