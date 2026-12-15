// Plumed fork test (written with Claude Code): when the app must ask for a
// speech model download.
import { describe, expect, it } from 'vitest';
import { isModelMissing } from './model.helpers';
import type { ModelStatus } from './types';

const status = (overrides: Partial<ModelStatus>): ModelStatus => ({
    active: null,
    dev: false,
    downloading: null,
    recommended: 'ultra-v1-int8',
    variants: [],
    admin: false,
    ...overrides,
});

describe('isModelMissing', () => {
    it('is missing without an active model', () => {
        expect(isModelMissing(status({}))).toBe(true);
    });

    it('is not missing with an active model', () => {
        expect(isModelMissing(status({ active: 'ultra-v1-int8' }))).toBe(false);
    });

    it('is not missing in a development build', () => {
        expect(isModelMissing(status({ dev: true }))).toBe(false);
    });

    it('is not missing when the administrator imposes a model that is not in the catalog', () => {
        expect(isModelMissing(status({ admin: true }))).toBe(false);
    });
});
