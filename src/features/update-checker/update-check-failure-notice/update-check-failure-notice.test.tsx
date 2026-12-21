// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { UpdateCheckFailureBody } from './update-check-failure-notice';

// Plumed fork (written with Claude Code): a failed automatic update check
// (offline computer, blocked network) shows one sentence, not one red line
// per source; the details wait behind "More info".

const update = vi.fn();
vi.mock('react-toastify', () => ({ toast: { update: (...args: unknown[]) => update(...args) } }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));
vi.mock('@/features/bug-report/report-bug-button/report-bug-button', () => ({ ReportBugButton: () => null }));

const sources = 'GitHub: error sending request; models.plumed.fr: dns error';

afterEach(() => {
    cleanup();
    update.mockClear();
});

describe('UpdateCheckFailureBody', () => {
    it('says in one sentence that every check failed, without the errors', () => {
        render(<UpdateCheckFailureBody failure={{ app: sources, rules: sources }} />);
        expect(screen.getByText('The update checks all failed.')).toBeTruthy();
        expect(screen.queryByRole('alert')).toBeNull();
        expect(screen.queryByText('models.plumed.fr: dns error')).toBeNull();
    });

    it('names the one check that failed', () => {
        render(<UpdateCheckFailureBody failure={{ app: null, rules: sources }} />);
        expect(screen.getByText('Could not check for rules updates.')).toBeTruthy();
        cleanup();
        render(<UpdateCheckFailureBody failure={{ app: sources, rules: null }} />);
        expect(screen.getByText('Could not check for Plumed updates.')).toBeTruthy();
    });

    it('shows each source and the offline update on "More info", and stays open', () => {
        render(<UpdateCheckFailureBody failure={{ app: sources, rules: sources }} />);
        fireEvent.click(screen.getByTestId('update-check-more'));
        expect(screen.getAllByRole('alert')).toHaveLength(2);
        expect(screen.getAllByText('models.plumed.fr: dns error')).toHaveLength(2);
        expect(screen.getByTestId('update-check-offline-install')).toBeTruthy();
        expect(screen.queryByTestId('update-check-more')).toBeNull();
        expect(update).toHaveBeenCalledWith('update-check-failed', { autoClose: false });
    });
});
