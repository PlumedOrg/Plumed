import { useCallback } from 'react';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { medicalDataSetVersions } from '../medical-data.helpers';
import { MedicalDataChange } from '../types';

/** Tells the user which medical rules is now in use, and about edits of rules that are gone. */
export const useMedicalDataChangeToast = () => {
    const { t } = useTranslation();

    return useCallback(
        (change: MedicalDataChange) => {
            const inUse = medicalDataSetVersions(
                [
                    { kind: 'medical', version: change.version },
                    { kind: 'dictation', version: change.dictation_version },
                ],
                t
            );
            toast.success(t('Now in use: {{versions}}.', { versions: inUse }));
            if (change.orphaned_edits > 0) {
                toast.warning(
                    t(
                        '{{count}} of your edits refer to rules that no longer exist. They are kept, see the drug and medical term rules.',
                        { count: change.orphaned_edits }
                    )
                );
            }
        },
        [t]
    );
};
