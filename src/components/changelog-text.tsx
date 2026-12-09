import { ReactNode } from 'react';

// Plumed fork (written with Claude Code): renders the small markdown subset
// the release notes use (changelogs in the "what's new" dialog, notes of an
// app update in its dialog): a "# " title, "- " items, paragraphs, **bold** and
// `code`.

/** Example: inline("**Tutorial**: `x`") gives [<strong>Tutorial</strong>, ": ", <code>x</code>]. */
const inline = (text: string): ReactNode[] =>
    text.split(/(\*\*[^*]+\*\*|`[^`]+`)/).map((part, index) => {
        if (part.startsWith('**') && part.endsWith('**')) return <strong key={index}>{part.slice(2, -2)}</strong>;
        if (part.startsWith('`') && part.endsWith('`'))
            return (
                <code key={index} className="rounded bg-muted px-1 text-sm">
                    {part.slice(1, -1)}
                </code>
            );
        return part;
    });

export const ChangelogText = ({ markdown }: { markdown: string }) => {
    const blocks: ReactNode[] = [];
    let items: string[] = [];
    const flushItems = () => {
        if (items.length === 0) return;
        blocks.push(
            <ul key={blocks.length} className="list-disc space-y-1 pl-5">
                {items.map((item, index) => (
                    <li key={index}>{inline(item)}</li>
                ))}
            </ul>
        );
        items = [];
    };
    for (const line of markdown.split('\n').map((l) => l.trim())) {
        if (line.startsWith('- ')) {
            items.push(line.slice(2));
            continue;
        }
        flushItems();
        if (line === '') continue;
        blocks.push(
            line.startsWith('# ') ? (
                <h3 key={blocks.length} className="text-lg font-semibold text-sky-400">
                    {line.slice(2)}
                </h3>
            ) : (
                <p key={blocks.length}>{inline(line)}</p>
            )
        );
    }
    flushItems();
    return <div className="space-y-2 text-sm leading-relaxed">{blocks}</div>;
};
