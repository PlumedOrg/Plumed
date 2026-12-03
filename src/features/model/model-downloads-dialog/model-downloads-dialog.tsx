import { ReactNode } from 'react';
import { Download } from 'lucide-react';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/dialog';
import { useTranslation } from '@/i18n';
import { ModelDownloadsList } from '../model-downloads-list/model-downloads-list';
import { RunningModelDownload } from '../types';

interface ModelDownloadsDialogProps {
    downloads: RunningModelDownload[];
    /** Shown under the list, keeps the dialog open (a failed download to retry). */
    failure?: ReactNode;
    /** Another dialog shows the downloads meanwhile (the first launch questions). */
    hidden?: boolean;
}

// Plumed fork (written with Claude Code): blocks the app while any model
// downloads, so no download runs unseen and nobody uses a half-installed
// model. It cannot be dismissed: it closes once every download ended (each
// can be cancelled), unless a failure is shown.
export const ModelDownloadsDialog = ({ downloads, failure, hidden = false }: ModelDownloadsDialogProps) => {
    const { t } = useTranslation();
    return (
        <Dialog open={!hidden && (downloads.length > 0 || failure != null)}>
            <DialogContent
                className="max-w-lg"
                overlayClassName="backdrop-blur-sm"
                hideCloseButton
                onEscapeKeyDown={(event) => event.preventDefault()}
                onInteractOutside={(event) => event.preventDefault()}
                data-testid="model-downloads-dialog"
            >
                <DialogTitle className="flex items-center gap-2">
                    <Download className="w-5 h-5 text-sky-400" />
                    {t('Downloading models')}
                </DialogTitle>
                <DialogDescription>
                    {t('Plumed downloads these models only once. The app is available again as soon as they are done.')}
                </DialogDescription>
                {downloads.length > 0 && <ModelDownloadsList downloads={downloads} />}
                {failure}
            </DialogContent>
        </Dialog>
    );
};
