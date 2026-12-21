// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { DictationDecoding, TokenDetail } from './decoding-details.helpers';

// Plumed fork: the decoding details line of an expanded history entry.

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock('@/components/lib/log', () => ({ logWarn: vi.fn() }));
vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, values?: Record<string, unknown>) =>
            key.replace(/\{\{(\w+)\}\}/g, (_, name: string) => String(values?.[name] ?? '')),
    }),
}));

const { DecodingDetailsStep } = await import('./decoding-details');

afterEach(() => {
    cleanup();
    invoke.mockReset();
});

const token = (piece: string, frame: number, boostBonus: number, conf: number): TokenDetail => ({
    id: frame + 100,
    piece,
    frame,
    duration: 1,
    conf,
    logit: 4.5,
    logp: -0.2,
    boostBonus,
    score: -0.3,
    inContext: false,
    alternatives: [
        { id: frame + 100, piece, logit: 4.5, logp: -0.2, boostBonus },
        { id: 7, piece: '▁autre', logit: 3.1, logp: -1.6, boostBonus: 0 },
    ],
});

const decoding: DictationDecoding = {
    chunks: [
        {
            audioSecs: 2.4,
            details: {
                beamWidth: 5,
                boosted: true,
                tokens: [token('▁Kardégic', 3, 1.25, 0.95), token('▁matin', 9, 0, 0.4)],
                beam: [
                    {
                        frame: 3,
                        merged: 2,
                        hyps: [{ score: -1.5, normScore: -0.75, emitted: 2, nextFrame: 4, tail: '▁le▁Kardégic' }],
                    },
                ],
                guard: { divergence: 0.1, threshold: 0.35, fellBack: false },
                confusions: [
                    {
                        options: [
                            { text: '▁matin', score: -3 },
                            { text: '▁mâtin', score: -5 },
                        ],
                        margin: 0,
                        replacedBy: null,
                    },
                ],
                shortContext: null,
                hallucination: false,
            },
        },
    ],
    skippedChunks: 0,
};

describe('DecodingDetailsStep', () => {
    it('shows the tokens, then the evidence of the clicked one', async () => {
        invoke.mockResolvedValue(decoding);
        render(<DecodingDetailsStep entryId={42} />);
        expect(invoke).toHaveBeenCalledWith('get_decoding_details', { id: 42 });

        const boosted = await screen.findByRole('button', { name: 'Kardégic' });
        expect(screen.getByTestId('decoding-details').textContent).toContain('2 tokens, 1 boosted (Σ +1.3)');
        expect(boosted.className).toContain('border-highlight-400');
        expect(boosted.className).toContain('text-success');
        expect(screen.getByRole('button', { name: 'matin' }).className).toContain('text-destructive');
        expect(screen.getByTestId('decoding-details').textContent).toContain('«matin» (-3.00) against «mâtin» (-5.00)');

        fireEvent.click(boosted);
        const card = screen.getByTestId('decoding-token-card');
        expect(card.textContent).toContain('1.250');
        expect(card.textContent).toContain('Beam after frame 3, 2 merged');
        expect(card.textContent).toContain('…le Kardégic');
        fireEvent.click(boosted);
        expect(screen.queryByTestId('decoding-token-card')).toBeNull();
    });

    it('says when the dictation was too long to record', async () => {
        invoke.mockResolvedValue({ chunks: [], skippedChunks: 4 });
        render(<DecodingDetailsStep entryId={1} />);
        expect(await screen.findByText('Details not recorded: dictation too long (over 3 min)')).toBeTruthy();
    });

    it('shows nothing when no details were recorded', async () => {
        invoke.mockResolvedValue(null);
        render(<DecodingDetailsStep entryId={1} />);
        await Promise.resolve();
        expect(screen.queryByTestId('decoding-details')).toBeNull();
    });
});
