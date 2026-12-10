// @vitest-environment jsdom
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, render } from '@testing-library/react';
import { ChangelogText } from './changelog-text';

// Plumed fork (written with Claude Code): the release notes markdown is
// rendered, never shown raw (1.11.0 apps showed "**Corrections**" literally).

afterEach(cleanup);

const MARKDOWN = [
    '# Plumed 1.11.1 (2026-12-09)',
    '',
    'Une **correction** importante, voir `remove_hesitations`.',
    '',
    '- **Dictée** : « du du foie » donne « du foie ».',
    '- Le journal remplit la fenêtre.',
].join('\n');

describe('ChangelogText', () => {
    it('renders titles, bold, code and lists instead of raw markdown', () => {
        const { container } = render(<ChangelogText markdown={MARKDOWN} />);
        expect(container.querySelector('h3')?.textContent).toBe('Plumed 1.11.1 (2026-12-09)');
        expect([...container.querySelectorAll('strong')].map((node) => node.textContent)).toEqual([
            'correction',
            'Dictée',
        ]);
        expect(container.querySelector('code')?.textContent).toBe('remove_hesitations');
        expect(container.querySelectorAll('li')).toHaveLength(2);
        expect(container.textContent).not.toMatch(/\*\*|`|^# /m);
    });
});
