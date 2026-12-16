import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Switch } from '@/components/switch';
import { Clipboard } from 'lucide-react';
import { useCopyToClipboardState } from './hooks/use-copy-to-clipboard-state';
import { useTranslation } from '@/i18n';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { forbids } from '@/features/admin-policy/admin-policy.helpers';

export const CopyToClipboardSettings = () => {
    const { copyToClipboard, setCopyToClipboard } = useCopyToClipboardState();
    const { t } = useTranslation();
    // Plumed fork: an administrator's policy.json can forbid it (the backend refuses turning it on).
    const locked = forbids(useAdminPolicy(), 'allow_clipboard_copy');

    return (
        <SettingsUI.Item>
            <SettingsUI.Description
                factoryDefault={t('{{value}}, on Wayland: {{wayland}}', { value: t('Off'), wayland: t('On') })}
            >
                <Typography.Title className="flex items-center gap-2">
                    <Clipboard className="w-4 h-4 text-muted-foreground" />
                    {t('Copy to Clipboard')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t('Keep transcription in clipboard after recording finishes')}
                </Typography.Paragraph>
                {locked && <AdminLockedNote />}
            </SettingsUI.Description>
            <Switch checked={copyToClipboard} onCheckedChange={setCopyToClipboard} disabled={locked} data-testid="copy-to-clipboard-switch" />
        </SettingsUI.Item>
    );
};
