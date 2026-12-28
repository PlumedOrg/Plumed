import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useState } from 'react';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { RemoteMicSnapshot } from '../remote-mic.types';

const STOPPED: RemoteMicSnapshot = {
    status: 'stopped',
    qr: null,
    link: null,
    relay: null,
    fingerprint: null,
    error: null,
    error_params: null,
    update_app: false,
    warning: null,
};

/** Follows the Rust remote-mic session and exposes its commands. */
export const useRemoteMic = () => {
    const { t } = useTranslation();
    const [snapshot, setSnapshot] = useState<RemoteMicSnapshot>(STOPPED);
    // Plumed fork (written with Mistral Vibe): false until the first real
    // state is known, so the popup never decides on the placeholder above.
    const [loaded, setLoaded] = useState(false);

    useEffect(() => {
        invoke<RemoteMicSnapshot>('get_remote_mic_state').then((state) => {
            setSnapshot(state);
            setLoaded(true);
        });
        const unlisten = listen<RemoteMicSnapshot>('remote-mic-state', (event) => {
            setSnapshot(event.payload);
            setLoaded(true);
        });
        return () => {
            unlisten.then((fn) => fn());
        };
    }, []);

    const start = async () => {
        try {
            await invoke('remote_mic_start');
        } catch (e) {
            toast.error(t(String(e)));
        }
    };

    return {
        snapshot,
        loaded,
        start,
        stop: () => invoke('remote_mic_stop'),
        confirm: (fingerprint: string, accepted: boolean) => invoke('remote_mic_confirm', { fingerprint, accepted }),
    };
};
