import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { createElement } from 'react';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { InstallFailure } from '../install-failure/install-failure';
import { medicalDataSetErrorMessage } from '../medical-data.helpers';
import { MedicalDataChange } from '../types';
import { useMedicalDataChangeToast } from './use-medical-data-change-toast';

/**
 * Rules offline update: the user picks the release assets downloaded with a browser
 * (several files at once works on every OS, unlike mixing files and folders). The backend runs
 * the same checks as an online update. Resolves once done, whatever the outcome.
 */
export const useInstallDownloadedFiles = (onInstalled?: () => void) => {
    const { t } = useTranslation();
    const showChange = useMedicalDataChangeToast();

    return async () => {
        const paths = await open({ title: t('Choose the downloaded rules files'), multiple: true, directory: false });
        if (paths == null || paths.length === 0) {
            return;
        }
        try {
            showChange(await invoke<MedicalDataChange>('install_medical_data_files', { paths }));
            onInstalled?.();
        } catch (e) {
            toast.error(createElement(InstallFailure, { detail: medicalDataSetErrorMessage(e, t) }), {
                autoClose: false,
            });
        }
    };
};
