import clsx from 'clsx';
import { useState } from 'react';
import { useTranslation } from '@/i18n';
import { useDecodingDetails } from '../../hooks/use-decoding-details';
import {
    ConfidenceLevel,
    DecodingDetails,
    DictationDecoding,
    confidenceLevel,
    formatNumber,
    isBoosted,
    pieceLabel,
    startsWord,
    summarize,
    tailText,
} from './decoding-details.helpers';
import { TokenCard } from './token-card/token-card';

const CONFIDENCE_CLASS: Record<ConfidenceLevel, string> = {
    high: 'text-success',
    mid: 'text-warning',
    low: 'text-destructive',
    unknown: 'text-foreground',
};

interface DecodingDetailsStepProps {
    entryId: number;
}

/**
 * Plumed fork: first line of an expanded history entry, the decoder's view of the
 * dictation (setting "Decoding details"); nothing when none were recorded.
 */
export const DecodingDetailsStep = ({ entryId }: DecodingDetailsStepProps) => {
    const { t } = useTranslation();
    const decoding = useDecodingDetails(entryId);
    if (decoding == null) return null;
    return (
        <li className="grid grid-cols-[14rem_1fr] gap-2" data-testid="decoding-details">
            <span className="text-muted-foreground">{t('Decoding details')}</span>
            <DecodingDetailsView decoding={decoding} />
        </li>
    );
};

interface DecodingDetailsViewProps {
    decoding: DictationDecoding;
}

export const DecodingDetailsView = ({ decoding }: DecodingDetailsViewProps) => {
    const { t } = useTranslation();
    // One selected token across all chunks: "chunk:token".
    const [selected, setSelected] = useState<string | null>(null);
    const { chunks, skippedChunks } = decoding;

    if (chunks.length === 0) {
        return <span className="italic">{t('Details not recorded: dictation too long (over 3 min)')}</span>;
    }
    const summary = summarize(decoding);

    return (
        <div className="min-w-0 space-y-2">
            <p>
                {t('Beam search, width {{width}}', { width: chunks[0].details.beamWidth })},{' '}
                {t('{{count}} tokens', { count: summary.tokens })}
                {summary.boosted > 0 &&
                    `, ${t('{{count}} boosted', { count: summary.boosted })} (Σ +${formatNumber(summary.boostSum, 1)})`}
            </p>
            {chunks.map((chunk, chunkIndex) => {
                const selectedToken =
                    selected?.startsWith(`${chunkIndex}:`) === true
                        ? chunk.details.tokens[Number(selected.split(':')[1])]
                        : undefined;
                return (
                    <div key={chunkIndex} className="space-y-1">
                        {chunks.length > 1 && (
                            <p className="font-semibold">
                                {t('Segment {{number}}/{{total}}, {{seconds}} s', {
                                    number: chunkIndex + 1,
                                    total: chunks.length,
                                    seconds: chunk.audioSecs.toFixed(1),
                                })}
                            </p>
                        )}
                        <ChunkNotes details={chunk.details} />
                        <div className="flex flex-wrap gap-y-1">
                            {chunk.details.tokens.map((token, tokenIndex) => {
                                const key = `${chunkIndex}:${tokenIndex}`;
                                const isSelected = selected === key;
                                return (
                                    <button
                                        key={key}
                                        type="button"
                                        aria-pressed={isSelected}
                                        title={
                                            token.inContext ? t('Decoded on the context audio, not pasted.') : undefined
                                        }
                                        onClick={() => setSelected(isSelected ? null : key)}
                                        className={clsx(
                                            'cursor-pointer rounded border px-1 font-mono',
                                            CONFIDENCE_CLASS[confidenceLevel(token.conf)],
                                            startsWord(token.piece) && tokenIndex > 0 && 'ml-2',
                                            isBoosted(token.boostBonus) ? 'border-highlight-400' : 'border-transparent',
                                            token.inContext && 'line-through opacity-50',
                                            isSelected && 'bg-card'
                                        )}
                                    >
                                        {pieceLabel(token.piece)}
                                    </button>
                                );
                            })}
                        </div>
                        {selectedToken != null && <TokenCard details={chunk.details} token={selectedToken} />}
                    </div>
                );
            })}
            {skippedChunks > 0 && (
                <p className="italic">
                    {t('{{count}} later segments not recorded: dictation over 3 min', { count: skippedChunks })}
                </p>
            )}
            <p>{t('Colour: confidence (green high, yellow medium, red low). Framed: boosted by the phrase list.')}</p>
        </div>
    );
};

interface ChunkNotesProps {
    details: DecodingDetails;
}

/** What happened around the beam: boost guard, short dictation context, sound-alike pass, hallucination filter. */
const ChunkNotes = ({ details }: ChunkNotesProps) => {
    const { t } = useTranslation();
    const notes: string[] = [];
    if (!details.boosted) {
        notes.push(t('Phrase boosting off.'));
    }
    if (details.guard != null) {
        const values = {
            divergence: formatNumber(details.guard.divergence, 2),
            threshold: formatNumber(details.guard.threshold, 2),
        };
        notes.push(
            details.guard.fellBack
                ? t(
                      'Boost guard: the boosted decode differs too much from the plain one ({{divergence}} over {{threshold}}), the plain decode was kept.',
                      values
                  )
                : t('Boost guard: divergence {{divergence}}, under {{threshold}}, boosted decode kept.', values)
        );
    }
    if (details.shortContext != null) {
        notes.push(
            t(
                'Short dictation: decoded after {{seconds}} s of the previous dictation as context (struck through tokens, not pasted).',
                { seconds: details.shortContext.cutSecs.toFixed(1) }
            )
        );
    }
    for (const confusion of details.confusions) {
        const [decoded, ...candidates] = confusion.options;
        if (decoded == null) continue;
        const scored = (option: { text: string; score: number | null }) =>
            `«${tailText(option.text)}» (${formatNumber(option.score, 2)})`;
        const replacement = confusion.replacedBy == null ? undefined : confusion.options[confusion.replacedBy];
        notes.push(
            t('Sound-alike pass: {{decoded}} against {{candidates}}, margin {{margin}}: {{outcome}}', {
                decoded: scored(decoded),
                candidates: candidates.map(scored).join(', '),
                margin: formatNumber(confusion.margin, 1),
                outcome:
                    replacement == null ? t('kept') : t('replaced by «{{word}}»', { word: tailText(replacement.text) }),
            })
        );
    }
    if (details.hallucination) {
        notes.push(t('Dropped by the hallucination filter (likely invented words).'));
    }
    if (notes.length === 0) return null;
    return (
        <ul className="list-disc space-y-0.5 pl-4">
            {notes.map((note) => (
                <li key={note}>{note}</li>
            ))}
        </ul>
    );
};
