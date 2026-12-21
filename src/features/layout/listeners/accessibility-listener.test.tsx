// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ReactElement } from 'react';
import { act, cleanup, render, screen } from '@testing-library/react';

// Plumed fork: macOS kept asking for Accessibility although Plumed looked
// checked (the grant belonged to an older build), so the toast says how to
// renew it.

const handlers = new Map<string, () => void>();
const warning = vi.fn();

vi.mock('@tauri-apps/api/event', () => ({
    listen: (event: string, handler: () => void) => {
        handlers.set(event, handler);
        return Promise.resolve(() => handlers.delete(event));
    },
}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('react-toastify', () => ({ toast: { warning: (content: ReactElement) => warning(content) } }));
vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const { AccessibilityListener } = await import('./accessibility-listener');

afterEach(cleanup);

describe('AccessibilityListener', () => {
    it('explains how to renew a grant that no longer works', () => {
        render(<AccessibilityListener />);
        act(() => handlers.get('accessibility-permission-missing')?.());
        expect(warning).toHaveBeenCalledTimes(1);
        render(warning.mock.calls[0][0]);
        expect(
            screen.getByText(
                'Plumed already checked? Select it, remove it with the − button, add it again with +, then restart Plumed.'
            )
        ).toBeTruthy();
        expect(screen.getByRole('button', { name: 'Open Settings' })).toBeTruthy();
    });
});
