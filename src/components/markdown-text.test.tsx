// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render } from '@testing-library/react';
import { MarkdownText, resolveLink } from './markdown-text';

// Plumed fork (written with Claude Code): the release notes markdown is
// rendered, never shown raw (1.11.0 apps showed "**Corrections**" literally),
// and so is the FAQ shown in Settings (links, tables).

afterEach(cleanup);

const MARKDOWN = [
    '# Plumed 1.11.1 (2026-12-09)',
    '',
    'Une **correction** importante, voir `remove_hesitations`.',
    '',
    '- **Dictée** : « du du foie » donne « du foie ».',
    '- Le journal remplit la fenêtre.',
].join('\n');

describe('MarkdownText', () => {
    it('renders titles, bold, code and lists instead of raw markdown', () => {
        const { container } = render(<MarkdownText markdown={MARKDOWN} />);
        expect(container.querySelector('h3')?.textContent).toBe('Plumed 1.11.1 (2026-12-09)');
        expect([...container.querySelectorAll('strong')].map((node) => node.textContent)).toEqual([
            'correction',
            'Dictée',
        ]);
        expect(container.querySelector('code')?.textContent).toBe('remove_hesitations');
        expect(container.querySelectorAll('li')).toHaveLength(2);
        expect(container.textContent).not.toMatch(/\*\*|`|^# /m);
    });

    it('renders links, resolving relative ones against the site and dropping unsafe ones', () => {
        const markdown = [
            '## Une question ?',
            'Voir [Dictée](/docs/fonctionnalites/dictee/), [GitHub](https://github.com/PlumedOrg/Plumed) et [ceci](javascript:alert(1)).',
        ].join('\n');
        const { container } = render(<MarkdownText markdown={markdown} linkBase="https://plumed.fr" />);
        expect(container.querySelector('h3')?.textContent).toBe('Une question ?');
        expect([...container.querySelectorAll('a')].map((node) => node.getAttribute('href'))).toEqual([
            'https://plumed.fr/docs/fonctionnalites/dictee/',
            'https://github.com/PlumedOrg/Plumed',
        ]);
        expect(container.textContent).toContain('et ceci');
        expect(container.textContent).not.toMatch(/\]\(|^## /m);
    });

    it('renders tables without their separator row', () => {
        const markdown = ['| Langue | WER |', '| --- | --- |', '| Français | 4,5 % |', '| Anglais | 5,4 % |'].join('\n');
        const { container } = render(<MarkdownText markdown={markdown} />);
        expect([...container.querySelectorAll('th')].map((node) => node.textContent)).toEqual(['Langue', 'WER']);
        expect(container.querySelectorAll('tbody tr')).toHaveLength(2);
        expect(container.textContent).not.toContain('---');
    });
});

describe('resolveLink', () => {
    it('keeps only http(s) addresses', () => {
        expect(resolveLink('/docs/faq/', 'https://plumed.fr')).toBe('https://plumed.fr/docs/faq/');
        expect(resolveLink('/docs/faq/')).toBeNull();
        expect(resolveLink('mailto:x@y.z', 'https://plumed.fr')).toBeNull();
    });
});
