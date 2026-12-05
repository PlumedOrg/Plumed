import { Bug } from 'lucide-react';
import { Button } from '@/components/button';
import { useTranslation } from '@/i18n';
import { openBugReport } from '../bug-report-store';

interface ReportBugButtonProps {
    'data-testid'?: string;
}

// Plumed fork (written with Claude Code): the way out of any failure message,
// opens the bug report dialog (GitHub issue or email).
export const ReportBugButton = ({ 'data-testid': testId = 'report-bug' }: ReportBugButtonProps) => {
    const { t } = useTranslation();

    return (
        <Button variant="secondary" size="sm" onClick={openBugReport} data-testid={testId}>
            <Bug />
            {t('Report a bug')}
        </Button>
    );
};
