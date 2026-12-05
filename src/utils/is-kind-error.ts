// Plumed fork (written with Claude Code).

/** A typed backend error (a Rust enum serialized with a `kind` tag). */
export const isKindError = <E extends { kind: string }>(error: unknown): error is E =>
    typeof error === 'object' && error != null && 'kind' in error;
