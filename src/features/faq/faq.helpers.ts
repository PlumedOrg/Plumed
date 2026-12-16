// Plumed fork (written with Claude Code): the website's FAQ
// (website/src/content/docs/docs/faq.md, the single source) split into
// questions for the FAQ tab of Settings.

export interface FaqEntry {
    question: string;
    /** Markdown of the answer (paragraphs, lists, tables, links). */
    answer: string;
}

/**
 * The questions of a Starlight page: its front matter dropped, one entry per "## " title.
 * Example: parseFaq("---\ntitle: FAQ\n---\n\n## Gratuit ?\n\nOui.") gives [{ question: "Gratuit ?", answer: "Oui." }].
 */
export const parseFaq = (markdown: string): FaqEntry[] =>
    markdown
        .replace(/^---\n[\s\S]*?\n---\n/, '')
        .split(/^## /m)
        .slice(1)
        .map((section) => {
            const [question, ...answer] = section.split('\n');
            return { question: question.trim(), answer: answer.join('\n').trim() };
        });
