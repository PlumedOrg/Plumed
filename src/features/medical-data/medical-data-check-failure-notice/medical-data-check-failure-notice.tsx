import { useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { RulesFailure } from '../rules-offline-actions/rules-offline-actions';
import { medicalDataCheckErrorMessage } from '../medical-data.helpers';
import { logError } from '@/components/lib/log';

interface CheckFailureBodyProps {
    error: string;
}

const CheckFailureBody = ({ error }: CheckFailureBodyProps) => {
    const { t } = useTranslation();

    return (
        <RulesFailure
            title={t('Could not check for rules updates.')}
            detail={medicalDataCheckErrorMessage(error, t)}
            data-testid="medical-data-check-failed"
        />
    );
};

// Plumed fork (written with Claude Code): a non-blocking notice when the
// startup medical rules check failed (network error, GitHub blocked, bad
// signature...). The backend hands the failure out once per launch, so the
// notice never shows twice, even when the page is opened again.
export const MedicalDataCheckFailureNotice = () => {
    useEffect(() => {
        const show = () => {
            invoke<string | null>('take_medical_data_check_failure')
                .then((error) => {
                    if (error != null) {
                        toast.error(<CheckFailureBody error={error} />, {
                            toastId: 'medical-data-check-failed',
                            autoClose: false,
                        });
                    }
                })
                .catch((e) => logError('Failed to read the medical rules check result', e));
        };
        show();
        const unlisten = listen('medical-data-check-failed', show);
        return () => {
            void unlisten.then((stop) => stop());
        };
    }, []);

    return null;
};
