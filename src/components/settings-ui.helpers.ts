// Plumed fork (written with Claude Code): attributes the settings search
// (src/features/settings/settings-search/) uses to find what to filter.

/** One searchable entry (a setting row, a FAQ question): shown only when its text matches. */
export const SEARCH_UNIT = 'data-search-unit';
/** A box of entries (container, section): hidden when all its entries are. */
export const SEARCH_GROUP = 'data-search-group';
/** A line between entries: hidden in search results, where most entries are. */
export const SEARCH_SEPARATOR = 'data-search-separator';

export const searchUnit = { [SEARCH_UNIT]: '' };
export const searchGroup = { [SEARCH_GROUP]: '' };
export const searchSeparator = { [SEARCH_SEPARATOR]: '' };
