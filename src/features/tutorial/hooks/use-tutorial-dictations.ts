import { useEffect } from 'react';
import { listen } from '@tauri-apps/api/event';
import { invoke } from '@tauri-apps/api/core';
import { HistoryEntry } from '@/features/home/history/hooks/use-history-state';
import { checkLatestDictation, forgetSeenDictation } from '../tutorial-progress';
import { logError } from '@/components/lib/log';

/**
 * Plumed fork (written with Claude Code): while the tutorial page is open,
 * each new dictation can complete the current step. Only dictations made on
 * this page count: on mount the newest history entry becomes the baseline, so
 * one made on Dicter or Réunion before coming here is ignored.
 */
export const useTutorialDictations = () => {
    useEffect(() => {
        forgetSeenDictation();
        const check = () =>
            invoke<HistoryEntry[]>('get_recent_transcriptions')
                .then(checkLatestDictation)
                .catch((e: unknown) => logError('Failed to check the tutorial examples', e));
        void check();
        const unlisten = listen('history-updated', () => void check());
        return () => {
            unlisten.then((fn) => fn());
        };
    }, []);
};
