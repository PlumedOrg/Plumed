import clsx from 'clsx';
import { useTranslation } from '@/i18n';
import {
    DecodingDetails,
    FRAME_SECS,
    TokenDetail,
    beamAt,
    formatNumber,
    isBoosted,
    pieceLabel,
    tailText,
} from '../decoding-details.helpers';

interface TokenCardProps {
    details: DecodingDetails;
    token: TokenDetail;
}

const cell = 'px-2 py-0.5 text-left tabular-nums';

/** Plumed fork: what the decoder saw when it emitted one token (port of ParakeetWeb's DecodeDebugView card). */
export const TokenCard = ({ details, token }: TokenCardProps) => {
    const { t } = useTranslation();
    const beam = beamAt(details, token.frame);
    const metrics: [string, string][] = [
        [t('Token'), `${pieceLabel(token.piece)} (#${token.id})`],
        [t('Time'), `${(token.frame * FRAME_SECS).toFixed(2)} s`],
        [t('Frame'), String(token.frame)],
        [t('Duration (frames)'), String(token.duration)],
        [t('Confidence'), formatNumber(token.conf)],
        [t('Logit'), formatNumber(token.logit)],
        [t('Log-prob'), formatNumber(token.logp)],
        [t('Boost bonus'), formatNumber(token.boostBonus)],
        [t('Joint score'), formatNumber(token.score)],
    ];

    return (
        <div className="mt-2 space-y-2 rounded-md border border-surface-border p-2" data-testid="decoding-token-card">
            {token.inContext && <p className="italic">{t('Decoded on the context audio, not pasted.')}</p>}
            <dl className="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-x-3 gap-y-1">
                {metrics.map(([label, value]) => (
                    <div key={label}>
                        <dt className="font-semibold">{label}</dt>
                        <dd className="tabular-nums">{value}</dd>
                    </div>
                ))}
            </dl>

            <p className="font-semibold">{t('Alternatives at this step')}</p>
            <div className="overflow-x-auto">
                <table className="w-full">
                    <thead>
                        <tr>
                            <th className={cell}>{t('Token')}</th>
                            <th className={cell}>id</th>
                            <th className={cell}>{t('Logit')}</th>
                            <th className={cell}>{t('Log-prob')}</th>
                            <th className={cell}>{t('Boost bonus')}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {token.alternatives.map((alternative) => {
                            const chosen = alternative.id === token.id;
                            return (
                                <tr key={alternative.id} className={clsx(chosen && 'font-semibold text-highlight-400')}>
                                    <td className={cell}>
                                        {pieceLabel(alternative.piece)}
                                        {chosen && ` (${t('chosen')})`}
                                    </td>
                                    <td className={cell}>{alternative.id}</td>
                                    <td className={cell}>{formatNumber(alternative.logit)}</td>
                                    <td className={cell}>{formatNumber(alternative.logp)}</td>
                                    <td className={cell}>
                                        {isBoosted(alternative.boostBonus) ? formatNumber(alternative.boostBonus) : '·'}
                                    </td>
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>

            {beam != null && (
                <>
                    <p className="font-semibold">
                        {t('Beam after frame {{frame}}', { frame: beam.frame })}
                        {beam.merged > 0 && `, ${t('{{count}} merged', { count: beam.merged })}`}
                    </p>
                    <div className="overflow-x-auto">
                        <table className="w-full">
                            <thead>
                                <tr>
                                    <th className={cell}>{t('Score')}</th>
                                    <th className={cell}>{t('Score per token')}</th>
                                    <th className={cell}>{t('Emitted')}</th>
                                    <th className={cell}>{t('Hypothesis tail')}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {beam.hyps.map((hyp, index) => (
                                    <tr key={index}>
                                        <td className={cell}>{formatNumber(hyp.score)}</td>
                                        <td className={cell}>{formatNumber(hyp.normScore)}</td>
                                        <td className={cell}>{hyp.emitted}</td>
                                        <td className={cell}>…{tailText(hyp.tail)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </>
            )}
        </div>
    );
};
