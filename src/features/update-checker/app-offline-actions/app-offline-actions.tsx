import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';

interface AppOfflineActionsProps {
    /** Off where nothing failed yet (settings). */
    withBugReport?: boolean;
    'data-testid'?: string;
}

// Plumed fork (written with Claude Code): offline actions of the app update:
// the offline update window, on its app row.
export const AppOfflineActions = ({ withBugReport = true, 'data-testid': testId }: AppOfflineActionsProps) => (
    <OfflineUpdateActions request={{ focus: 'app' }} withBugReport={withBugReport} data-testid={testId} />
);
