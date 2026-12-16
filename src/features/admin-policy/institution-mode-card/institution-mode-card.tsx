import { Building2, User } from 'lucide-react';
import { SettingsUI } from '@/components/settings-ui';
import { Typography } from '@/components/typography';
import { WarningNote } from '@/components/warning-note';
import { useTranslation } from '@/i18n';
import { brandingApplied, isInstitutional, policyRestrictions } from '../admin-policy.helpers';
import { useAdminPolicy } from '../hooks/use-admin-policy';
import { useAdminStatus } from '../hooks/use-admin-status';
import { PolicyTemplateCopy } from '../policy-template-copy/policy-template-copy';

// Plumed fork (written with Claude Code): first item of Settings > General, says
// whether the institution's administrator manages Plumed on this computer
// (policy.json or preset.murmure) and what the policy sets.
export const InstitutionModeCard = () => {
    const { t } = useTranslation();
    const status = useAdminStatus();
    const policy = useAdminPolicy();

    if (status == null) {
        return null;
    }

    const institutional = isInstitutional(status);
    const applied = status.policy === 'applied' && policy != null ? policy : null;
    const restrictions = applied != null ? policyRestrictions(applied) : [];
    const branding = applied != null ? brandingApplied(applied) : [];
    const institutionName = applied?.institution_name ?? null;
    const Icon = institutional ? Building2 : User;

    return (
        <SettingsUI.Item className="items-start" data-testid="institution-mode-card">
            <div className="w-full space-y-2">
                <Typography.Title className="flex items-center gap-2">
                    <Icon className="w-4 h-4 text-muted-foreground" />
                    {institutional ? t('Institutional mode') : t('Personal mode')}
                </Typography.Title>
                {institutional ? (
                    <Typography.Paragraph>
                        {t('Plumed is managed by your institution: some settings are set by the administrator.')}
                    </Typography.Paragraph>
                ) : (
                    <Typography.Paragraph>{t('No administrator policy on this computer.')}</Typography.Paragraph>
                )}
                {institutionName != null && (
                    <Typography.Paragraph data-testid="institution-mode-name">
                        {t('Institution:')} <span className="font-semibold">{institutionName}</span>
                    </Typography.Paragraph>
                )}
                {status.policy === 'unreadable' && (
                    <WarningNote data-testid="institution-mode-unreadable">
                        {t(
                            "The administrator's policy file could not be read, so every feature it can lock is turned off. Contact your IT team."
                        )}
                    </WarningNote>
                )}
                {status.policy === 'untrusted' && (
                    <WarningNote data-testid="institution-mode-untrusted">
                        {t('A policy file was found but ignored, because a regular user could have written it.')}
                    </WarningNote>
                )}
                {status.warnings.length > 0 && (
                    <WarningNote data-testid="institution-mode-warnings">
                        {t('Problems with the administrator files:')}
                        <ul className="list-disc pl-5 space-y-1">
                            {status.warnings.map((warning) => (
                                <li key={warning} className="break-all">
                                    {warning}
                                </li>
                            ))}
                        </ul>
                    </WarningNote>
                )}
                {restrictions.length > 0 && (
                    <ul className="list-disc pl-5 space-y-1 text-sm" data-testid="institution-mode-restrictions">
                        {restrictions.map((restriction) => (
                            <li key={restriction.text + (restriction.detail ?? '')}>
                                {t(restriction.text)}
                                {restriction.detail != null && (
                                    <>
                                        {' '}
                                        <code className="font-mono break-all">{restriction.detail}</code>
                                    </>
                                )}
                            </li>
                        ))}
                    </ul>
                )}
                {branding.length > 0 && (
                    <Typography.Paragraph data-testid="institution-mode-branding">
                        {t('Branding:')} {branding.map((item) => t(item)).join(', ')}
                    </Typography.Paragraph>
                )}
                {status.preset_applied && (
                    <Typography.Paragraph data-testid="institution-mode-preset">
                        {t('Default settings were set by the administrator; you can still change them.')}
                    </Typography.Paragraph>
                )}
                {status.folder != null && (institutional || status.policy === 'untrusted') && (
                    <Typography.Paragraph data-testid="institution-mode-folder">
                        {t('Administrator files folder:')}{' '}
                        <code className="font-mono break-all">{status.folder}</code>
                    </Typography.Paragraph>
                )}
                <PolicyTemplateCopy />
            </div>
        </SettingsUI.Item>
    );
};
