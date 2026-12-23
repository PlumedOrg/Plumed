import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { logWarn } from '@/components/lib/log';

// Plumed fork (written with Claude Code): whether the computer has a
// microphone, so Dicter and Réunion grey out the Microphone source without
// one. Checked again when the window gets the focus back (a microphone
// plugged in meanwhile). `true` until known, and when the list fails, so a
// working microphone is never greyed out by mistake.
export const useHasMicrophone = (): boolean => {
    const [hasMicrophone, setHasMicrophone] = useState(true);

    useEffect(() => {
        let active = true;
        const check = async () => {
            try {
                const devices = await invoke<unknown[]>('get_mic_list');
                if (active) {
                    setHasMicrophone(devices.length > 0);
                }
            } catch (error) {
                logWarn('Failed to list the microphones', error);
                if (active) {
                    setHasMicrophone(true);
                }
            }
        };
        void check();
        const onFocus = () => void check();
        window.addEventListener('focus', onFocus);
        return () => {
            active = false;
            window.removeEventListener('focus', onFocus);
        };
    }, []);

    return hasMicrophone;
};
