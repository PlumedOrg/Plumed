import { SEARCH_GROUP, SEARCH_UNIT } from '@/components/settings-ui.helpers';

// Plumed fork (written with Claude Code): plain text search in Settings. The
// search reads the rendered text of each setting, so it never needs a keyword
// list kept in sync with the interface.

/** Example: normalizeForSearch("Méthode de COLLAGE") gives "methode de collage". */
export const normalizeForSearch = (text: string): string =>
    text
        .normalize('NFD')
        .replace(/\p{Diacritic}/gu, '')
        .toLowerCase();

/**
 * Whether every word of the query appears in the text, ignoring case and accents.
 * Example: matchesQuery("Copier dans le presse-papiers", "presse papier") gives true.
 */
export const matchesQuery = (text: string, query: string): boolean => {
    const haystack = normalizeForSearch(text);
    return normalizeForSearch(query)
        .split(/\s+/)
        .filter((word) => word.length > 0)
        .every((word) => haystack.includes(word));
};

/**
 * Hides the search units of `root` that do not match, the groups left without
 * a visible unit, and the groups without units whose text does not match. Returns how many units match; a root without units
 * (a tab laid out differently) counts as one unit, matching on its whole text.
 */
export const filterSearchUnits = (root: HTMLElement, query: string): number => {
    const units = [...root.querySelectorAll<HTMLElement>(`[${SEARCH_UNIT}]`)];
    if (units.length === 0) return matchesQuery(root.textContent ?? '', query) ? 1 : 0;
    let shown = 0;
    for (const unit of units) {
        unit.hidden = !matchesQuery(unit.textContent ?? '', query);
        if (!unit.hidden) shown += 1;
    }
    for (const group of root.querySelectorAll<HTMLElement>(`[${SEARCH_GROUP}]`)) {
        const inside = [...group.querySelectorAll<HTMLElement>(`[${SEARCH_UNIT}]`)];
        group.hidden =
            inside.length > 0 ? inside.every((unit) => unit.hidden) : !matchesQuery(group.textContent ?? '', query);
    }
    return shown;
};
