import { Mic } from 'lucide-react';
import { useTranslation } from '@/i18n';
import { BooleanSettingItem } from '../boolean-setting-item/boolean-setting-item';

export const SpeechMikeSettings = () => {
    const { t } = useTranslation();
    return (
        <BooleanSettingItem
            settingKey="speechmike_enabled"
            command="set_speechmike_enabled"
            errorMessage={t('Failed to save the SpeechMike setting')}
            icon={Mic}
            title={t('Philips SpeechMike buttons')}
            description={t(
                'When a Philips SpeechMike is connected, its REC button records, F1 cancels and F2 pastes the last transcript. Turn it off if another program (Dragon, SpeechExec) already uses these buttons.'
            )}
        />
    );
};
