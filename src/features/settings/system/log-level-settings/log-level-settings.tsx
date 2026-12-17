import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { Button } from '@/components/button';
import { Terminal, TriangleAlert, FolderOpen } from 'lucide-react';
import { Select, SelectContent, SelectItem, SelectSeparator, SelectTrigger, SelectValue } from '@/components/select';
import { useTranslation } from '@/i18n';
import { useLogLevelState } from './hooks/use-log-level-state';
import { isSensitiveLogLevel } from './log-level.helpers';
import { revealLogFolder } from '@/utils/log-folder';
import { toast } from 'react-toastify';
import { logError } from '@/components/lib/log';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { AdminLockedNote } from '@/features/admin-policy/admin-locked-note';
import { forbids } from '@/features/admin-policy/admin-policy.helpers';

const LOG_LEVELS = [
    { value: 'off', label: 'Off' },
    { value: 'error', label: 'Error' },
    { value: 'warn', label: 'Warning' },
    { value: 'info', label: 'Info' },
    { value: 'debug', label: 'Debug' },
    { value: 'trace', label: 'Trace' },
];

const [OFF_LEVEL, ...VERBOSITY_LEVELS] = LOG_LEVELS;

export const LogLevelSettings = () => {
    const { t } = useTranslation();
    const { logLevel, setLogLevel } = useLogLevelState();
    // Plumed fork: an administrator's policy.json can forbid debug and trace (the backend refuses them).
    const locked = forbids(useAdminPolicy(), 'allow_debug_logs');

    const isSensitiveLevel = isSensitiveLogLevel(logLevel);
    const isLoggingDisabled = logLevel === OFF_LEVEL.value;

    const handleOpenLogFolder = async () => {
        try {
            await revealLogFolder();
        } catch (error) {
            logError('Failed to open log folder', error);
            toast.error(t('Failed to open log folder'));
        }
    };

    return (
        <SettingsUI.Item>
            <SettingsUI.Description factoryDefault={t('Info')}>
                <Typography.Title className="flex items-center gap-2">
                    <Terminal className="w-4 h-4 text-muted-foreground" />
                    {t('Log Level')}
                </Typography.Title>
                <Typography.Paragraph>{t('Set the verbosity of application logs.')}</Typography.Paragraph>
                {isSensitiveLevel && (
                    <div className="flex items-center gap-2 mt-2">
                        <TriangleAlert className="h-3.5 w-3.5 shrink-0 text-warning" />
                        <span className="text-xs text-warning">
                            {t(
                                'Warning: the Trace level writes your transcriptions, the clipboard and your dictionary in the logs.'
                            )}
                        </span>
                    </div>
                )}
                {isLoggingDisabled && (
                    <p className="text-xs text-muted-foreground mt-2">
                        {t('No logs are written. Set a level again before reporting a bug.')}
                    </p>
                )}
                {locked && <AdminLockedNote />}
            </SettingsUI.Description>
            <div className="flex items-center gap-2">
                <Select value={logLevel} onValueChange={setLogLevel}>
                    <SelectTrigger className="w-[180px]" data-testid="log-level-select">
                        <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                        <SelectItem value={OFF_LEVEL.value}>{t(OFF_LEVEL.label)}</SelectItem>
                        <SelectSeparator />
                        {VERBOSITY_LEVELS.map((level) => (
                            <SelectItem
                                key={level.value}
                                value={level.value}
                                disabled={locked && isSensitiveLogLevel(level.value)}
                            >
                                {t(level.label)}
                            </SelectItem>
                        ))}
                    </SelectContent>
                </Select>
                <Button
                    variant="subtle"
                    size="icon"
                    onClick={handleOpenLogFolder}
                    title={t('View logs')}
                    data-testid="open-log-folder-button"
                >
                    <FolderOpen className="w-4 h-4" />
                </Button>
            </div>
        </SettingsUI.Item>
    );
};
