import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { DatabaseZap, Loader2 } from 'lucide-react';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { Page } from '@/components/page';
import { Typography } from '@/components/typography';
import { formatData } from '@/features/home/statistics/statistics.helpers';
import { useMedicalDataChangeToast } from '../hooks/use-medical-data-change-toast';
import { medicalDataSetVersions } from '../medical-data.helpers';
import { RulesFailure } from '../rules-offline-actions/rules-offline-actions';
import { UpdateChangesReview } from './update-changes-review';
import { MedicalDataChange, MedicalDataOffer, MedicalDataProgress } from '../types';
import { formatPercent } from '@/utils/format-percent';
import { logError } from '@/components/lib/log';

interface MedicalDataUpdateDialogProps {
    /** The update to offer; the dialog is open while it is not null. */
    offer: MedicalDataOffer | null;
    /** Any answer: "Not now", "Skip this version", a finished download, or closing the dialog. */
    onClose: () => void;
    onInstalled?: () => void;
}

// Plumed fork (written with Claude Code): offers a newer signed medical rules
// set. Nothing is downloaded until the user clicks "Download".
export const MedicalDataUpdateDialog = ({ offer, onClose, onInstalled }: MedicalDataUpdateDialogProps) => {
    const { t, i18n } = useTranslation();
    const showChange = useMedicalDataChangeToast();
    const [progress, setProgress] = useState<MedicalDataProgress | null>(null);
    const [downloading, setDownloading] = useState(false);
    const [reviewing, setReviewing] = useState(false);
    const busy = downloading || reviewing;

    useEffect(() => {
        const unlisten = listen<MedicalDataProgress>('medical-data-download-progress', (event) =>
            setProgress(event.payload)
        );
        return () => {
            void unlisten.then((stop) => stop());
        };
    }, []);

    const size = (bytes: number) =>
        formatData(bytes / 1_000_000, i18n.language, { MB: t('MB'), GB: t('GB'), TB: t('TB') });

    const download = async () => {
        if (offer == null) {
            return;
        }
        setDownloading(true);
        setProgress(null);
        try {
            const change = await invoke<MedicalDataChange>('download_medical_data_update', { sets: offer.parts });
            showChange(change);
            onInstalled?.();
            onClose();
        } catch (e) {
            toast.error(
                <RulesFailure
                    title={t('Failed to download the rules.')}
                    detail={String(e)}
                    onInstalled={() => {
                        onInstalled?.();
                        onClose();
                    }}
                />,
                { autoClose: false }
            );
        } finally {
            setDownloading(false);
        }
    };

    const skip = () => {
        onClose();
        invoke('skip_medical_data_version', { sets: offer?.parts ?? [] }).catch((e) => {
            toast.error(t('Failed to save the medical rules update setting'));
            logError('Failed to save the medical rules update setting', e);
        });
    };

    const parts = offer?.parts ?? [];
    const fileCount = parts.reduce((sum, part) => sum + part.file_count, 0);
    const totalSize = parts.reduce((sum, part) => sum + part.total_size, 0);

    const percent =
        progress != null && progress.total > 0 ? Math.floor((progress.downloaded * 100) / progress.total) : 0;

    return (
        <Dialog
            open={offer != null}
            onOpenChange={(isOpen) => {
                if (!isOpen && !busy) {
                    onClose();
                }
            }}
        >
            <DialogContent className="max-w-lg" data-testid="medical-data-update">
                <DialogHeader className="space-y-3">
                    <div className="flex items-center gap-3">
                        <div className="w-8 h-8 bg-sky-500/15 rounded-full flex items-center justify-center flex-shrink-0">
                            <DatabaseZap className="w-4 h-4 text-sky-400" />
                        </div>
                        <DialogTitle>{t('New medical rules available')}</DialogTitle>
                    </div>
                    <DialogDescription>{t('Newer signed rules are available:')}</DialogDescription>
                </DialogHeader>

                {parts.map((part) => (
                    <div key={part.kind}>
                        <Typography.Paragraph className="font-medium">
                            {medicalDataSetVersions([part], t)}
                        </Typography.Paragraph>
                        {part.notes.length > 0 && (
                            <Typography.Paragraph className="whitespace-pre-line">{part.notes}</Typography.Paragraph>
                        )}
                    </div>
                ))}
                <Typography.Paragraph>
                    {t('{{count}} files, {{size}} to download.', {
                        count: fileCount,
                        size: size(totalSize),
                    })}
                </Typography.Paragraph>
                <Typography.Paragraph className="text-xs text-muted-foreground">
                    {t(
                        'Your own edits of the rules are kept. The files are signed by the Plumed maintainer and checked before use.'
                    )}
                </Typography.Paragraph>

                {offer != null && <UpdateChangesReview sets={offer.parts} onBusyChange={setReviewing} />}

                <DialogFooter>
                    <Page.SecondaryButton onClick={skip} disabled={busy} data-testid="medical-data-update-skip">
                        {t('Skip this version')}
                    </Page.SecondaryButton>
                    <Page.SecondaryButton
                        autoFocus
                        onClick={onClose}
                        disabled={busy}
                        data-testid="medical-data-update-later"
                    >
                        {t('Not now')}
                    </Page.SecondaryButton>
                    <Page.PrimaryButton
                        onClick={() => void download()}
                        disabled={busy}
                        data-testid="medical-data-update-download"
                    >
                        {downloading && <Loader2 className="h-4 w-4 animate-spin mr-2" />}
                        {downloading ? formatPercent(percent) : t('Download')}
                    </Page.PrimaryButton>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
