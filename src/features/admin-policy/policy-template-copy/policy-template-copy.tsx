import { Copy } from 'lucide-react';
import { useCopyFeedback } from '@/components/hooks/use-copy-feedback';
import { Page } from '@/components/page';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { usePolicyTemplate } from '../hooks/use-policy-template';

// Plumed fork (written with Claude Code): copies every policy.json key with
// its default value, so an administrator writing the file starts from a
// complete, valid policy instead of typing key names.
export const PolicyTemplateCopy = () => {
    const { t } = useTranslation();
    const template = usePolicyTemplate();
    const { copied, handleCopy } = useCopyFeedback(template ?? '');

    if (template == null) {
        return null;
    }

    return (
        <div className="flex flex-wrap items-center gap-2" data-testid="policy-template-copy">
            <Typography.Paragraph>
                {t('For administrators: every policy.json key with its default value (locks nothing).')}
            </Typography.Paragraph>
            <Page.SecondaryButton onClick={() => void handleCopy()} aria-label={t('Copy the policy.json template')}>
                <Copy className="w-4 h-4" />
                {copied ? t('Copied') : t('Copy the policy.json template')}
            </Page.SecondaryButton>
        </div>
    );
};
