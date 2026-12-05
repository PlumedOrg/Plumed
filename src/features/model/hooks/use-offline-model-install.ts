import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { useTranslation } from '@/i18n';

// Plumed fork (written with Claude Code): the offline install of models that
// could not be downloaded: their files open in the browser (one link per
// file, from Hugging Face at the pinned revision), then the user picks them
// and the backend installs each model once every file has its published hash
// (`model/offline.rs`). Names do not matter, so "encoder (1).onnx" works.
export const useOfflineModelInstall = (variants: string[], onInstalled: () => void) => {
    const { t } = useTranslation();
    const [error, setError] = useState<unknown>(null);

    const openInBrowser = async () => {
        for (const variant of variants) {
            const links = await invoke<string[]>('get_model_download_links', { variant });
            for (const link of links) {
                await openUrl(link);
            }
        }
    };

    const install = async () => {
        const paths = await open({ title: t('Choose the downloaded model files'), multiple: true, directory: false });
        if (paths == null || paths.length === 0) {
            return;
        }
        // Every model is tried (the Réunion page may need two), one after the
        // other; the first failure is shown.
        let failure: unknown = null;
        for (const variant of variants) {
            try {
                await invoke('install_model_offline', { variant, paths });
            } catch (e) {
                failure ??= e;
            }
        }
        setError(failure);
        if (failure == null) {
            onInstalled();
        }
    };

    return { error, openInBrowser, install };
};
