import { Page } from '@/components/page';
import { ErrorLines } from '@/components/error-lines';
import { useTranslation } from '@/i18n';
import { downloadErrorParts } from '@/features/model/model.helpers';

interface DownloadFailureProps {
    error: unknown;
    onRetry: () => void;
    /** Back to the model step of the wizard. */
    onChooseAnother: () => void;
}

// Plumed fork (written with Claude Code): the speech model download started by
// the first launch questions failed (or was cancelled) after they were
// answered. Shown in the downloads dialog, which then stays open: the app
// needs a model, so the only ways out are Retry or another model.
export const DownloadFailure = ({ error, onRetry, onChooseAnother }: DownloadFailureProps) => {
    const { t, i18n } = useTranslation();
    return (
        <>
            <ErrorLines {...downloadErrorParts(error, t, i18n.language)} data-testid="model-download-error" />
            <div className="flex justify-end gap-2">
                <Page.SecondaryButton onClick={onChooseAnother} data-testid="model-download-choose">
                    {t('Choose another model')}
                </Page.SecondaryButton>
                <Page.PrimaryButton onClick={onRetry} data-testid="model-download-retry">
                    {t('Retry')}
                </Page.PrimaryButton>
            </div>
        </>
    );
};
