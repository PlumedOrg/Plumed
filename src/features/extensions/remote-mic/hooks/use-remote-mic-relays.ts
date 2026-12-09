import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';

/** Relays tried, in order, for the saved relay URL `url` (the default one has
 * a backup under another domain); empty while unknown or invalid. */
export const useRemoteMicRelays = (url: string) => {
    const [relays, setRelays] = useState<string[]>([]);
    useEffect(() => {
        if (url === '') {
            setRelays([]);
            return;
        }
        let live = true;
        invoke<string[]>('get_remote_mic_relays', { url })
            .then((origins) => live && setRelays(origins))
            .catch(() => live && setRelays([]));
        return () => {
            live = false;
        };
    }, [url]);
    return relays;
};
