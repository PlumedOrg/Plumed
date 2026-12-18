// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): the bug report dialog always
// warns against patient data, waits for the connection tests before offering
// the GitHub issue, shows each connection's result and prefills the issue
// with the version and the debug information.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { toast } from 'react-toastify';
import { PLUMED_BUG_EMAIL } from '@/utils/plumed-links';
import { BugReport } from './bug-report.helpers';
import { BugReportDialog } from './bug-report-dialog';

const copied: string[] = [];

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: () => Promise.resolve('1.17.0') }));
vi.mock('react-toastify', () => ({ toast: { info: vi.fn() } }));
vi.mock('@/components/lib/log', () => ({ logError: vi.fn(), logWarn: vi.fn() }));
vi.mock('@/components/hooks/use-copy-feedback', () => ({
    useCopyFeedback: (text: string) => ({
        copied: false,
        handleCopy: () => {
            copied.push(text);
            return Promise.resolve();
        },
    }),
}));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, string>) =>
            key.replace(/{{(\w+)}}/g, (_, name: string) => options?.[name] ?? ''),
        i18n: { language: 'en' },
    }),
}));

const REPORT: BugReport = {
    toml: '[plumed]\nversion = "1.17.0"\n',
    connections: [
        { host: 'github.com', ok: true, millis: 120, error: null, via_winhttp: false },
        { host: 'huggingface.co', ok: false, millis: 10000, error: 'timeout', via_winhttp: false },
        { host: 'turn.plumed.fr', ok: true, millis: 300, error: null, via_winhttp: true },
    ],
};

const githubLink = () => screen.getByTestId('bug-report-github') as HTMLAnchorElement;

afterEach(() => {
    cleanup();
    vi.clearAllMocks();
    copied.length = 0;
});

describe('BugReportDialog', () => {
    it('warns against patient data and offers no GitHub issue while the connections are tested', () => {
        vi.mocked(invoke).mockReturnValue(new Promise(() => {}));
        render(<BugReportDialog open onOpenChange={() => {}} />);
        expect(screen.getByTestId('bug-report-no-patient-data').textContent).toContain('Never include patient data.');
        expect(screen.getByText(/Testing the connections/)).toBeTruthy();
        expect(screen.queryByTestId('bug-report-github')).toBeNull();
        expect(screen.getByRole('button', { name: /Open a GitHub issue/ }).hasAttribute('disabled')).toBe(true);
    });

    it('shows each connection result and prefills the issue with the version and the debug information', async () => {
        vi.mocked(invoke).mockResolvedValue(REPORT);
        render(<BugReportDialog open onOpenChange={() => {}} />);

        const connections = await screen.findByRole('list', { name: 'Connections' });
        const lines = Array.from(connections.querySelectorAll('li')).map((li) => li.textContent);
        expect(lines).toEqual([
            'github.comreachable',
            'huggingface.coprobably blocked (timeout)',
            'turn.plumed.frreachable(through the Windows proxy login)',
        ]);
        expect((screen.getByTestId('bug-report-debug') as HTMLTextAreaElement).value).toBe(REPORT.toml);
        expect(invoke).toHaveBeenCalledWith('get_bug_report');

        await waitFor(() => expect(new URL(githubLink().href).searchParams.get('version')).toBe('1.17.0'));
        const params = new URL(githubLink().href).searchParams;
        expect(params.get('template')).toBe('bug_report.yml');
        expect(params.get('debug')).toBe(REPORT.toml);
        expect(githubLink().target).toBe('_blank');
    });

    it('still offers the issue and the email when the debug information cannot be gathered', async () => {
        vi.mocked(invoke).mockRejectedValue(new Error('boom'));
        render(<BugReportDialog open onOpenChange={() => {}} />);
        expect(await screen.findByText('The debug information could not be gathered.')).toBeTruthy();
        expect(screen.queryByRole('list', { name: 'Connections' })).toBeNull();
        expect(githubLink()).toBeTruthy();
    });

    it('copies the bug report address and says to paste the debug information too', async () => {
        vi.mocked(invoke).mockResolvedValue(REPORT);
        render(<BugReportDialog open onOpenChange={() => {}} />);
        fireEvent.click(screen.getByTestId('bug-report-email'));
        await waitFor(() => expect(toast.info).toHaveBeenCalled());
        expect(copied).toEqual([PLUMED_BUG_EMAIL]);
        expect(vi.mocked(toast.info).mock.calls[0][0]).toContain(PLUMED_BUG_EMAIL);
    });

    it('gathers nothing while closed', () => {
        render(<BugReportDialog open={false} onOpenChange={() => {}} />);
        expect(invoke).not.toHaveBeenCalled();
    });
});
