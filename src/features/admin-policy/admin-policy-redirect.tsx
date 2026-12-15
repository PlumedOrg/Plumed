import { Navigate, useLocation } from '@tanstack/react-router';
import { hidesRoute } from './admin-policy.helpers';
import { useAdminPolicy } from './hooks/use-admin-policy';

/** Plumed fork: a page hidden by the administrator's policy.json leads back to Dicter. */
export const AdminPolicyRedirect = () => {
    const { pathname } = useLocation();
    const policy = useAdminPolicy();
    if (hidesRoute(policy, pathname)) {
        return <Navigate to="/" />;
    }
    return null;
};
