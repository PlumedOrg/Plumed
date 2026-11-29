/**
 * `text` with the characters that mean something in a regular expression escaped.
 * Example: escapeRegExp("1 g/j (x3)") gives "1 g/j \\(x3\\)".
 */
export const escapeRegExp = (text: string): string => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
