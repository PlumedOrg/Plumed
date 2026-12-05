import { useTranslation } from '@/i18n';
import { errorLines, needsProxyLogin } from './error-lines.helpers';

interface ErrorLinesProps {
    /** One short sentence, shown in bold. */
    title: string;
    /** The technical cause, one line per source tried (see `errorLines`). */
    detail?: string;
    'data-testid'?: string;
}

/**
 * An error as a bold red title with its cause below, one line per source.
 * A proxy asking for a login adds what to do instead, so every failure says it.
 */
export const ErrorLines = ({ title, detail, 'data-testid': testId }: ErrorLinesProps) => {
    const { t } = useTranslation();
    const lines = detail == null ? [] : errorLines(detail);
    return (
        <div role="alert" className="text-sm text-red-400" data-testid={testId}>
            <p className="font-bold">{title}</p>
            {lines.length > 0 && (
                <ul className="mt-1 space-y-0.5 font-mono text-xs break-words">
                    {lines.map((line) => (
                        <li key={line}>{line}</li>
                    ))}
                </ul>
            )}
            {detail != null && needsProxyLogin(detail) && (
                <p className="mt-2 text-foreground" data-testid="error-proxy-login">
                    {t(
                        'Your network goes through a proxy asking for a login, which Plumed cannot do yet. Download the files with your browser, then use the offline update.'
                    )}
                </p>
            )}
        </div>
    );
};
