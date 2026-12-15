import { Lock } from 'lucide-react';
import { useTranslation } from '@/i18n';

/** Plumed fork: says a setting is locked by the administrator's policy.json. */
export const AdminLockedNote = () => {
    const { t } = useTranslation();
    return (
        <p className="flex items-center gap-1.5 text-sm font-medium" data-testid="admin-locked">
            <Lock className="w-3.5 h-3.5" aria-hidden="true" />
            {t('Set by the administrator')}
        </p>
    );
};
