// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ReactNode } from 'react';
import { cleanup, render, screen } from '@testing-library/react';

vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock('react-i18next', () => ({ Trans: ({ i18nKey }: { i18nKey: string }) => <>{i18nKey}</> }));
vi.mock('@/components/external-link', () => ({
    ExternalLink: ({ children }: { children: ReactNode }) => <a>{children}</a>,
}));
vi.mock('@/components/settings-ui', () => ({
    SettingsUI: {
        Section: ({ children }: { children: ReactNode }) => <section>{children}</section>,
        Separator: () => <hr />,
    },
}));
vi.mock('./cli-command-row/cli-command-row', () => ({
    CliCommandRow: ({ command }: { command: string }) => <code>{command}</code>,
}));

import { CliCommandsPanel } from './cli-commands-panel';

afterEach(cleanup);

describe('CliCommandsPanel', () => {
    it('explains how to adapt every command to an AppImage', () => {
        render(<CliCommandsPanel />);

        expect(screen.getByText(/replace `plumed` with the full path to your AppImage/)).toBeTruthy();
        expect(screen.getByText(/\/home\/alice\/Downloads\/Plumed_amd64\.AppImage --transcription/)).toBeTruthy();
    });
});
