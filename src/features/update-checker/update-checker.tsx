import { useEffect, useRef } from 'react';
import { RefreshCcw, Download } from 'lucide-react';
import { useTranslation } from '@/i18n';
import { useAppUpdateChannel } from './hooks/use-app-update-channel';
import { useAppUpdate } from './hooks/use-app-update';
import { useAppUpdateOffer } from './hooks/use-app-update-offer';
import { openAppUpdateDialog } from './app-update-dialog/app-update-dialog-store';

type UpdateCheckerProps = {
    className?: string;
};

// Plumed fork (written with Claude Code): the check and the install run in
// Rust (`src-tauri/src/app_update.rs`), which picks the channel's manifest and
// falls back to the Plumed relay when GitHub is unreachable. The automatic
// checks run in Rust too (`daily_checks.rs`: at startup, then daily, never in
// the headless `serve` and `transcribe` commands, whose hidden window still
// loads this page), so this component only checks again when the user
// changes the channel. The button shows
// only when an update is available, or always when the user disabled the
// automatic check (then it checks the stable channel on demand). With an
// update available it opens the update popup (release notes, Install), which
// also shows the download progress; it never installs by itself.
export const UpdateChecker = ({ className = '' }: UpdateCheckerProps) => {
    const [channel] = useAppUpdateChannel();
    const { t } = useTranslation();
    const { isChecking, updateAvailable, setUpdateAvailable, showUpToDate, checkForUpdates } = useAppUpdate();

    const offer = useAppUpdateOffer();
    useEffect(() => {
        if (offer !== null) setUpdateAvailable(true);
    }, [offer]);

    // Checks again when the user changes the channel (not when it loads): a
    // beta found earlier is not an update on the stable channel.
    const channelLoaded = useRef(false);
    useEffect(() => {
        if (channel === null) return;
        if (!channelLoaded.current) {
            channelLoaded.current = true;
            return;
        }
        setUpdateAvailable(false);
        if (channel !== 'disabled') void checkForUpdates(false);
    }, [channel]);

    const getUpdateStatusText = () => {
        if (isChecking) return t('Checking...');
        if (showUpToDate) return t('Up to date');
        if (updateAvailable) return t('Update available');
        return t('Check for updates');
    };

    const onClick = () => {
        if (updateAvailable) return openAppUpdateDialog();
        if (!isChecking) return checkForUpdates(true);
    };

    if (!updateAvailable && channel !== 'disabled') return null;

    const isClickable = !isChecking && (updateAvailable || !showUpToDate);

    return (
        <button
            onClick={onClick}
            disabled={!isClickable}
            className={`text-xs transition-colors flex items-center gap-1.5 px-2 py-1 rounded cursor-pointer disabled:opacity-50 ${
                updateAvailable
                    ? 'text-highlight-500 hover:text-highlight-400 hover:bg-highlight-500/10'
                    : 'text-muted-foreground hover:text-foreground hover:bg-accent'
            } ${className}`}
        >
            {updateAvailable ? <Download className="w-4 h-4" /> : <RefreshCcw className="w-4 h-4" />}
            <span>{getUpdateStatusText()}</span>
        </button>
    );
};

export default UpdateChecker;
