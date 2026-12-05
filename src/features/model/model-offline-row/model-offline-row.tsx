import { useTranslation } from '@/i18n';
import { OfflineRow, PickFilesButton } from '@/features/offline-update/offline-row/offline-row';
import { OfflineModels } from '@/features/offline-update/offline-update-store';
import { useDownloadLinks } from '@/features/offline-update/use-download-links';
import { useOfflineModelInstall } from '../hooks/use-offline-model-install';
import { offlineInstallErrorParts } from '../model.helpers';

interface ModelOfflineRowProps {
    models: OfflineModels;
    focused: boolean;
}

// Plumed fork (written with Claude Code): the models row of the offline update
// window: every file of the models whose download failed (Hugging Face, at the
// pinned revision), then one picker for all of them.
export const ModelOfflineRow = ({ models, focused }: ModelOfflineRowProps) => {
    const { t } = useTranslation();
    const links = useDownloadLinks(
        models.variants.map((variant) => ({ command: 'get_model_download_links', args: { variant } }))
    );
    const offline = useOfflineModelInstall(models.variants, models.onInstalled);
    return (
        <OfflineRow
            title={t('Speech recognition models')}
            links={links}
            focused={focused}
            error={offline.error == null ? null : offlineInstallErrorParts(offline.error, t)}
            installed={offline.installed}
            data-testid="offline-row-models"
        >
            <PickFilesButton onPick={offline.install} data-testid="offline-row-models-pick" />
        </OfflineRow>
    );
};
