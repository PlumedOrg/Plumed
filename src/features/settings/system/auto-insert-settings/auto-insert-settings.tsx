import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Switch } from '@/components/switch';
import { TextCursorInput } from 'lucide-react';
import { useAutoInsertState } from './hooks/use-auto-insert-state';
import { useTranslation } from '@/i18n';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { pinsPasteMethod } from '@/features/admin-policy/admin-policy.helpers';

export const AutoInsertSettings = () => {
    const { autoInsert, setAutoInsert } = useAutoInsertState();
    const { t } = useTranslation();
    // Plumed fork: an administrator's policy.json pinning the insertion method keeps it on.
    const locked = pinsPasteMethod(useAdminPolicy());

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={t('On')}>
                <Typography.Title className="flex items-center gap-2">
                    <TextCursorInput className="w-4 h-4 text-muted-foreground" />
                    {t('Automatic insert')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t(
                        'Insert the transcription automatically at the cursor. When off, use the "Paste last transcript" shortcut to insert it.'
                    )}
                </Typography.Paragraph>
                {locked && <AdminLockedNote />}
            </SettingsUI.Description>
            <Switch
                checked={autoInsert}
                onCheckedChange={setAutoInsert}
                disabled={locked}
                data-testid="auto-insert-switch"
            />
        </SettingsUI.Item>
    );
};
