// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';

// Plumed fork: the warning shows only at trace, the one level whose logs hold user text
// (debug no longer does, guarded by src-tauri/src/utils/log_privacy_tests.rs).

const state = { logLevel: 'info', setLogLevel: vi.fn() };

vi.mock('@/features/settings/system/log-level-settings/hooks/use-log-level-state', () => ({
    useLogLevelState: () => state,
}));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { LogLevelWarning } = await import('./log-level-warning');

afterEach(cleanup);

describe('LogLevelWarning', () => {
    it('warns at trace and goes back to info on click', () => {
        state.logLevel = 'trace';
        render(<LogLevelWarning />);
        expect(screen.getByTestId('log-level-warning').textContent).toContain('Trace logs are on');
        fireEvent.click(screen.getByRole('button', { name: 'Back to the Info level' }));
        expect(state.setLogLevel).toHaveBeenCalledWith('info');
    });

    it('stays hidden at debug and below', () => {
        for (const level of ['debug', 'info', 'warn', 'off']) {
            state.logLevel = level;
            render(<LogLevelWarning />);
            expect(screen.queryByTestId('log-level-warning')).toBeNull();
            cleanup();
        }
    });
});
