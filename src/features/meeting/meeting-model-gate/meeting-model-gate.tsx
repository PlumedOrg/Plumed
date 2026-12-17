import { ReactNode, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { Download } from 'lucide-react';
import { Page } from '@/components/page';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { useModelDownload } from '@/features/model/hooks/use-model-download';
import { useModelDownloads } from '@/features/model/hooks/use-model-downloads';
import { formatBytes } from '@/features/model/model.helpers';
import { ModelDownloadFailure } from '@/features/model/model-download-failure/model-download-failure';
import { ModelVariantStatus } from '@/features/model/types';
import { logError } from '@/components/lib/log';

const downloadMeetingModel = (variant: string) => invoke<ModelVariantStatus[]>('download_meeting_model', { variant });

// Plumed fork (written with Claude Code): the meeting needs the speaker
// diarization and voice models. Plumed downloads them at startup; this offers
// the download again when that failed or was cancelled. The progress is in the
// downloads dialog.
export const MeetingModelGate = ({ children }: { children: ReactNode }) => {
    const { t, i18n } = useTranslation();
    const [models, setModels] = useState<ModelVariantStatus[] | null>(null);
    const download = useModelDownload<ModelVariantStatus[]>(setModels, downloadMeetingModel);

    const downloadsRunning = useModelDownloads().length;

    const readStatus = () => {
        invoke<ModelVariantStatus[]>('get_meeting_models_status')
            .then(setModels)
            .catch((e) => logError('Failed to read the meeting models', e));
    };

    // read again whenever a download ends (the startup one included)
    useEffect(readStatus, [downloadsRunning]);

    if (models == null) {
        return null;
    }
    const missing = models.filter((model) => model.installed == null);
    if (missing.length === 0) {
        return <>{children}</>;
    }
    // one after the other: the backend downloads one Réunion model at a time
    const downloadMissing = async () => {
        for (const model of missing) {
            if (!(await download.start(model.id))) {
                return;
            }
        }
    };
    return (
        <div className="rounded-md border border-border bg-background p-4 space-y-3" data-testid="meeting-model-gate">
            <Typography.Paragraph>
                {t(
                    'To tell the speakers apart, the meeting mode needs speaker recognition models ({{size}}). They run on this computer.',
                    {
                        size: formatBytes(
                            missing.reduce((total, model) => total + model.size, 0),
                            t,
                            i18n.language
                        ),
                    }
                )}
            </Typography.Paragraph>
            <Page.PrimaryButton
                onClick={() => void downloadMissing()}
                disabled={download.running}
                data-testid="meeting-model-download"
            >
                <Download />
                {t('Download')}
            </Page.PrimaryButton>
            {!download.running && download.error != null && (
                <ModelDownloadFailure
                    error={download.error}
                    variants={missing.map((model) => model.id)}
                    onInstalled={() => {
                        download.reset();
                        readStatus();
                    }}
                />
            )}
        </div>
    );
};
