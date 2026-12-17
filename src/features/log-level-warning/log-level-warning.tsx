import { Button } from '@/components/button';
import { WarningNote } from '@/components/warning-note';
import { useTranslation } from '@/i18n';
import { logsUserText } from '@/features/settings/system/log-level-settings/log-level.helpers';
import { useLogLevelState } from '@/features/settings/system/log-level-settings/hooks/use-log-level-state';

/** Shown on the Dicter and Réunion pages while the trace log level writes dictated words to disk. */
export const LogLevelWarning = () => {
    const { t } = useTranslation();
    const { logLevel, setLogLevel } = useLogLevelState();

    if (!logsUserText(logLevel)) {
        return null;
    }
    return (
        <WarningNote data-testid="log-level-warning">
            <p>
                {t(
                    'Trace logs are on: what you dictate, the clipboard and your dictionary are written to the log file on disk, which is never deleted automatically.'
                )}
            </p>
            <Button variant="subtle" size="sm" className="mt-2" onClick={() => void setLogLevel('info')}>
                {t('Back to the Info level')}
            </Button>
        </WarningNote>
    );
};
