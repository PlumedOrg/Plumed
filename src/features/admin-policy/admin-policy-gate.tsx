import type { ReactNode } from 'react';
import { useAdminIconLoaded } from './hooks/use-admin-icon';
import { useAdminPolicyLoaded } from './hooks/use-admin-policy';

interface AdminPolicyGateProps {
    children: ReactNode;
}

/**
 * Plumed fork: renders nothing until the administrator's policy and icon are
 * loaded (a few milliseconds), so a page, tab or control the policy hides or
 * locks never shows for a moment at startup. A failed request counts as no
 * policy, so the app never hangs.
 */
export const AdminPolicyGate = ({ children }: AdminPolicyGateProps) => {
    const policyLoaded = useAdminPolicyLoaded();
    const iconLoaded = useAdminIconLoaded();
    if (!policyLoaded || !iconLoaded) {
        return null;
    }
    return <>{children}</>;
};
