import clsx from 'clsx';
import { Home, Settings, Info, Bug, SpellCheck, GraduationCap, Users, RefreshCw, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import { Link, useLocation } from '@tanstack/react-router';
import {
    Sidebar,
    SidebarHeader,
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarMenu,
    SidebarMenuItem,
    SidebarMenuButton,
} from '../../../components/sidebar';
import { useGetVersion } from '../hooks/use-get-version';
import { useCheckAppUpdateNow } from '@/features/update-checker/hooks/use-check-app-update-now';
import { MedicalDataUpdateDialog } from '@/features/medical-data/medical-data-update-dialog/medical-data-update-dialog';
import { useAppUpdateOffer } from '@/features/update-checker/hooks/use-app-update-offer';
import { UpdateChecker } from '../../update-checker/update-checker';
import { AppUpdateDialog } from '@/features/update-checker/app-update-dialog/app-update-dialog';
import { OfflineUpdateDialog } from '@/features/offline-update/offline-update-dialog';
import { Separator } from '@/components/separator';
import { useTranslation } from '@/i18n';
import appIcon from '@/assets/app-icon.png';
import { ExternalLink } from '@/components/external-link';
import { AUTHOR_URL, INTERHOP_URL } from '@/utils/plumed-links';
import { BugReportDialog } from '@/features/bug-report/bug-report-dialog';
import { openBugReport, setBugReportOpen, useBugReportOpen } from '@/features/bug-report/bug-report-store';
import { useTutorialProgress } from '@/features/tutorial/tutorial-progress';
import { useMeetingRunning } from '@/features/meeting/hooks/use-meeting-running';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { useAdminIcon } from '@/features/admin-policy/hooks/use-admin-icon';
import { hidesRoute } from '@/features/admin-policy/admin-policy.helpers';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/tooltip';

// Plumed fork: every page is a direct entry. The Tutorial goes first, and
// leaves the sidebar once finished (Settings > General brings it back).
// Corrections, Settings, "Report a bug" and About sit at the bottom, as
// entries of one menu, above the version (click: check for updates).
interface PageItem {
    name: string;
    url: string;
    icon: LucideIcon;
    dataTestId: string;
    experimental?: boolean;
}

/** Pages using the model and the microphone, locked while a meeting runs. */
const LOCKED_DURING_MEETING = new Set(['/', '/tutorial']);

const getTopItems = (t: (key: string) => string, showTutorial: boolean): PageItem[] => [
    ...(showTutorial
        ? [{ name: t('Tutorial'), url: '/tutorial', icon: GraduationCap, dataTestId: 'tutorial-tab' }]
        : []),
    { name: t('Home'), url: '/', icon: Home, dataTestId: 'home-tab' },
    { name: t('Meeting'), url: '/meeting', icon: Users, dataTestId: 'meeting-tab', experimental: true },
];

const getBottomItems = (t: (key: string) => string): PageItem[] => [
    { name: t('Corrections'), url: '/corrections', icon: SpellCheck, dataTestId: 'corrections-tab' },
    { name: t('Settings'), url: '/settings', icon: Settings, dataTestId: 'settings-tab' },
];

const PageItems = ({ items, children }: { items: PageItem[]; children?: ReactNode }) => {
    const { pathname } = useLocation();
    const { t } = useTranslation();
    const tutorialProgress = useTutorialProgress();
    const meetingRunning = useMeetingRunning();
    const policy = useAdminPolicy();
    return (
        <SidebarMenu>
            {items.filter((item) => !hidesRoute(policy, item.url)).map((item) => {
                const locked = meetingRunning && LOCKED_DURING_MEETING.has(item.url);
                const button = (
                    <SidebarMenuButton
                        asChild
                        isActive={pathname === item.url}
                        data-testid={item.dataTestId}
                        aria-disabled={locked}
                        className={clsx(locked && 'opacity-50 cursor-not-allowed')}
                    >
                        <Link to={item.url} disabled={locked} onClick={(e) => locked && e.preventDefault()}>
                            <item.icon />
                            <span>{item.name}</span>
                            {item.url === '/tutorial' && (
                                <span
                                    className={`ml-auto rounded-full px-2 py-0.5 font-mono text-xs font-semibold tabular-nums ${tutorialProgress.done === tutorialProgress.total ? 'bg-emerald-500/20 text-emerald-400' : 'bg-violet-500/20 text-violet-300'}`}
                                    data-testid="sidebar-tutorial-count"
                                >
                                    {tutorialProgress.done}/{tutorialProgress.total}
                                </span>
                            )}
                            {item.experimental === true && (
                                <span className="ml-auto text-[10px] font-normal text-yellow-400">
                                    {t('Experimental')}
                                </span>
                            )}
                        </Link>
                    </SidebarMenuButton>
                );
                return (
                    <SidebarMenuItem key={item.url}>
                        {locked ? (
                            <Tooltip>
                                <TooltipTrigger asChild>
                                    <span className="block">{button}</span>
                                </TooltipTrigger>
                                <TooltipContent side="right">
                                    {t('Stop the meeting to use Dicter or the Tutorial again')}
                                </TooltipContent>
                            </Tooltip>
                        ) : (
                            button
                        )}
                    </SidebarMenuItem>
                );
            })}
            {children}
        </SidebarMenu>
    );
};

/** The author and InterHop lines under the logo, not underlined (ExternalLink underlines by default). */
const HEADER_LINK_CLASS = 'text-xs font-medium text-violet-300 no-underline hover:text-violet-200';

export const AppSidebar = () => {
    const version = useGetVersion();
    const { isChecking, checkNow, medicalOffer, closeMedicalOffer } = useCheckAppUpdateNow({ alsoMedicalData: true });
    const offer = useAppUpdateOffer();
    const bugReportOpen = useBugReportOpen();
    const { t } = useTranslation();
    const tutorialProgress = useTutorialProgress();
    const policy = useAdminPolicy();
    const adminIcon = useAdminIcon();
    const institutionName = policy?.institution_name ?? null;

    return (
        <Sidebar className="bg-background border-border border-r overflow-hidden w-[15.5rem]">
            <SidebarHeader className="flex flex-col items-center justify-center gap-1 bg-background border-b border-border">
                {/* The administrator's icon is a data URL (SVG included): only ever an <img src>, never inline markup. */}
                <img src={adminIcon ?? appIcon} alt={institutionName ?? 'logo'} className="w-16 h-16 object-contain" />
                {institutionName != null && (
                    <span className="text-sm font-semibold text-center" data-testid="institution-name">
                        {institutionName}
                    </span>
                )}
                {/* `hide_author_mention` hides these two lines only: the About page and its credits
                    always stay, no policy key can hide them. */}
                {policy?.hide_author_mention !== true && (
                    <>
                        <ExternalLink
                            href={AUTHOR_URL}
                            withIcon={false}
                            className={HEADER_LINK_CLASS}
                            data-testid="author-link"
                        >
                            {t('by Olivier Cornelis')}
                        </ExternalLink>
                        <ExternalLink
                            href={INTERHOP_URL}
                            withIcon={false}
                            className={clsx('-mt-1', HEADER_LINK_CLASS)}
                            data-testid="interhop-link"
                        >
                            {t('at InterHop.org')}
                        </ExternalLink>
                    </>
                )}
            </SidebarHeader>
            <SidebarContent className="bg-background">
                <SidebarGroup>
                    <PageItems items={getTopItems(t, tutorialProgress.completed === false)} />
                </SidebarGroup>
            </SidebarContent>
            <SidebarFooter className="bg-background ">
                <PageItems items={getBottomItems(t)}>
                    <SidebarMenuItem>
                        <SidebarMenuButton onClick={openBugReport} data-testid="report-bug">
                            <Bug />
                            <span>{t('Report a bug')}</span>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                    <SidebarMenuItem>
                        <SidebarMenuButton asChild data-testid="about-tab">
                            <Link to="/settings" hash="about">
                                <Info />
                                <span>{t('About')}</span>
                            </Link>
                        </SidebarMenuButton>
                    </SidebarMenuItem>
                </PageItems>
                <BugReportDialog open={bugReportOpen} onOpenChange={setBugReportOpen} />
                <Separator />
                <div className="flex flex-wrap items-center gap-x-2 justify-center">
                    <UpdateChecker />
                    <button
                        type="button"
                        onClick={() => void checkNow()}
                        disabled={isChecking}
                        title={t('Check for updates')}
                        className="flex items-center gap-1.5 text-xs text-muted-foreground hover:text-sky-200 transition-colors cursor-pointer disabled:opacity-50"
                        data-testid="sidebar-version"
                    >
                        {/* Example: "Plumed 1.4.0 → 1.5.0-beta.1" while that update is offered. */}
                        <span>
                            {offer !== null && offer.version !== version
                                ? `Plumed ${version} → ${offer.version}`
                                : `Plumed ${version}`}
                        </span>
                        <RefreshCw className={clsx('size-3.5', isChecking && 'animate-spin')} aria-hidden="true" />
                    </button>
                </div>
            </SidebarFooter>
            <MedicalDataUpdateDialog offer={medicalOffer} onClose={closeMedicalOffer} />
            <AppUpdateDialog />
            <OfflineUpdateDialog />
        </Sidebar>
    );
};
