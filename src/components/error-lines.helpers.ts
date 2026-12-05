/**
 * Splits an error detail into one line per source. Every backend error that
 * tried several sources joins them with "; " (for example
 * "huggingface.co: HTTP 403; models.plumed.fr: connection timed out").
 */
export const errorLines = (detail: string): string[] =>
    detail
        .split('; ')
        .map((line) => line.trim())
        .filter((line) => line.length > 0);
