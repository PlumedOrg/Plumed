// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ReactNode } from 'react';
import { cleanup, render, screen } from '@testing-library/react';

vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, string>) =>
            key.replace(/\{\{(\w+)\}\}/g, (_, name: string) => options?.[name] ?? ''),
    }),
}));
vi.mock('@/components/hooks/use-linux-session-type', () => ({
    useLinuxDistroInfo: () => ({ os_name: 'Ubuntu', desktop_env: 'gnome' }),
}));
vi.mock('@/components/internal-link', () => ({
    InternalLink: ({ children }: { children: ReactNode }) => <a>{children}</a>,
}));

import { WaylandCliSetupDialog } from './wayland-cli-setup-dialog';

afterEach(cleanup);

describe('WaylandCliSetupDialog', () => {
    it('shows a static AppImage alternative with its own path to substitute', () => {
        render(<WaylandCliSetupDialog open onClose={() => {}} />);

        expect(screen.getByText('plumed --transcription')).toBeTruthy();
        expect(screen.getByText('/home/alice/Downloads/Plumed_amd64.AppImage --transcription')).toBeTruthy();
        expect(screen.getByText(/Replace this example with the full path to your own AppImage/)).toBeTruthy();
    });
});
