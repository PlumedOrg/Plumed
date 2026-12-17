import { invoke } from '@tauri-apps/api/core';
import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import { ModelDownloadProgress } from '../model-download-progress/model-download-progress';
import { RunningModelDownload } from '../types';
import { logError } from '@/components/lib/log';

const cancel = (variant: string) => {
    invoke('cancel_model_download', { variant }).catch((e) => logError('Failed to cancel the download', e));
};

// Plumed fork (written with Claude Code): each running model download with its
// progress bar and its own Cancel button.
export const ModelDownloadsList = ({ downloads }: { downloads: RunningModelDownload[] }) => {
    const { t } = useTranslation();
    return (
        <ul className="space-y-3" data-testid="model-downloads">
            {downloads.map((download) => (
                <li key={download.variant} className="space-y-1">
                    <div className="flex items-center justify-between gap-2">
                        <span className="text-sm font-medium">{download.name}</span>
                        <Page.SecondaryButton
                            onClick={() => cancel(download.variant)}
                            aria-label={t('Cancel the download of {{name}}', { name: download.name })}
                            data-testid={`model-download-cancel-${download.variant}`}
                        >
                            {t('Cancel')}
                        </Page.SecondaryButton>
                    </div>
                    <ModelDownloadProgress progress={download.progress} />
                </li>
            ))}
        </ul>
    );
};
