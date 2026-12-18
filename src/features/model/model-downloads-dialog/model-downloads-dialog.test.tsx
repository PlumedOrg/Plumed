// @vitest-environment jsdom
// Plumed fork test (written with Claude Code): the downloads dialog lists the
// speech and Réunion models downloading in parallel, each with its own Cancel,
// cannot be dismissed, and closes once none runs unless a failure is shown.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { RunningModelDownload } from '../types';
import { ModelDownloadsDialog } from './model-downloads-dialog';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));
vi.mock('@/components/lib/log', () => ({ logError: vi.fn(), logWarn: vi.fn() }));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, string>) =>
            key.replace(/{{(\w+)}}/g, (_, name: string) => options?.[name] ?? ''),
        i18n: { language: 'en' },
    }),
}));

const SPEECH: RunningModelDownload = {
    variant: 'ultra-v1-int8',
    name: 'UltiMed v1 Ultra int8',
    size: 668_000_000,
    progress: {
        variant: 'ultra-v1-int8',
        downloaded: 334_000_000,
        total: 668_000_000,
        speed: 5_000_000,
        source: 'hugging_face',
    },
};
const MEETING: RunningModelDownload = {
    variant: 'diarization',
    name: 'Nemotron-3-Diarization',
    size: 120_000_000,
    progress: null,
};

afterEach(() => {
    cleanup();
    vi.clearAllMocks();
});

describe('ModelDownloadsDialog', () => {
    it('lists every running download and cancels only the one clicked', () => {
        render(<ModelDownloadsDialog downloads={[SPEECH, MEETING]} />);
        expect(screen.getByText('UltiMed v1 Ultra int8')).toBeTruthy();
        expect(screen.getByText('Nemotron-3-Diarization')).toBeTruthy();

        fireEvent.click(screen.getByRole('button', { name: 'Cancel the download of Nemotron-3-Diarization' }));
        expect(invoke).toHaveBeenCalledTimes(1);
        expect(invoke).toHaveBeenCalledWith('cancel_model_download', { variant: 'diarization' });
    });

    it('has no close button', () => {
        render(<ModelDownloadsDialog downloads={[SPEECH]} />);
        expect(screen.getByTestId('model-downloads-dialog')).toBeTruthy();
        expect(screen.queryByRole('button', { name: /close/i })).toBeNull();
    });

    it('is closed when nothing downloads, and stays open for a failure to retry', () => {
        const { rerender } = render(<ModelDownloadsDialog downloads={[]} />);
        expect(screen.queryByTestId('model-downloads-dialog')).toBeNull();

        rerender(<ModelDownloadsDialog downloads={[]} failure={<p>Download failed</p>} />);
        expect(screen.getByText('Download failed')).toBeTruthy();
        expect(screen.queryByTestId('model-downloads')).toBeNull();
    });

    it('stays hidden while another dialog shows the downloads', () => {
        render(<ModelDownloadsDialog downloads={[SPEECH]} hidden />);
        expect(screen.queryByTestId('model-downloads-dialog')).toBeNull();
    });
});
