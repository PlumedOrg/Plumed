import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): an Arch package updates through
// pacman, so the update button and popup open the release page instead.
export const useIsPacmanManaged = (): boolean => {
    const [isPacmanManaged, setIsPacmanManaged] = useState(false);
    useEffect(() => {
        invoke<boolean>('is_pacman_managed')
            .then(setIsPacmanManaged)
            .catch((e: unknown) => logError('Failed to check pacman install', e));
    }, []);
    return isPacmanManaged;
};
