import { ErrorLines } from '@/components/error-lines';
import { ReportBugButton } from '@/features/bug-report/report-bug-button/report-bug-button';
import { useTranslation } from '@/i18n';

interface InstallFailureProps {
    detail: string;
}

// Plumed fork (written with Claude Code): picked rules files were refused,
// the last resort is a bug report.
export const InstallFailure = ({ detail }: InstallFailureProps) => {
    const { t } = useTranslation();

    return (
        <div className="flex flex-col gap-2" data-testid="rules-install-failed">
            <ErrorLines title={t('Nothing was installed.')} detail={detail} />
            <div>
                <ReportBugButton />
            </div>
        </div>
    );
};
