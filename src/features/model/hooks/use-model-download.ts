import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { ModelStatus } from '../types';

// Plumed fork (written with Claude Code): starts a model download and keeps
// its outcome. Its progress and Cancel button are in the downloads dialog
// (`useModelDownloads`). A cancelled or failed download keeps its files:
// starting it again resumes where it stopped. `download` defaults to the
// speech models; the Réunion page passes its models' command.
const downloadModel = (variant: string) => invoke<ModelStatus>('download_model', { variant });

export const useModelDownload = <S = ModelStatus>(
    onStatus: (status: S) => void,
    download: (variant: string) => Promise<S> = downloadModel as (variant: string) => Promise<S>
) => {
    const [error, setError] = useState<unknown>(null);
    const [running, setRunning] = useState(false);

    const start = async (variant: string): Promise<boolean> => {
        setRunning(true);
        setError(null);
        try {
            onStatus(await download(variant));
            return true;
        } catch (e) {
            setError(e);
            return false;
        } finally {
            setRunning(false);
        }
    };

    /** Forgets the failure (the model was installed another way). */
    const reset = () => setError(null);

    return { error, running, start, reset };
};

export type ModelDownload = ReturnType<typeof useModelDownload>;
