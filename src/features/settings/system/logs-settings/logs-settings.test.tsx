// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';

// Plumed fork (written with Claude Code): Settings > Logs with the real polling
// hook fed by a mocked `read_log`: lines show colored, filters work, and the
// log box keeps a height that follows the window (it once stopped short of
// the bottom with a fixed 28rem height).

const LOG = [
    '[2026-12-09][18:12:35][INFO][murmure_lib::audio::pipeline] dictation done',
    '[2026-12-09][18:12:36][WARN][murmure_lib::remote_mic::session] Remote mic: backup relay',
    '[2026-12-09][18:12:37][ERROR][reqwest] connection refused',
    '',
].join('\n');

const invoke = vi.fn((command: string, ..._args: unknown[]): Promise<unknown> => {
    if (command === 'read_log') {
        return Promise.resolve({ text: LOG, next_offset: LOG.length, reset: false });
    }
    return Promise.resolve();
});

vi.mock('@tauri-apps/api/core', () => ({
    invoke: (command: string, ...args: unknown[]) => invoke(command, ...args),
}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ save: () => Promise.resolve(null) }));
vi.mock('@/features/log-level-warning/log-level-warning', () => ({ LogLevelWarning: () => null }));
vi.mock('@/utils/log-folder', () => ({ revealLogFolder: () => Promise.resolve() }));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, vars?: Record<string, unknown>) =>
            key.replace(/\{\{(\w+)\}\}/g, (_match, name: string) => String(vars?.[name] ?? '')),
    }),
}));

const { LogsSettings } = await import('./logs-settings');

afterEach(() => {
    cleanup();
    invoke.mockClear();
});

const logBox = () => screen.getByRole('log');

describe('LogsSettings', () => {
    it('shows the lines read from the log file', async () => {
        render(<LogsSettings />);
        await waitFor(() => expect(screen.getByText('3 of 3 lines shown')).toBeTruthy());
        expect(invoke).toHaveBeenCalledWith('read_log', { offset: null });
        const box = logBox();
        expect(within(box).getByText('dictation done')).toBeTruthy();
        // Our crate's prefix is left out of the target, the level is colored.
        expect(within(box).getByText('remote_mic::session')).toBeTruthy();
        expect(within(box).getByText('ERROR', { selector: 'span' }).className).toContain('text-red-400');
    });

    it('keeps the log box as tall as the window allows', () => {
        render(<LogsSettings />);
        const classes = logBox().className.split(' ');
        expect(classes).toContain('h-[calc(100vh-24rem)]');
        expect(classes).toContain('overflow-auto');
        expect(classes.some((name) => /^h-\[\d+rem\]$/.test(name))).toBe(false);
    });

    it('filters by level and by text', async () => {
        render(<LogsSettings />);
        await waitFor(() => expect(screen.getByText('3 of 3 lines shown')).toBeTruthy());

        fireEvent.click(screen.getByRole('button', { name: 'INFO' }));
        expect(screen.getByRole('button', { name: 'INFO' }).getAttribute('aria-pressed')).toBe('false');
        expect(screen.getByText('2 of 3 lines shown')).toBeTruthy();
        expect(within(logBox()).queryByText('dictation done')).toBeNull();

        fireEvent.change(screen.getByLabelText('Filter the lines'), { target: { value: 'reqwest' } });
        expect(screen.getByText('1 of 3 lines shown')).toBeTruthy();
        expect(within(logBox()).getByText('connection refused')).toBeTruthy();
    });

    it('clears the log only after the confirmation', async () => {
        render(<LogsSettings />);
        await waitFor(() => expect(screen.getByText('3 of 3 lines shown')).toBeTruthy());

        fireEvent.click(screen.getByRole('button', { name: 'Clear' }));
        expect(invoke).not.toHaveBeenCalledWith('clear_log');
        const dialog = await screen.findByRole('dialog');
        fireEvent.click(within(dialog).getByRole('button', { name: 'Clear' }));
        await waitFor(() => expect(invoke).toHaveBeenCalledWith('clear_log'));
        await waitFor(() => expect(screen.getByText('No log lines.')).toBeTruthy());
    });

    it('shows a read error', async () => {
        invoke.mockImplementationOnce(() => Promise.reject(new Error('permission denied')));
        render(<LogsSettings />);
        await waitFor(() =>
            expect(screen.getByText('Could not read the log: Error: permission denied')).toBeTruthy()
        );
    });
});
