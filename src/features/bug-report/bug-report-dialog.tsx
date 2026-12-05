import { Bug, CheckCircle2, Copy, Loader2, Mail, TriangleAlert, XCircle } from 'lucide-react';
import { toast } from 'react-toastify';
import { useTranslation } from '@/i18n';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/dialog';
import { Page } from '@/components/page';
import { Textarea } from '@/components/textarea';
import { Typography } from '@/components/typography';
import { useCopyFeedback } from '@/components/hooks/use-copy-feedback';
import { useGetVersion } from '@/features/layout/hooks/use-get-version';
import { PLUMED_BUG_EMAIL } from '@/utils/plumed-links';
import { Connection, newIssueUrl } from './bug-report.helpers';
import { useBugReport } from './hooks/use-bug-report';

// Plumed fork (written with Claude Code): the sidebar's "Report a bug" opens
// this dialog instead of GitHub directly. It shows the debug information
// (`get_bug_report`: version, system, main settings, connection tests) as
// TOML to include in the report, then offers a prefilled GitHub issue or the
// bug report email address.

interface BugReportDialogProps {
    open: boolean;
    onOpenChange: (open: boolean) => void;
}

const ConnectionLine = ({ connection }: { connection: Connection }) => {
    const { t } = useTranslation();
    return (
        <li className="flex items-center gap-2 text-sm">
            {connection.ok ? (
                <CheckCircle2 className="w-4 h-4 text-emerald-400 flex-shrink-0" aria-hidden />
            ) : (
                <XCircle className="w-4 h-4 text-red-400 flex-shrink-0" aria-hidden />
            )}
            <span className="font-medium">{connection.host}</span>
            <span>
                {connection.ok ? t('reachable') : t('probably blocked ({{error}})', { error: connection.error ?? '' })}
            </span>
            {connection.via_winhttp && <span>{t('(through the Windows proxy login)')}</span>}
        </li>
    );
};

export const BugReportDialog = ({ open, onOpenChange }: BugReportDialogProps) => {
    const { t } = useTranslation();
    const version = useGetVersion();
    const { report, failed } = useBugReport(open);
    const toml = report?.toml ?? '';
    const debugCopy = useCopyFeedback(toml);
    const emailCopy = useCopyFeedback(PLUMED_BUG_EMAIL);
    const loading = report == null && !failed;

    const copyEmail = async () => {
        await emailCopy.handleCopy();
        toast.info(
            t('Email address {{email}} copied. Paste the debug information in your email too.', {
                email: PLUMED_BUG_EMAIL,
            })
        );
    };

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent className="max-w-2xl" data-testid="bug-report">
                <DialogHeader className="space-y-3">
                    <div className="flex items-center gap-3">
                        <div className="w-8 h-8 bg-red-500/15 rounded-full flex items-center justify-center flex-shrink-0">
                            <Bug className="w-4 h-4 text-red-400" />
                        </div>
                        <DialogTitle>{t('Report a bug')}</DialogTitle>
                    </div>
                    <DialogDescription>
                        {t(
                            'Please include the debug information below in your report: it helps find the problem. It contains no dictation, audio or personal data.'
                        )}
                    </DialogDescription>
                </DialogHeader>

                <div
                    className="flex gap-2 rounded-md border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-sm text-amber-500"
                    role="note"
                    data-testid="bug-report-no-patient-data"
                >
                    <TriangleAlert className="w-4 h-4 shrink-0 mt-0.5" aria-hidden />
                    <span>
                        <strong>{t('Never include patient data.')}</strong>{' '}
                        {t(
                            'No patient names, birth dates or dictated text, even in a screenshot: GitHub issues are public and email is not secure for health data.'
                        )}
                    </span>
                </div>

                {loading && (
                    <Typography.Paragraph className="flex items-center gap-2">
                        <Loader2 className="w-4 h-4 animate-spin" />
                        {t('Testing the connections to GitHub, Hugging Face and the Plumed servers...')}
                    </Typography.Paragraph>
                )}
                {failed && (
                    <Typography.Paragraph>{t('The debug information could not be gathered.')}</Typography.Paragraph>
                )}
                {report != null && (
                    <>
                        <ul className="space-y-1" aria-label={t('Connections')}>
                            {report.connections.map((c) => (
                                <ConnectionLine key={c.host} connection={c} />
                            ))}
                        </ul>
                        <div className="space-y-2">
                            <Textarea
                                readOnly
                                value={toml}
                                rows={10}
                                className="font-mono text-xs"
                                aria-label={t('Debug information')}
                                data-testid="bug-report-debug"
                            />
                            <Page.SecondaryButton onClick={() => void debugCopy.handleCopy()}>
                                <Copy className="w-4 h-4 mr-2" />
                                {debugCopy.copied ? t('Copied') : t('Copy')}
                            </Page.SecondaryButton>
                        </div>
                    </>
                )}

                <DialogFooter>
                    <Page.SecondaryButton onClick={() => void copyEmail()} data-testid="bug-report-email">
                        <Mail className="w-4 h-4 mr-2" />
                        {emailCopy.copied ? t('Copied') : t('Email: {{email}}', { email: PLUMED_BUG_EMAIL })}
                    </Page.SecondaryButton>
                    {loading ? (
                        <Page.PrimaryButton disabled>
                            <Loader2 className="h-4 w-4 animate-spin mr-2" />
                            {t('Open a GitHub issue')}
                        </Page.PrimaryButton>
                    ) : (
                        <Page.PrimaryButton asChild data-testid="bug-report-github">
                            <a href={newIssueUrl(version, toml)} target="_blank" rel="noopener noreferrer">
                                {t('Open a GitHub issue')}
                            </a>
                        </Page.PrimaryButton>
                    )}
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
};
