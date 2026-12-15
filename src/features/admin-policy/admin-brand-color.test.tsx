// @vitest-environment jsdom
// Plumed fork test, written with Claude Code: the administrator's primary color
// (policy key `primary_color`) sets the theme variables, and removes them again.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render } from '@testing-library/react';
import type { AdminPolicy } from './admin-policy.helpers';
import { AdminBrandColor } from './admin-brand-color';

const state = { policy: null as Partial<AdminPolicy> | null };

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@/features/admin-policy/hooks/use-admin-policy', () => ({
    useAdminPolicy: () => state.policy,
}));

const VARIABLES = ['--primary', '--sidebar-primary', '--primary-foreground', '--sidebar-primary-foreground'];
const variable = (name: string) => document.documentElement.style.getPropertyValue(name);

afterEach(() => {
    cleanup();
    state.policy = null;
});

describe('AdminBrandColor', () => {
    it('sets the primary color and a readable text color', () => {
        state.policy = { primary_color: '#1e3a8a' };
        render(<AdminBrandColor />);
        expect(variable('--primary')).toBe('#1e3a8a');
        expect(variable('--sidebar-primary')).toBe('#1e3a8a');
        expect(variable('--primary-foreground')).toBe('#ffffff');
        expect(variable('--sidebar-primary-foreground')).toBe('#ffffff');
    });

    it('removes the variables on unmount and when the color goes away', () => {
        state.policy = { primary_color: '#ffd700' };
        const { rerender, unmount } = render(<AdminBrandColor />);
        expect(variable('--primary-foreground')).toBe('#000000');
        state.policy = { primary_color: null };
        rerender(<AdminBrandColor />);
        for (const name of VARIABLES) {
            expect(variable(name)).toBe('');
        }
        state.policy = { primary_color: '#ffd700' };
        rerender(<AdminBrandColor />);
        expect(variable('--primary')).toBe('#ffd700');
        unmount();
        for (const name of VARIABLES) {
            expect(variable(name)).toBe('');
        }
    });

    it('sets nothing without a color', () => {
        render(<AdminBrandColor />);
        for (const name of VARIABLES) {
            expect(variable(name)).toBe('');
        }
    });
});
