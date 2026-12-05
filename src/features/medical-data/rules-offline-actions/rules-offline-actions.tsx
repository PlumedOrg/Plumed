import { openUrl } from '@tauri-apps/plugin-opener';
import { ErrorLines } from '@/components/error-lines';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';
import { PLUMED_DICTATION_RULES_RELEASE_URL, PLUMED_MEDICAL_DATA_RELEASE_URL } from '@/utils/plumed-links';
import { useInstallDownloadedFiles } from '../hooks/use-install-downloaded-files';

interface RulesOfflineActionsProps {
    onInstalled?: () => void;
    withBugReport?: boolean;
}

const openReleasePages = () => {
    for (const url of [PLUMED_MEDICAL_DATA_RELEASE_URL, PLUMED_DICTATION_RULES_RELEASE_URL]) {
        openUrl(url).catch((e) => console.error('Failed to open the release page:', e));
    }
};

// Plumed fork (written with Claude Code): the rules offline update, for when
// Plumed cannot reach GitHub but the browser can: open both release pages,
// then pick the downloaded files (checked like an online update).
export const RulesOfflineActions = ({ onInstalled, withBugReport }: RulesOfflineActionsProps) => {
    const install = useInstallDownloadedFiles(onInstalled);

    return (
        <OfflineUpdateActions
            onOpenInBrowser={openReleasePages}
            onOfflineUpdate={install}
            withBugReport={withBugReport}
            data-testid="rules-offline"
        />
    );
};

interface RulesFailureProps {
    title: string;
    detail?: string;
    onInstalled?: () => void;
    'data-testid'?: string;
}

/** A failed rules check or download: the error, then the offline update and bug report buttons. */
export const RulesFailure = ({ title, detail, onInstalled, 'data-testid': testId }: RulesFailureProps) => (
    <div className="flex flex-col gap-2" data-testid={testId}>
        <ErrorLines title={title} detail={detail} />
        <RulesOfflineActions onInstalled={onInstalled} />
    </div>
);
