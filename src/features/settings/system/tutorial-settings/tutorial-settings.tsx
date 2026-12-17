import { GraduationCap } from 'lucide-react';
import { toast } from 'react-toastify';
import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Switch } from '@/components/switch';
import { useTranslation } from '@/i18n';
import { setTutorialCompleted, useTutorialProgress } from '@/features/tutorial/tutorial-progress';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): the Tutorial leaves the sidebar once
// finished; this switch brings it back (its progress is kept, "Start over" is
// on its page).
export const TutorialSettings = () => {
    const { t } = useTranslation();
    const { completed } = useTutorialProgress();

    const onChange = (shown: boolean) => {
        setTutorialCompleted(!shown).catch((e: unknown) => {
            toast.error(t('Failed to save the tutorial state'));
            logError('Failed to save the tutorial state', e);
        });
    };

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={t('On')}>
                <Typography.Title className="flex items-center gap-2">
                    <GraduationCap className="w-4 h-4 text-muted-foreground" />
                    {t('Tutorial')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t('Shows the Tutorial in the sidebar. It disappears once you have finished it.')}
                </Typography.Paragraph>
            </SettingsUI.Description>
            <Switch
                checked={completed === false}
                disabled={completed === null}
                onCheckedChange={onChange}
                data-testid="tutorial-settings-switch"
            />
        </SettingsUI.Item>
    );
};
