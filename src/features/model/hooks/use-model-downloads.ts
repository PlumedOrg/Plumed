import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { RunningModelDownload } from '../types';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): every model download running now,
// whoever started it (first launch, settings, Réunion page, startup download
// of the Réunion models), with its progress.
export const useModelDownloads = (): RunningModelDownload[] => {
    const [downloads, setDownloads] = useState<RunningModelDownload[]>([]);

    useEffect(() => {
        const unlisten = listen<RunningModelDownload[]>('model-downloads', (event) => setDownloads(event.payload));
        invoke<RunningModelDownload[]>('get_model_downloads')
            .then(setDownloads)
            .catch((e) => logError('Failed to list the model downloads', e));
        return () => {
            void unlisten.then((stop) => stop());
        };
    }, []);

    return downloads;
};
