import { Fragment } from 'react';
import { ExternalLink } from '@/components/external-link';
import { MarkdownText } from '@/components/markdown-text';
import { SettingsUI } from '@/components/settings-ui';
import { searchUnit } from '@/components/settings-ui.helpers';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { PLUMED_FAQ_URL, PLUMED_SITE_URL } from '@/utils/plumed-links';
import { parseFaq } from './faq.helpers';
import faqMarkdown from '../../../website/src/content/docs/docs/faq.md?raw';

// Plumed fork (written with Claude Code): the FAQ tab of Settings, the
// website's FAQ as bundled at build time (readable offline), with a link to
// the online one, which may be newer.

const FAQ = parseFaq(faqMarkdown);

export const Faq = () => {
    const { t } = useTranslation();
    return (
        <div className="space-y-4">
            <Typography.Paragraph>
                {t('Frequently asked questions, as of this version of Plumed. The latest version is online:')}{' '}
                <ExternalLink href={PLUMED_FAQ_URL}>{t('FAQ on plumed.fr')}</ExternalLink>
            </Typography.Paragraph>
            <SettingsUI.Container>
                {FAQ.map((entry, index) => (
                    <Fragment key={entry.question}>
                        {index > 0 && <SettingsUI.Separator />}
                        <section className="space-y-2 p-4" {...searchUnit}>
                            <h3 className="text-base font-medium text-sky-400">{entry.question}</h3>
                            <MarkdownText markdown={entry.answer} linkBase={PLUMED_SITE_URL} />
                        </section>
                    </Fragment>
                ))}
            </SettingsUI.Container>
        </div>
    );
};
