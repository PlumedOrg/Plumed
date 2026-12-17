import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { AppSettings } from '@/features/settings/settings.types';
import { logError } from '@/components/lib/log';

/** Plumed fork: the Rust factory settings (`get_setting_defaults`), `null` until loaded. */
export const useSettingDefaults = () => {
    const [defaults, setDefaults] = useState<AppSettings | null>(null);
    useEffect(() => {
        invoke<AppSettings>('get_setting_defaults')
            .then(setDefaults)
            .catch((e: unknown) => logError('Failed to load the setting defaults', e));
    }, []);
    return defaults;
};
