import { useTranslation } from '@/i18n';
import { OfflineRow } from '@/features/offline-update/offline-row/offline-row';
import { appOfflineLinks } from '@/features/offline-update/offline-update.helpers';
import { PLUMED_LATEST_RELEASE_URL } from '@/utils/plumed-links';
import { useAppUpdateOffer } from '../hooks/use-app-update-offer';
import { OfflineAppUpdateForm } from '../offline-app-update-form/offline-app-update-form';

interface AppOfflineRowProps {
    focused: boolean;
}

// Plumed fork (written with Claude Code): the app row of the offline update
// window: the offered installer and its .sig (else the latest release page),
// then one picker for each.
export const AppOfflineRow = ({ focused }: AppOfflineRowProps) => {
    const { t } = useTranslation();
    const offer = useAppUpdateOffer();
    return (
        <OfflineRow
            title={t('Plumed application')}
            links={appOfflineLinks(offer?.installerUrl ?? null, PLUMED_LATEST_RELEASE_URL)}
            focused={focused}
            data-testid="offline-row-app"
        >
            <OfflineAppUpdateForm />
        </OfflineRow>
    );
};
