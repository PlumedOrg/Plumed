// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): a model folder imposed by the
// administrator policy leaves nothing to choose, download, use or delete.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import type { ModelStatus, ModelVariantStatus } from '../types';
import { ModelChooser } from './model-chooser';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({ t: (key: string) => key, i18n: { language: 'en' } }),
}));
vi.mock('../hooks/use-model-download', () => ({
    useModelDownload: () => ({ error: null, running: false, start: vi.fn(), reset: vi.fn() }),
}));

const variant = (id: string, installed: ModelVariantStatus['installed']): ModelVariantStatus => ({
    id,
    family: 'ultimed',
    name: id,
    summary: 'A model',
    size: 1000,
    available: true,
    experimental: false,
    installed,
    downloaded: 0,
});

const status = (admin: boolean, chosen: ModelVariantStatus): ModelStatus => ({
    active: null,
    dev: false,
    downloading: null,
    recommended: chosen.id,
    variants: [chosen, variant('other', null)],
    admin,
});

afterEach(cleanup);

describe('ModelChooser', () => {
    it('locks everything when the administrator imposes the model folder', () => {
        render(<ModelChooser status={status(true, variant('mine', null))} onStatus={vi.fn()} />);
        expect(screen.getByTestId('admin-locked')).toBeTruthy();
        expect(screen.queryByTestId('model-download')).toBeNull();
        expect((screen.getByTestId('model-variant-mine') as HTMLButtonElement).disabled).toBe(true);
        expect((screen.getByTestId('model-variant-other') as HTMLButtonElement).disabled).toBe(true);
    });

    it('hides use and delete of an installed model when locked', () => {
        render(<ModelChooser status={status(true, variant('mine', 'hugging_face'))} onStatus={vi.fn()} />);
        expect(screen.queryByTestId('model-use')).toBeNull();
        expect(screen.queryByTestId('model-delete')).toBeNull();
    });

    it('offers the actions without a policy', () => {
        render(<ModelChooser status={status(false, variant('mine', null))} onStatus={vi.fn()} />);
        expect(screen.queryByTestId('admin-locked')).toBeNull();
        expect(screen.getByTestId('model-download')).toBeTruthy();
        expect((screen.getByTestId('model-variant-other') as HTMLButtonElement).disabled).toBe(false);
    });
});
