import { ErrorLines } from '@/components/error-lines';
import { OfflineUpdateActions } from '@/features/offline-update/offline-update-actions';

interface RulesOfflineActionsProps {
    onInstalled?: () => void;
    withBugReport?: boolean;
}

// Plumed fork (written with Claude Code): rules offline update, when Plumed
// cannot reach GitHub but the browser can: the offline update window, on its
// rules row (files checked like an online update).
export const RulesOfflineActions = ({ onInstalled, withBugReport }: RulesOfflineActionsProps) => (
    <OfflineUpdateActions
        request={{ focus: 'rules', onRulesInstalled: onInstalled }}
        withBugReport={withBugReport}
        data-testid="rules-offline"
    />
);

interface RulesFailureProps {
    title: string;
    detail?: string;
    onInstalled?: () => void;
    'data-testid'?: string;
}

/** A failed rules check or download: the error, then the offline update and bug report buttons. */
export const RulesFailure = ({ title, detail, onInstalled, 'data-testid': testId }: RulesFailureProps) => (
    <div className="flex flex-col gap-2" data-testid={testId}>
        <ErrorLines title={title} detail={detail} />
        <RulesOfflineActions onInstalled={onInstalled} />
    </div>
);
