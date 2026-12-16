// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/react';
import { Faq } from './faq';

// Plumed fork (written with Claude Code): the FAQ tab shows the bundled
// website FAQ, rendered, with a link to the online version.

vi.mock('@/i18n', () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

afterEach(cleanup);

describe('Faq', () => {
    it('shows the bundled questions, rendered, and links to the online FAQ', () => {
        const { container } = render(<Faq />);
        expect(screen.getByRole('link', { name: 'FAQ on plumed.fr' }).getAttribute('href')).toBe(
            'https://plumed.fr/docs/faq/'
        );
        expect(screen.getByRole('heading', { name: 'Plumed est-il gratuit ?' })).toBeTruthy();
        // Relative website links point to plumed.fr, never to the app itself.
        const hrefs = [...container.querySelectorAll('a')].map((node) => node.getAttribute('href') ?? '');
        expect(hrefs.every((href) => href.startsWith('https://'))).toBe(true);
        expect(container.textContent).not.toMatch(/\*\*|\]\(|^## /m);
    });
});
