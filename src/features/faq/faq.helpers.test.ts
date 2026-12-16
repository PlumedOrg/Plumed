import { describe, expect, it } from 'vitest';
import { parseFaq } from './faq.helpers';
import faqMarkdown from '../../../website/src/content/docs/docs/faq.md?raw';

describe('parseFaq', () => {
    it('drops the front matter and splits on "## " titles', () => {
        const markdown = '---\ntitle: FAQ\n---\n\nIntro.\n\n## Gratuit ?\n\nOui.\n\n- un\n- deux\n\n## Hors ligne ?\n\nOui.\n';
        expect(parseFaq(markdown)).toEqual([
            { question: 'Gratuit ?', answer: 'Oui.\n\n- un\n- deux' },
            { question: 'Hors ligne ?', answer: 'Oui.' },
        ]);
    });

    it('finds questions in the bundled website FAQ', () => {
        const entries = parseFaq(faqMarkdown);
        expect(entries.length).toBeGreaterThan(5);
        for (const entry of entries) {
            expect(entry.question).not.toMatch(/^#|---/);
            expect(entry.answer.length).toBeGreaterThan(0);
        }
    });
});
