import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import { logWarn } from '@/components/lib/log';
import { DictationDecoding } from '../history-steps/decoding-details/decoding-details.helpers';

/**
 * Plumed fork: the decoding details of a history entry, fetched once the entry is
 * expanded; null when none were recorded (setting off, Réunion, older entry).
 */
export const useDecodingDetails = (entryId: number) => {
    const [decoding, setDecoding] = useState<DictationDecoding | null>(null);

    useEffect(() => {
        let cancelled = false;
        setDecoding(null);
        invoke<DictationDecoding | null>('get_decoding_details', { id: entryId })
            .then((found) => {
                if (!cancelled) setDecoding(found);
            })
            .catch((error) => logWarn('Failed to load the decoding details', error));
        return () => {
            cancelled = true;
        };
    }, [entryId]);

    return decoding;
};
