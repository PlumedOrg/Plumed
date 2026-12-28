import { useTranslation } from '@/i18n';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { allowsPhoneMic } from '@/features/admin-policy/admin-policy.helpers';

// Plumed fork (written with Mistral Vibe): the advice shown when a recording is
// attempted without a microphone. PhoneMic is suggested unless the
// administrator's policy forbids it (`allow_phone_mic`).
export const useNoMicrophoneMessage = (): string => {
    const { t } = useTranslation();
    const policy = useAdminPolicy();
    return allowsPhoneMic(policy)
        ? t('No microphone found: plug one in, or use PhoneMic.')
        : t('No microphone found: plug one in.');
};
