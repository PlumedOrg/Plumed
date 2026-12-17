import { invoke } from '@tauri-apps/api/core';
import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Button } from '@/components/button';
import { Switch } from '@/components/switch';
import { useKeepRecordingsState } from './hooks/use-keep-recordings-state';
import { FileAudio, FolderOpen } from 'lucide-react';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { forbids } from '@/features/admin-policy/admin-policy.helpers';
import { logError } from '@/components/lib/log';

export const KeepRecordingsSettings = () => {
    const { keepRecordings, setKeepRecordings } = useKeepRecordingsState();
    const { t } = useTranslation();
    // Plumed fork: an administrator's policy.json can forbid it (the backend refuses turning it on).
    const locked = forbids(useAdminPolicy(), 'allow_kept_recordings');

    const handleOpenRecordingsFolder = async () => {
        try {
            const recordingsDir = await invoke<string>('get_recordings_dir');
            await revealItemInDir(recordingsDir);
        } catch (error) {
            logError('Failed to open recordings folder', error);
            toast.error(t('Failed to open recordings folder'));
        }
    };

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={t('Off')}>
                <Typography.Title className="flex items-center gap-2">
                    <FileAudio className="w-4 h-4 text-muted-foreground" />
                    {t('Keep audio recordings')}
                </Typography.Title>
                <Typography.Paragraph>
                    {t(
                        'Keep the last five recordings instead of deleting them after transcription, for one hour at most and until Plumed closes, in a folder only your account can read (on Linux usually in memory, erased at logout). The folder button opens it.'
                    )}
                </Typography.Paragraph>
                {locked && <AdminLockedNote />}
            </SettingsUI.Description>
            <div className="flex items-center gap-2">
                <Switch checked={keepRecordings} onCheckedChange={setKeepRecordings} disabled={locked} data-testid="keep-recordings-switch" />
                <Button
                    variant="subtle"
                    size="icon"
                    onClick={handleOpenRecordingsFolder}
                    title={t('View recordings')}
                    data-testid="open-recordings-folder-button"
                >
                    <FolderOpen className="w-4 h-4" />
                </Button>
            </div>
        </SettingsUI.Item>
    );
};
