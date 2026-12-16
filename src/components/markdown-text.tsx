import { ReactNode } from 'react';
import { ExternalLink } from '@/components/external-link';

// Plumed fork (written with Claude Code): renders the small markdown subset of
// the bundled texts (release notes in the "what's new" and app update dialogs,
// the FAQ of the website in Settings): "# " and "## " titles, "- " items,
// tables, paragraphs, **bold**, `code` and [links](url).

interface MarkdownTextProps {
    markdown: string;
    /** Site that relative links point to, e.g. "https://plumed.fr" for "/docs/faq/". Without it they stay plain text. */
    linkBase?: string;
}

/**
 * The absolute http(s) address of a link, or null (other schemes, or a relative link without base).
 * Example: resolveLink("/docs/faq/", "https://plumed.fr") gives "https://plumed.fr/docs/faq/".
 */
export const resolveLink = (href: string, linkBase?: string): string | null => {
    try {
        const url = new URL(href, linkBase);
        return url.protocol === 'https:' || url.protocol === 'http:' ? url.href : null;
    } catch {
        return null;
    }
};

const INLINE = /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)\s]+\))/;
const LINK = /^\[([^\]]+)\]\(([^)\s]+)\)$/;

/** Example: inline("**Tutorial**: `x`") gives [<strong>Tutorial</strong>, ": ", <code>x</code>]. */
const inline = (text: string, linkBase?: string): ReactNode[] =>
    text.split(INLINE).map((part, index) => {
        if (part.startsWith('**') && part.endsWith('**') && part.length > 4)
            return <strong key={index}>{inline(part.slice(2, -2), linkBase)}</strong>;
        if (part.startsWith('`') && part.endsWith('`') && part.length > 2)
            return (
                <code key={index} className="rounded bg-muted px-1 text-sm">
                    {part.slice(1, -1)}
                </code>
            );
        const link = LINK.exec(part);
        if (link != null) {
            const href = resolveLink(link[2], linkBase);
            if (href == null) return link[1];
            return (
                <ExternalLink key={index} href={href} withIcon={false} className="font-normal">
                    {link[1]}
                </ExternalLink>
            );
        }
        return part;
    });

/** Example: cells("| a | b |") gives ["a", "b"]. */
const cells = (row: string): string[] =>
    row
        .replace(/^\|/, '')
        .replace(/\|$/, '')
        .split('|')
        .map((cell) => cell.trim());

const isTableSeparator = (row: string): boolean => /^\|[\s:|-]+\|$/.test(row);

export const MarkdownText = ({ markdown, linkBase }: MarkdownTextProps) => {
    const blocks: ReactNode[] = [];
    let items: string[] = [];
    let rows: string[] = [];
    const flushItems = () => {
        if (items.length === 0) return;
        blocks.push(
            <ul key={blocks.length} className="list-disc space-y-1 pl-5">
                {items.map((item, index) => (
                    <li key={index}>{inline(item, linkBase)}</li>
                ))}
            </ul>
        );
        items = [];
    };
    const flushRows = () => {
        if (rows.length === 0) return;
        const [header, ...body] = rows.filter((row) => !isTableSeparator(row));
        blocks.push(
            <table key={blocks.length} className="border-collapse text-left">
                <thead>
                    <tr>
                        {cells(header).map((cell, index) => (
                            <th key={index} className="border border-surface-border px-2 py-1 font-semibold">
                                {inline(cell, linkBase)}
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {body.map((row, rowIndex) => (
                        <tr key={rowIndex}>
                            {cells(row).map((cell, index) => (
                                <td key={index} className="border border-surface-border px-2 py-1">
                                    {inline(cell, linkBase)}
                                </td>
                            ))}
                        </tr>
                    ))}
                </tbody>
            </table>
        );
        rows = [];
    };
    for (const line of markdown.split('\n').map((l) => l.trim())) {
        if (line.startsWith('- ')) {
            flushRows();
            items.push(line.slice(2));
            continue;
        }
        if (line.startsWith('|')) {
            flushItems();
            rows.push(line);
            continue;
        }
        flushItems();
        flushRows();
        if (line === '') continue;
        const title = /^#{1,2} /.exec(line);
        blocks.push(
            title != null ? (
                <h3 key={blocks.length} className="text-lg font-semibold text-sky-400">
                    {line.slice(title[0].length)}
                </h3>
            ) : (
                <p key={blocks.length}>{inline(line, linkBase)}</p>
            )
        );
    }
    flushItems();
    flushRows();
    return <div className="space-y-2 text-sm leading-relaxed">{blocks}</div>;
};
