import type { Translate } from '@/i18n/translate';

/** Why the automatic update checks failed (`take_update_check_failure`), one string per check. */
export interface UpdateCheckFailure {
    app: string | null;
    rules: string | null;
}

/** One short sentence saying which checks failed. */
export const failureTitle = (failure: UpdateCheckFailure, t: Translate): string => {
    if (failure.app != null && failure.rules != null) {
        return t('The update checks all failed.');
    }
    return failure.rules != null ? t('Could not check for rules updates.') : t('Could not check for Plumed updates.');
};
