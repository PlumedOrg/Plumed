import { Page } from '@/components/page';
import { useTranslation } from '@/i18n';
import { ModelDownloadFailure } from '@/features/model/model-download-failure/model-download-failure';

interface DownloadFailureProps {
    error: unknown;
    /** The model that failed to download. */
    variant: string;
    onRetry: () => void;
    /** The model was installed from downloaded files. */
    onInstalled: () => void;
    /** Back to the model step of the wizard. */
    onChooseAnother: () => void;
}

// Plumed fork (written with Claude Code): the speech model download started by
// the first launch questions failed (or was cancelled) after they were
// answered. Shown in the downloads dialog, which then stays open: the app
// needs a model, so the only ways out are Retry, another model or an offline
// install.
export const DownloadFailure = ({ error, variant, onRetry, onInstalled, onChooseAnother }: DownloadFailureProps) => {
    const { t } = useTranslation();
    return (
        <>
            <ModelDownloadFailure error={error} variants={[variant]} onInstalled={onInstalled} />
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
