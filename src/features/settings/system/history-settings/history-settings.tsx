import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Switch } from '@/components/switch';
import { useHistoryPersistenceState } from './hooks/use-history-persistence-state';
import { Shield } from 'lucide-react';
import { useTranslation } from '@/i18n';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { forbids } from '@/features/admin-policy/admin-policy.helpers';

export const HistorySettings = () => {
    const { persistHistory, setPersistHistory } = useHistoryPersistenceState();
    const { t } = useTranslation();
    // Plumed fork: an administrator's policy.json can forbid it (the backend refuses turning it on).
    const locked = forbids(useAdminPolicy(), 'allow_saved_history');

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={t('Off')}>
                <Typography.Title className="flex items-center gap-2">
                    <Shield className="w-4 h-4 text-muted-foreground" />
                    {t('History persistence')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t('Store the last five transcriptions on disk. They are still erased after one hour, and when Plumed closes or starts. Disable to keep history in memory only.')}
                </Typography.Paragraph>
                {locked && <AdminLockedNote />}
            </SettingsUI.Description>
            <Switch checked={persistHistory} onCheckedChange={setPersistHistory} disabled={locked} data-testid="persist-history-switch" />
        </SettingsUI.Item>
    );
};
