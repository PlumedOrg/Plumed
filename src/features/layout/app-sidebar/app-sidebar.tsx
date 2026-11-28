import { Home, Settings, Info, Bug, SpellCheck, GraduationCap, Users } from 'lucide-react';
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
import { useAppUpdateOffer } from '@/features/update-checker/hooks/use-app-update-offer';
import { UpdateChecker } from '../../update-checker/update-checker';
import { Separator } from '@/components/separator';
import { useTranslation } from '@/i18n';
import appIcon from '@/assets/app-icon.png';
import { ExternalLink } from '@/components/external-link';
import { AUTHOR_URL, PLUMED_NEW_ISSUE_URL } from '@/utils/plumed-links';
import { useTutorialProgress } from '@/features/tutorial/tutorial-progress';

// Plumed fork: every page is a direct entry. The Tutorial goes first while it is not finished.
const getTopLevelItems = (t: (key: string) => string, tutorialFirst: boolean) => {
    const tutorial = {
        name: t('Tutorial'),
        url: '/tutorial',
        icon: GraduationCap,
        dataTestId: 'tutorial-tab',
    };
    const items = [
        {
            name: t('Home'),
            url: '/',
            icon: Home,
            dataTestId: 'home-tab',
        },
        {
            name: t('Meeting'),
            url: '/meeting',
            icon: Users,
            dataTestId: 'meeting-tab',
            experimental: true,
        },
        {
            name: t('Corrections'),
            url: '/corrections',
            icon: SpellCheck,
            dataTestId: 'corrections-tab',
        },
        tutorial,
        {
            name: t('Settings'),
            url: '/settings',
            icon: Settings,
            dataTestId: 'settings-tab',
        },
    ];
    return tutorialFirst ? [tutorial, ...items.filter((item) => item !== tutorial)] : items;
};

export const AppSidebar = () => {
    const { pathname, hash } = useLocation();
    const version = useGetVersion();
    const { isChecking, checkNow } = useCheckAppUpdateNow();
    const offer = useAppUpdateOffer();
    const { t } = useTranslation();
    const tutorialProgress = useTutorialProgress();
    const topLevelItems = getTopLevelItems(t, tutorialProgress.completed === false);
    const isAboutActive = pathname === '/settings' && hash === 'about';

    return (
        <Sidebar className="bg-background border-border border-r overflow-hidden w-[15.5rem]">
            <SidebarHeader className="flex flex-col items-center justify-center gap-1 bg-background border-b border-border">
                <img src={appIcon} alt="logo" className="w-16 h-16" />
                <ExternalLink
                    href={AUTHOR_URL}
                    withIcon={false}
                    className="text-xs font-medium text-violet-400 no-underline hover:text-violet-300 hover:underline"
                    data-testid="author-link"
                >
                    {t('by Olivier Cornelis')}
                </ExternalLink>
            </SidebarHeader>
            <SidebarContent className="bg-background">
                <SidebarGroup>
                    <SidebarMenu>
                        {topLevelItems.map((item) => (
                            <SidebarMenuItem key={item.url}>
                                <SidebarMenuButton
                                    asChild
                                    isActive={pathname === item.url}
                                    data-testid={item.dataTestId}
                                >
                                    <Link to={item.url}>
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
                                        {'experimental' in item && (
                                            <span className="ml-auto text-[10px] font-normal text-yellow-400">
                                                {t('Experimental')}
                                            </span>
                                        )}
                                    </Link>
                                </SidebarMenuButton>
                            </SidebarMenuItem>
                        ))}
                    </SidebarMenu>
                </SidebarGroup>
            </SidebarContent>
            <SidebarFooter className="bg-background ">
                <a
                    href={PLUMED_NEW_ISSUE_URL}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="text-muted-foreground text-xs hover:text-foreground transition-colors flex items-center gap-2 px-2"
                >
                    <Bug className="w-4 h-4" />
                    <span>{t('Report a bug')}</span>
                </a>
                <Link
                    to="/settings"
                    hash="about"
                    className={`${isAboutActive ? 'text-sky-400' : 'text-muted-foreground hover:text-foreground'} text-xs transition-colors flex items-center gap-2 px-2`}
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
                        {offer !== null && offer !== version ? `${version} → ${offer}` : version}
                    </button>
                </div>
            </SidebarFooter>
        </Sidebar>
    );
};
