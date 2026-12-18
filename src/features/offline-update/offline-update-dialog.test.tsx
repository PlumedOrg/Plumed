// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): the offline update window shows
// the models row only after a failed model download, always the rules and app
// rows, highlights the row it was opened on and closes with Close.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { closeOfflineUpdate, openOfflineUpdate } from './offline-update-store';
import { OfflineUpdateDialog } from './offline-update-dialog';

vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key, i18n: { language: 'en' } }) }));
vi.mock('@/features/bug-report/report-bug-button/report-bug-button', () => ({ ReportBugButton: () => null }));
vi.mock('@/features/model/model-offline-row/model-offline-row', () => ({
    ModelOfflineRow: ({ models, focused }: { models: { variants: string[] }; focused: boolean }) => (
        <div data-testid="row-models" data-focused={focused}>
            {models.variants.join(',')}
        </div>
    ),
}));
vi.mock('@/features/medical-data/rules-offline-row/rules-offline-row', () => ({
    RulesOfflineRow: ({ focused }: { focused: boolean }) => <div data-testid="row-rules" data-focused={focused} />,
}));
vi.mock('@/features/update-checker/app-offline-row/app-offline-row', () => ({
    AppOfflineRow: ({ focused }: { focused: boolean }) => <div data-testid="row-app" data-focused={focused} />,
}));

const focused = (testId: string) => screen.getByTestId(testId).getAttribute('data-focused');

afterEach(() => {
    act(() => closeOfflineUpdate());
    cleanup();
});

describe('OfflineUpdateDialog', () => {
    it('is closed until a request opens it', () => {
        render(<OfflineUpdateDialog />);
        expect(screen.queryByTestId('offline-update-dialog')).toBeNull();
    });

    it('shows the rules and app rows without a failed model download, focused on the one asked', () => {
        render(<OfflineUpdateDialog />);
        act(() => openOfflineUpdate({ focus: 'app' }));
        expect(screen.queryByTestId('row-models')).toBeNull();
        expect(focused('row-rules')).toBe('false');
        expect(focused('row-app')).toBe('true');
    });

    it('adds the models row, first, for the models whose download failed', () => {
        render(<OfflineUpdateDialog />);
        act(() => openOfflineUpdate({ focus: 'models', models: { variants: ['ultra-v1-int8'], onInstalled: () => {} } }));
        const rows = Array.from(screen.getByTestId('offline-update-dialog').querySelectorAll('[data-testid^="row-"]'));
        expect(rows.map((row) => row.getAttribute('data-testid'))).toEqual(['row-models', 'row-rules', 'row-app']);
        expect(screen.getByTestId('row-models').textContent).toBe('ultra-v1-int8');
        expect(focused('row-models')).toBe('true');
    });

    it('closes with the Close button', () => {
        render(<OfflineUpdateDialog />);
        act(() => openOfflineUpdate({ focus: 'rules' }));
        fireEvent.click(screen.getByTestId('offline-update-close'));
        expect(screen.queryByTestId('offline-update-dialog')).toBeNull();
    });
});
