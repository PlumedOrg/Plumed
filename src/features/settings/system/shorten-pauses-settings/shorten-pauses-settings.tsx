import { Scissors } from 'lucide-react';
import { useTranslation } from '@/i18n';
import { BooleanSettingItem } from '../boolean-setting-item/boolean-setting-item';

export const ShortenPausesSettings = () => {
    const { t } = useTranslation();
    return (
        <BooleanSettingItem
            settingKey="shorten_pauses"
            command="set_shorten_pauses"
            errorMessage={t('Failed to save the long pauses setting')}
            defaultOn
            icon={Scissors}
            title={t('Shorten long pauses')}
            description={t(
                'Pauses longer than 1 second (while you think, for example) are shortened to 1 second before transcription, as is the silence before the first word and after the last one. Words are never cut. Also applies to audio files, PhoneMic and meetings, whose timestamps stay those of the original audio.'
            )}
        />
    );
};
