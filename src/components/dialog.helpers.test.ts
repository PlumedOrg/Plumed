import { describe, expect, it } from 'vitest';
import { ignoringToasts, isInsideToast, TOAST_ROOT_SELECTOR } from './dialog.helpers';

const elementWithin = (selectors: string[]): EventTarget =>
    ({
        closest: (selector: string) => (selectors.includes(selector) ? {} : null),
    }) as unknown as EventTarget;

describe('isInsideToast', () => {
    it('recognizes a click on a toast, such as its close button', () => {
        expect(isInsideToast(elementWithin([TOAST_ROOT_SELECTOR]))).toBe(true);
    });

    it('leaves other outside clicks to the dialog', () => {
        expect(isInsideToast(elementWithin(['.sidebar']))).toBe(false);
    });

    it('ignores targets that are not elements', () => {
        expect(isInsideToast(null)).toBe(false);
        expect(isInsideToast({} as EventTarget)).toBe(false);
    });
});

describe('ignoringToasts', () => {
    const outside = (target: EventTarget) => {
        const event = { target, prevented: false, preventDefault: () => (event.prevented = true) };
        return event;
    };

    it('keeps the dialog open and the toast clickable on a toast click', () => {
        const calls: unknown[] = [];
        const event = outside(elementWithin([TOAST_ROOT_SELECTOR]));
        ignoringToasts((e) => calls.push(e))(event);
        expect(event.prevented).toBe(true);
        expect(calls).toEqual([]);
    });

    it('passes other outside clicks to the dialog handler', () => {
        const calls: unknown[] = [];
        const event = outside(elementWithin(['.sidebar']));
        ignoringToasts((e) => calls.push(e))(event);
        expect(event.prevented).toBe(false);
        expect(calls).toEqual([event]);
    });
});
