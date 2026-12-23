import { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { medicalDataCheckErrorMessage } from '@/features/medical-data/medical-data.helpers';
import { MedicalDataOffer, MedicalDataStatus } from '@/features/medical-data/types';
import { useAppUpdate } from './use-app-update';
import { openAppUpdateDialog } from '../app-update-dialog/app-update-dialog-store';

/** A newer rules set when the build can check for one (it holds the signing public key), else `null`. */
const findMedicalDataUpdate = async (): Promise<MedicalDataOffer | null> => {
    const status = await invoke<MedicalDataStatus>('get_medical_data_status');
    return status.available ? invoke<MedicalDataOffer | null>('check_medical_data_update') : null;
};

// Plumed fork (written with Claude Code): a check on demand that tells the
// result, for Settings > Online and the sidebar version number. A found
// update opens the update popup, even after "Not now" or "Skip this version"
// (the user clicked), and no toast, which would repeat it. With `alsoMedicalData` (the sidebar), an
// up to date app also checks for newer medical and dictation rules, whatever
// the automatic check setting: the user clicked. A found set is returned as
// `medicalOffer`, for the caller's `MedicalDataUpdateDialog`.
export const useCheckAppUpdateNow = ({ alsoMedicalData = false } = {}) => {
    const { t } = useTranslation();
    const { isChecking, checkForUpdates } = useAppUpdate();
    const [isCheckingRules, setIsCheckingRules] = useState(false);
    const [medicalOffer, setMedicalOffer] = useState<MedicalDataOffer | null>(null);

    const checkNow = async () => {
        if (isChecking || isCheckingRules) return;
        if (await checkForUpdates(true)) {
            openAppUpdateDialog();
            return;
        }
        if (!alsoMedicalData) {
            toast.info(t('Plumed is up to date.'));
            return;
        }
        setIsCheckingRules(true);
        try {
            const offer = await findMedicalDataUpdate();
            if (offer == null) toast.info(t('Plumed and its rules are up to date.'));
            setMedicalOffer(offer);
        } catch (e) {
            toast.info(t('Plumed is up to date.'));
            toast.error(`${t('Failed to check for a medical rules update')}: ${medicalDataCheckErrorMessage(e, t)}`);
        } finally {
            setIsCheckingRules(false);
        }
    };

    return {
        isChecking: isChecking || isCheckingRules,
        checkNow,
        medicalOffer,
        closeMedicalOffer: () => setMedicalOffer(null),
    };
};
