import { errorLines } from './error-lines.helpers';

interface ErrorLinesProps {
    /** One short sentence, shown in bold. */
    title: string;
    /** The technical cause, one line per source tried (see `errorLines`). */
    detail?: string;
    'data-testid'?: string;
}

/** An error as a bold red title with its cause below, one line per source. */
export const ErrorLines = ({ title, detail, 'data-testid': testId }: ErrorLinesProps) => {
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
        </div>
    );
};
