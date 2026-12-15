// @vitest-environment jsdom
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { ReactNode } from 'react';
import { SidebarProvider } from '@/components/sidebar';
import { AppSidebar } from './app-sidebar';
import type { AdminPolicy } from '@/features/admin-policy/admin-policy.helpers';

// Plumed fork (written with Claude Code): the sidebar footer shows
// "Plumed <version>" with a refresh icon, and a click checks for updates.

const checkNow = vi.fn(() => Promise.resolve());
const state = {
    isChecking: false,
    offer: null as { version: string } | null,
    policy: null as AdminPolicy | null,
    icon: null as string | null,
};

vi.mock('@tanstack/react-router', () => ({
    // Keeps the props SidebarMenuButton's asChild passes on (data-testid, class).
    Link: ({ children, to, disabled: _disabled, ...props }: { children: ReactNode; to: string; disabled?: boolean }) => (
        <a href={to} {...props}>
            {children}
        </a>
    ),
    useLocation: () => ({ pathname: '/' }),
}));
vi.mock('../hooks/use-get-version', () => ({ useGetVersion: () => '1.11.1' }));
vi.mock('@/features/update-checker/hooks/use-check-app-update-now', () => ({
    useCheckAppUpdateNow: () => ({
        isChecking: state.isChecking,
        checkNow,
        medicalOffer: null,
        closeMedicalOffer: vi.fn(),
    }),
}));
vi.mock('@/features/update-checker/hooks/use-app-update-offer', () => ({ useAppUpdateOffer: () => state.offer }));
vi.mock('@/features/tutorial/tutorial-progress', () => ({
    useTutorialProgress: () => ({ done: 3, total: 21, completed: false }),
}));
vi.mock('@/features/meeting/hooks/use-meeting-running', () => ({ useMeetingRunning: () => false }));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({ useAdminPolicy: () => state.policy }));
vi.mock('@/features/admin-policy/hooks/use-admin-icon', () => ({ useAdminIcon: () => state.icon }));
vi.mock('@/assets/app-icon.png', () => ({ default: 'app-icon.png' }));
vi.mock('@/features/bug-report/bug-report-store', () => ({
    openBugReport: vi.fn(),
    setBugReportOpen: vi.fn(),
    useBugReportOpen: () => false,
}));
// Dialogs and the update button have their own tests or need the backend.
vi.mock('@/features/bug-report/bug-report-dialog', () => ({ BugReportDialog: () => null }));
vi.mock('@/features/medical-data/medical-data-update-dialog/medical-data-update-dialog', () => ({
    MedicalDataUpdateDialog: () => null,
}));
vi.mock('@/features/update-checker/app-update-dialog/app-update-dialog', () => ({ AppUpdateDialog: () => null }));
vi.mock('@/features/offline-update/offline-update-dialog', () => ({ OfflineUpdateDialog: () => null }));
vi.mock('../../update-checker/update-checker', () => ({ UpdateChecker: () => null }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

beforeAll(() => {
    // jsdom has no matchMedia (the sidebar asks it whether the screen is small).
    window.matchMedia ??= (query: string) =>
        ({
            matches: false,
            media: query,
            addEventListener: () => {},
            removeEventListener: () => {},
        }) as unknown as MediaQueryList;
});

beforeEach(() => {
    checkNow.mockClear();
    state.isChecking = false;
    state.offer = null;
    state.policy = null;
    state.icon = null;
});

afterEach(cleanup);

const renderSidebar = () =>
    render(
        <SidebarProvider>
            <AppSidebar />
        </SidebarProvider>
    );

describe('AppSidebar version button', () => {
    it('names the app before the version and shows a refresh icon', () => {
        renderSidebar();
        const button = screen.getByTestId('sidebar-version');
        expect(button.textContent).toBe('Plumed 1.11.1');
        expect(button.getAttribute('title')).toBe('Check for updates');
        expect(button.querySelector('svg.lucide-refresh-cw')).not.toBeNull();
    });

    it('checks for updates when clicked', () => {
        renderSidebar();
        fireEvent.click(screen.getByTestId('sidebar-version'));
        expect(checkNow).toHaveBeenCalledTimes(1);
    });

    it('spins and is disabled while checking', () => {
        state.isChecking = true;
        renderSidebar();
        const button = screen.getByTestId('sidebar-version') as HTMLButtonElement;
        expect(button.disabled).toBe(true);
        expect(button.querySelector('svg')?.getAttribute('class')).toContain('animate-spin');
    });

    it('shows the offered version next to the running one', () => {
        state.offer = { version: '1.12.0' };
        renderSidebar();
        expect(screen.getByTestId('sidebar-version').textContent).toBe('Plumed 1.11.1 → 1.12.0');
    });

    it('lists the bottom entries in one menu', () => {
        renderSidebar();
        for (const id of ['corrections-tab', 'settings-tab', 'report-bug', 'about-tab']) {
            expect(screen.getByTestId(id)).toBeTruthy();
        }
    });
});

describe('AppSidebar header', () => {
    it('does not underline the author and InterHop lines', () => {
        renderSidebar();
        for (const link of [screen.getByTestId('author-link'), screen.getByText('at InterHop.org')]) {
            const classes = link.className.split(' ');
            expect(classes).toContain('no-underline');
            expect(classes).not.toContain('underline');
        }
    });
});

describe('AppSidebar administrator policy', () => {
    const policy = (hidden: AdminPolicy['hidden_pages']): AdminPolicy => ({
        app_update_channel: null,
        allow_telemetry: true,
        allow_phone_mic: true,
        allow_local_api: true,
        allow_medical_data_updates: true,
        allow_cli_import: true,
        allow_speechmike: true,
        hidden_pages: hidden,
        hidden_settings_tabs: [],
        health_endpoint: false,
        phone_mic_relay: null,
        update_mirror: null,
        model_folder: null,
        allow_non_plumed_models: false,
        rules_folder: null,
        institution_name: null,
        icon: null,
        primary_color: null,
        hide_author_mention: false,
    });

    it('shows every page when no policy hides one', () => {
        state.policy = policy([]);
        renderSidebar();
        for (const id of ['tutorial-tab', 'home-tab', 'meeting-tab', 'corrections-tab', 'settings-tab']) {
            expect(screen.queryByTestId(id)).not.toBeNull();
        }
    });

    it('leaves out the pages the policy hides', () => {
        state.policy = policy(['tutorial', 'meeting', 'corrections']);
        renderSidebar();
        for (const id of ['tutorial-tab', 'meeting-tab', 'corrections-tab']) {
            expect(screen.queryByTestId(id)).toBeNull();
        }
        expect(screen.queryByTestId('home-tab')).not.toBeNull();
        expect(screen.queryByTestId('settings-tab')).not.toBeNull();
    });

    it('shows the author lines and the Plumed logo by default', () => {
        state.policy = policy([]);
        renderSidebar();
        expect(screen.queryByTestId('author-link')).not.toBeNull();
        expect(screen.queryByTestId('interhop-link')).not.toBeNull();
        expect(screen.queryByTestId('institution-name')).toBeNull();
        expect(screen.getByAltText('logo').getAttribute('src')).toBe('app-icon.png');
    });

    it('shows the institution name and its icon', () => {
        state.policy = { ...policy([]), institution_name: 'CH Vauclaire', icon: '/etc/plumed/logo.svg' };
        state.icon = 'data:image/svg+xml;base64,PHN2Zy8+';
        renderSidebar();
        expect(screen.getByTestId('institution-name').textContent).toBe('CH Vauclaire');
        expect(screen.getByAltText('CH Vauclaire').getAttribute('src')).toBe('data:image/svg+xml;base64,PHN2Zy8+');
    });

    it('hides only the author lines with hide_author_mention', () => {
        state.policy = { ...policy([]), hide_author_mention: true };
        renderSidebar();
        expect(screen.queryByTestId('author-link')).toBeNull();
        expect(screen.queryByTestId('interhop-link')).toBeNull();
        expect(screen.queryByTestId('about-tab')).not.toBeNull();
    });
});
