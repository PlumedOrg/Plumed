import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { useTranslation } from '@/i18n';
import { medicalDataSetErrorMessage } from '../medical-data.helpers';
import { MedicalDataChange } from '../types';
import { useMedicalDataChangeToast } from './use-medical-data-change-toast';

/**
 * Rules offline update: the user picks the release assets downloaded with a browser
 * (several files at once works on every OS, unlike mixing files and folders). The backend runs
 * the same checks as an online update. `error` is why the last pick was refused.
 */
export const useInstallDownloadedFiles = (onInstalled?: () => void) => {
    const { t } = useTranslation();
    const showChange = useMedicalDataChangeToast();
    const [error, setError] = useState<string | null>(null);
    const [installed, setInstalled] = useState(false);

    const install = async () => {
        const paths = await open({ title: t('Choose the downloaded rules files'), multiple: true, directory: false });
        if (paths == null || paths.length === 0) {
            return;
        }
        try {
            showChange(await invoke<MedicalDataChange>('install_medical_data_files', { paths }));
            setError(null);
            setInstalled(true);
            onInstalled?.();
        } catch (e) {
            setError(medicalDataSetErrorMessage(e, t));
            setInstalled(false);
        }
    };

    return { error, installed, install };
};
