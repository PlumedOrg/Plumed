/**
 * The `t` function as helpers take it: `useTranslation().t` and plain test mocks both fit.
 * Two signatures instead of one optional `options`, which i18next's TFunction no longer matches.
 */
export interface Translate {
    (key: string): string;
    (key: string, options: Record<string, string | number>): string;
}
