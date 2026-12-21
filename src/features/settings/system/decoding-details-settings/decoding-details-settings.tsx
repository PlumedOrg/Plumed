import { ScanSearch } from 'lucide-react';
import { useTranslation } from '@/i18n';
import { BooleanSettingItem } from '../boolean-setting-item/boolean-setting-item';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { forbids } from '@/features/admin-policy/admin-policy.helpers';

// Plumed fork (written with Claude Code): record the speech decoder's
// hypotheses, shown as the first step of a history entry's details.
export const DecodingDetailsSettings = () => {
    const { t } = useTranslation();
    return (
        <BooleanSettingItem
            settingKey="decoding_details"
            command="set_decoding_details"
            errorMessage={t('Failed to save the decoding details setting')}
            icon={ScanSearch}
            title={t('Decoding details')}
            description={t(
                'Records what the speech model hesitated between (chosen words, alternatives, phrase boosting bonus, sound-alike pass), shown as the first step of each dictation in the history, to understand a recognition error. Transcription is a little slower. Only the first 3 minutes of a dictation are recorded, kept in memory with their transcript only, never on disk. Not used by Meeting, the local API or the command line.'
            )}
            locked={forbids(useAdminPolicy(), 'allow_decoding_details')}
        />
    );
};
