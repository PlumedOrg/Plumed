import { describe, expect, it } from 'vitest';
import { findConflict, normalizeBinding } from './use-shortcut-interactions.helpers';

const existing = [
    { name: 'Dictée', value: 'ctrl+space' },
    { name: 'Coller', value: 'ralt+x' },
];

describe('normalizeBinding', () => {
    it('orders sided modifiers next to their generic key and maps aliases', () => {
        expect(normalizeBinding('space+rctrl')).toBe('rctrl+space');
        expect(normalizeBinding('Control+Space')).toBe('ctrl+space');
    });
});

describe('findConflict', () => {
    it('treats a generic modifier as covering either side', () => {
        expect(findConflict('lctrl+space', existing)).toBe('Dictée');
        expect(findConflict('rctrl+space', existing)).toBe('Dictée');
        expect(findConflict('alt+x', existing)).toBe('Coller');
    });

    it('keeps the two sides apart', () => {
        expect(findConflict('lalt+x', existing)).toBeNull();
    });

    it('still counts extra keys', () => {
        expect(findConflict('lctrl+shift+space', existing)).toBeNull();
        expect(findConflict('ctrl', existing)).toBeNull();
    });
});
