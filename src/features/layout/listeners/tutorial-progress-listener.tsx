import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { HistoryEntry } from '@/features/home/history/hooks/use-history-state';
import { checkLatestDictation } from '@/features/tutorial/tutorial-progress';

/**
 * Plumed fork (written with Claude Code): lets each new dictation complete the
 * current tutorial step (the history at start is only remembered).
 */
export const TutorialProgressListener = () => {
    useEffect(() => {
        const check = () =>
            invoke<HistoryEntry[]>('get_recent_transcriptions')
                .then(checkLatestDictation)
                .catch((e: unknown) => console.error('Failed to check the tutorial examples:', e));
        void check();
        const unlisten = listen('history-updated', () => void check());
        return () => {
            unlisten.then((fn) => fn());
        };
    }, []);

    return null;
};
