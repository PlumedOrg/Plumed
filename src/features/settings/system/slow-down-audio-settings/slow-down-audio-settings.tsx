import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Snail } from 'lucide-react';
import { toast } from 'react-toastify';
import { SettingsUI } from '@/components/settings-ui';
import { Slider } from '@/components/slider';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { formatPercent } from '@/utils/format-percent';
import { AppSettings } from '@/features/settings/settings.types';
import { useSettingDefaults } from '@/features/settings/hooks/use-setting-defaults';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): playback speed of the audio before
// transcription, for fast speakers. 100% leaves it alone.
export const SlowDownAudioSettings = () => {
    const { t } = useTranslation();
    const [percent, setPercent] = useState<number | null>(null);
    const defaults = useSettingDefaults();

    useEffect(() => {
        invoke<AppSettings>('get_all_settings')
            .then((settings) => setPercent(settings.audio_speed_percent))
            .catch((e: unknown) => logError('Failed to load the audio speed', e));
    }, []);

    const save = (value: number) => {
        setPercent(value);
        invoke<number>('set_audio_speed_percent', { percent: value })
            .then(setPercent)
            .catch(() => toast.error(t('Failed to save the slow down setting')));
    };

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={defaults && formatPercent(defaults.audio_speed_percent)}>
                <Typography.Title className="flex items-center gap-2">
                    <Snail className="w-4 h-4 text-muted-foreground" />
                    {t('How much to slow down the audio')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t(
                        '75% slows the sound down by 25%, in other words plays it at 75% of its real speed (pitch unchanged), before transcribing it. It helps if you speak fast. 100% leaves the audio alone. Transcription takes a little longer. The live preview is not affected.'
                    )}
                </Typography.Paragraph>
            </SettingsUI.Description>
            {percent !== null && (
                <Slider
                    value={[percent]}
                    onValueChange={([value]) => save(value)}
                    min={25}
                    max={100}
                    step={5}
                    showValue
                    formatValue={formatPercent}
                    className="w-[180px]"
                    data-testid="audio-speed-slider"
                />
            )}
        </SettingsUI.Item>
    );
};
