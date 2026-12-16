// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { filterSearchUnits, matchesQuery, normalizeForSearch } from './settings-search.helpers';

const page = (html: string): HTMLElement => {
    const root = document.createElement('div');
    root.innerHTML = html;
    return root;
};

describe('matchesQuery', () => {
    it('ignores case, accents and word order', () => {
        expect(normalizeForSearch('Méthode de COLLAGE')).toBe('methode de collage');
        expect(matchesQuery('Méthode de collage', 'methode')).toBe(true);
        expect(matchesQuery('Copier dans le presse-papiers', 'papier presse')).toBe(true);
        expect(matchesQuery('Copier dans le presse-papiers', 'presse micro')).toBe(false);
    });
});

describe('filterSearchUnits', () => {
    it('hides the units that do not match and the groups left empty', () => {
        const root = page(`
            <div data-search-group id="a">
                <div data-search-unit id="mic">Microphone</div>
                <div data-search-unit id="paste">Méthode de collage</div>
            </div>
            <div data-search-group id="b">
                <div data-search-unit id="sound">Sons</div>
            </div>`);
        expect(filterSearchUnits(root, 'collage')).toBe(1);
        const hidden = (id: string) => root.querySelector<HTMLElement>(`#${id}`)?.hidden;
        expect([hidden('mic'), hidden('paste'), hidden('a'), hidden('sound'), hidden('b')]).toEqual([
            true,
            false,
            false,
            true,
            true,
        ]);
        expect(filterSearchUnits(root, 'son')).toBe(1);
        expect([hidden('paste'), hidden('a'), hidden('b')]).toEqual([true, true, false]);
    });

    it('filters a group without units on its own text', () => {
        const root = page(`
            <div data-search-group id="intro">Connexions réseau</div>
            <div data-search-group><div data-search-unit>Relais</div></div>`);
        expect(filterSearchUnits(root, 'relais')).toBe(1);
        expect(root.querySelector<HTMLElement>('#intro')?.hidden).toBe(true);
    });

    it('counts a tab without units as one unit on its whole text', () => {
        expect(filterSearchUnits(page('<p>Version 1.14.0</p>'), 'version')).toBe(1);
        expect(filterSearchUnits(page('<p>Version 1.14.0</p>'), 'micro')).toBe(0);
    });
});
