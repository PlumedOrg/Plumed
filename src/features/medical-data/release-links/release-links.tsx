import { useTranslation } from '@/i18n';
import { ExternalLink } from '@/components/external-link';
import { PLUMED_DICTATION_RULES_RELEASE_URL, PLUMED_MEDICAL_DATA_RELEASE_URL } from '@/utils/plumed-links';

// Plumed fork (written with Claude Code): the release pages of the signed
// sets, for downloading them with the browser when Plumed cannot reach GitHub.
export const ReleaseLinks = () => {
    const { t } = useTranslation();

    return (
        <span className="inline-flex flex-wrap gap-x-3">
            <ExternalLink href={PLUMED_MEDICAL_DATA_RELEASE_URL}>
                {t('Open the medical rules release page')}
            </ExternalLink>
            <ExternalLink href={PLUMED_DICTATION_RULES_RELEASE_URL}>
                {t('Open the dictation rules release page')}
            </ExternalLink>
        </span>
    );
};
