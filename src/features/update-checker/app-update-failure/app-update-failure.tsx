import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { relaunch } from '@tauri-apps/plugin-process';
import { ErrorLines } from '@/components/error-lines';
import { useTranslation } from '@/i18n';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';
import { PLUMED_LATEST_RELEASE_URL } from '@/utils/plumed-links';
import { appUpdateOfflineErrorParts } from '../app-update.helpers';
import { useAppUpdateOffer } from '../hooks/use-app-update-offer';

interface AppUpdateFailureProps {
    /** Why the online install failed. */
    detail: string;
}

// Plumed fork (written with Claude Code): a failed app update, with the way
// out when Plumed cannot download the installer: download it in the browser
// (the exact installer the updater wanted), then "Offline update" checks it
// against the signature of latest.json and installs it like an online update
// (`app_update::install_from_file`), else report a bug.
export const AppUpdateFailure = ({ detail }: AppUpdateFailureProps) => {
    const { t } = useTranslation();
    const offer = useAppUpdateOffer();
    const [offlineError, setOfflineError] = useState<unknown>(null);

    const install = async () => {
        const path = await open({ title: t('Choose the downloaded installer'), multiple: false, directory: false });
        if (path == null) {
            return;
        }
        try {
            await invoke('install_app_update_offline', { path });
        } catch (e) {
            setOfflineError(e);
            return;
        }
        // Windows quits by itself to run the installer; elsewhere, restart.
        await relaunch();
    };

    const parts =
        offlineError != null
            ? appUpdateOfflineErrorParts(offlineError, offer?.version ?? '', t)
            : { title: t('The update could not be installed.'), detail };
    return (
        <div className="space-y-2">
            <ErrorLines {...parts} data-testid="app-update-error" />
            <OfflineUpdateActions
                onOpenInBrowser={() =>
                    void openUrl(offer?.installerUrl ?? PLUMED_LATEST_RELEASE_URL).catch((e: unknown) =>
                        console.error('Failed to open the installer link:', e)
                    )
                }
                onOfflineUpdate={install}
                data-testid="app-update-offline"
            />
        </div>
    );
};
