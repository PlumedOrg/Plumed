import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

/** Plumed fork: whether a dictation is recording or being transcribed (the tray icon's state). */
export const useDictationRecording = () => {
    const [recording, setRecording] = useState(false);

    useEffect(() => {
        invoke<boolean>('is_dictation_recording').then(setRecording);
        const unlisten = listen<boolean>('dictation-recording', (event) => setRecording(event.payload));
        return () => {
            unlisten.then((stop) => stop());
        };
    }, []);

    return recording;
};
