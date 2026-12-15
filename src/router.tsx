import { createRouter, createRoute, createRootRoute, Navigate } from '@tanstack/react-router';
import { Home } from './features/home/home';
import { Layout } from './features/layout/layout';
import { Corrections } from './features/corrections/corrections';
import { System } from './features/settings/system/system';
import { Tutorial } from './features/tutorial/tutorial';
import { MeetingPage } from './features/meeting/meeting';
import { AdminPolicyGate } from './features/admin-policy/admin-policy-gate';

const rootRoute = createRootRoute({
    component: () => (
        <AdminPolicyGate>
            <Layout />
        </AdminPolicyGate>
    ),
});

const indexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/',
    component: Home,
});

// Plumed: the shortcuts moved into a tab of the Settings page
const settingsShortcutsRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/settings/shortcuts',
    component: () => <Navigate to="/settings" hash="shortcuts" />,
});

const correctionsRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/corrections',
    component: Corrections,
});

// Plumed: the dictionary and the formatting rules moved into the Corrections page
const personalizeCustomDictionaryRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/personalize/custom-dictionary',
    component: () => <Navigate to="/corrections" hash="dictionary" />,
});

const personalizeFormattingRulesRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/personalize/formatting-rules',
    component: () => <Navigate to="/corrections" hash="formatting" />,
});

const settingsRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/settings',
    component: System,
});

// Plumed: the old System page path
const settingsSystemRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/settings/system',
    component: () => <Navigate to="/settings" />,
});

const personalizeIndexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/personalize',
    component: () => <Navigate to="/corrections" hash="dictionary" />,
});

// Plumed: PhoneMic became a popup of the Accueil and Réunion pages
const extensionsRemoteMicRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/extensions/remote-mic',
    component: () => <Navigate to="/" />,
});

const extensionsIndexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/extensions',
    component: () => <Navigate to="/" />,
});

// Plumed: import / export became the last tab of the Settings page
const settingsImportExportRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/settings/import-export',
    component: () => <Navigate to="/settings" hash="import-export" />,
});

const meetingRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/meeting',
    component: MeetingPage,
});

// Plumed: About became the last tab of the Settings page
const aboutRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/about',
    component: () => <Navigate to="/settings" hash="about" />,
});

const tutorialRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: '/tutorial',
    component: Tutorial,
});

const routeTree = rootRoute.addChildren([
    indexRoute,
    tutorialRoute,
    settingsRoute,
    settingsShortcutsRoute,
    settingsSystemRoute,
    settingsImportExportRoute,
    correctionsRoute,
    personalizeIndexRoute,
    personalizeCustomDictionaryRoute,
    personalizeFormattingRulesRoute,
    extensionsIndexRoute,
    extensionsRemoteMicRoute,
    meetingRoute,
    aboutRoute,
]);

export const router = createRouter({ routeTree });
