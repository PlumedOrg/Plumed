import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { useTranslation } from '@/i18n';

// Plumed fork (written with Claude Code): the offline install of models that
// could not be downloaded: the user picks the files downloaded in the browser
// and the backend installs each model once every file has its published hash
// (`model/offline.rs`). Names do not matter, so "encoder (1).onnx" works.
export const useOfflineModelInstall = (variants: string[], onInstalled: () => void) => {
    const { t } = useTranslation();
    const [error, setError] = useState<unknown>(null);
    const [installed, setInstalled] = useState(false);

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
        setInstalled(failure == null);
        if (failure == null) {
            onInstalled();
        }
    };

    return { error, installed, install };
};
