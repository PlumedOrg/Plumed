import { openUrl } from '@tauri-apps/plugin-opener';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';
import { PLUMED_LATEST_RELEASE_URL } from '@/utils/plumed-links';
import { useAppUpdateOffer } from '../hooks/use-app-update-offer';
import { openOfflineAppUpdate } from '../offline-app-update-dialog/offline-app-update-store';

interface AppOfflineActionsProps {
    /** Off where nothing failed yet (settings). */
    withBugReport?: boolean;
    'data-testid'?: string;
}

// Plumed fork (written with Claude Code): the offline actions of an app
// update: the installer the updater wanted (else the latest release page) in
// the browser, then the offline update dialog.
export const AppOfflineActions = ({ withBugReport = true, 'data-testid': testId }: AppOfflineActionsProps) => {
    const offer = useAppUpdateOffer();
    return (
        <OfflineUpdateActions
            onOpenInBrowser={() =>
                void openUrl(offer?.installerUrl ?? PLUMED_LATEST_RELEASE_URL).catch((e: unknown) =>
                    console.error('Failed to open the installer link:', e)
                )
            }
            onOfflineUpdate={async () => openOfflineAppUpdate()}
            withBugReport={withBugReport}
            data-testid={testId}
        />
    );
};
