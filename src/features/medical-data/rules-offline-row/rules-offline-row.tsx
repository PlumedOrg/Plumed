import { useTranslation } from '@/i18n';
import { OfflineRow, PickFilesButton } from '@/features/offline-update/offline-row/offline-row';
import { useDownloadLinks } from '@/features/offline-update/use-download-links';
import { useInstallDownloadedFiles } from '../hooks/use-install-downloaded-files';

interface RulesOfflineRowProps {
    focused: boolean;
    onInstalled?: () => void;
}

// Plumed fork (written with Claude Code): the rules row of the offline update
// window: every file of the medical data and dictation rules releases, then
// one picker for all of them (files are matched by content, so a renamed
// download works).
export const RulesOfflineRow = ({ focused, onInstalled }: RulesOfflineRowProps) => {
    const { t } = useTranslation();
    const links = useDownloadLinks([
        { command: 'get_rules_download_links', args: { kind: 'medical' } },
        { command: 'get_rules_download_links', args: { kind: 'dictation' } },
    ]);
    const offline = useInstallDownloadedFiles(onInstalled);
    return (
        <OfflineRow
            title={t('Medical and dictation rules')}
            links={links}
            focused={focused}
            error={offline.error == null ? null : { title: t('Nothing was installed.'), detail: offline.error }}
            installed={offline.installed}
            data-testid="offline-row-rules"
        >
            <PickFilesButton onPick={offline.install} data-testid="offline-row-rules-pick" />
        </OfflineRow>
    );
};
