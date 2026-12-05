import clsx from 'clsx';
import { Home, Settings, Info, Bug, SpellCheck, GraduationCap, Users, type LucideIcon } from 'lucide-react';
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
import { OfflineAppUpdateDialog } from '@/features/update-checker/offline-app-update-dialog/offline-app-update-dialog';
import { Separator } from '@/components/separator';
import { useTranslation } from '@/i18n';
import appIcon from '@/assets/app-icon.png';
import { ExternalLink } from '@/components/external-link';
import { AUTHOR_URL, INTERHOP_URL } from '@/utils/plumed-links';
import { BugReportDialog } from '@/features/bug-report/bug-report-dialog';
import { openBugReport, setBugReportOpen, useBugReportOpen } from '@/features/bug-report/bug-report-store';
import { useTutorialProgress } from '@/features/tutorial/tutorial-progress';
import { useMeetingRunning } from '@/features/meeting/hooks/use-meeting-running';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/tooltip';

// Plumed fork: every page is a direct entry. The Tutorial goes first, and
// leaves the sidebar once finished (Settings > General brings it back).
// Corrections and Settings sit at the bottom, above "Report a bug".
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

const PageItems = ({ items }: { items: PageItem[] }) => {
    const { pathname } = useLocation();
    const { t } = useTranslation();
    const tutorialProgress = useTutorialProgress();
    const meetingRunning = useMeetingRunning();
    return (
        <SidebarMenu>
            {items.map((item) => {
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
        </SidebarMenu>
    );
};

/** The author and InterHop lines under the logo. */
const HEADER_LINK_CLASS = 'text-xs font-medium text-violet-300 underline underline-offset-2 hover:text-violet-200';

export const AppSidebar = () => {
    const version = useGetVersion();
    const { isChecking, checkNow, medicalOffer, closeMedicalOffer } = useCheckAppUpdateNow({ alsoMedicalData: true });
    const offer = useAppUpdateOffer();
    const bugReportOpen = useBugReportOpen();
    const { t } = useTranslation();
    const tutorialProgress = useTutorialProgress();

    return (
        <Sidebar className="bg-background border-border border-r overflow-hidden w-[15.5rem]">
            <SidebarHeader className="flex flex-col items-center justify-center gap-1 bg-background border-b border-border">
                <img src={appIcon} alt="logo" className="w-16 h-16" />
                <ExternalLink
                    href={AUTHOR_URL}
                    withIcon={false}
                    className={HEADER_LINK_CLASS}
                    data-testid="author-link"
                >
                    {t('by Olivier Cornelis')}
                </ExternalLink>
                <ExternalLink href={INTERHOP_URL} withIcon={false} className={clsx('-mt-1', HEADER_LINK_CLASS)}>
                    {t('at InterHop.org')}
                </ExternalLink>
            </SidebarHeader>
            <SidebarContent className="bg-background">
                <SidebarGroup>
                    <PageItems items={getTopItems(t, tutorialProgress.completed === false)} />
                </SidebarGroup>
            </SidebarContent>
            <SidebarFooter className="bg-background ">
                <PageItems items={getBottomItems(t)} />
                <button
                    type="button"
                    onClick={openBugReport}
                    className="text-muted-foreground text-xs hover:text-foreground transition-colors flex items-center gap-2 px-2 cursor-pointer"
                    data-testid="report-bug"
                >
                    <Bug className="w-4 h-4" />
                    <span>{t('Report a bug')}</span>
                </button>
                <BugReportDialog open={bugReportOpen} onOpenChange={setBugReportOpen} />
                <Link
                    to="/settings"
                    hash="about"
                    className="text-muted-foreground hover:text-foreground text-xs transition-colors flex items-center gap-2 px-2"
                    data-testid="about-tab"
                >
                    <Info className="w-4 h-4" />
                    <span>{t('About')}</span>
                </Link>
                <Separator />
                <div className="flex flex-wrap items-center gap-x-2 justify-center">
                    <UpdateChecker />
                    <button
                        type="button"
                        onClick={() => void checkNow()}
                        disabled={isChecking}
                        title={t('Check for updates')}
                        className="text-xs text-muted-foreground hover:text-foreground transition-colors cursor-pointer disabled:opacity-50"
                        data-testid="sidebar-version"
                    >
                        {/* Example: "1.4.0 → 1.5.0-beta.1" while that update is offered. */}
                        {offer !== null && offer.version !== version ? `${version} → ${offer.version}` : version}
                    </button>
                </div>
            </SidebarFooter>
            <MedicalDataUpdateDialog offer={medicalOffer} onClose={closeMedicalOffer} />
            <AppUpdateDialog />
            <OfflineAppUpdateDialog />
        </Sidebar>
    );
};
