import type { LucideIcon } from 'lucide-react';
import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Switch } from '@/components/switch';
import { useTranslation } from '@/i18n';
import { BooleanSettingKey, useBooleanSetting } from '@/features/settings/hooks/use-boolean-setting';
import { useSettingDefaults } from '@/features/settings/hooks/use-setting-defaults';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';

// Plumed fork (written with Claude Code): one settings row with a switch for a
// boolean setting saved through its Tauri command. Its "Default: ..." line
// reads the Rust factory value of the same key. `locked`: the administrator's
// policy.json sets it, so the switch is greyed out.
interface BooleanSettingItemProps {
    settingKey: BooleanSettingKey;
    command: string;
    errorMessage: string;
    icon: LucideIcon;
    title: string;
    description: string;
    locked?: boolean;
}

export const BooleanSettingItem = ({
    settingKey,
    command,
    errorMessage,
    icon: Icon,
    title,
    description,
    locked = false,
}: BooleanSettingItemProps) => {
    const { t } = useTranslation();
    const [enabled, setEnabled] = useBooleanSetting(settingKey, command, errorMessage);
    const defaults = useSettingDefaults();
    const factoryDefault = defaults == null ? null : defaults[settingKey] ? t('On') : t('Off');

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={factoryDefault}>
                <Typography.Title className="flex items-center gap-2">
                    <Icon className="w-4 h-4 text-muted-foreground" />
                    {title}
                </Typography.Title>
                <Typography.Paragraph>{description}</Typography.Paragraph>
                {locked && <AdminLockedNote />}
            </SettingsUI.Description>
            <Switch checked={enabled} onCheckedChange={setEnabled} disabled={locked} />
        </SettingsUI.Item>
    );
};
