/** Class of react-toastify's root element (one per `ToastContainer`). */
export const TOAST_ROOT_SELECTOR = '.Toastify';

interface MaybeElement {
    closest?: (selector: string) => unknown;
}

/**
 * Whether an event target sits inside a toast. A modal dialog treats such a
 * click as an outside interaction (and would close itself or swallow it), but
 * toasts float above every dialog and must stay usable, their close button
 * included.
 */
export function isInsideToast(target: EventTarget | null): boolean {
    if (target == null) {
        return false;
    }
    const closest = (target as MaybeElement).closest;
    if (typeof closest !== 'function') {
        return false;
    }
    return closest.call(target, TOAST_ROOT_SELECTOR) != null;
}

interface OutsideEvent {
    target: EventTarget | null;
    preventDefault: () => void;
}

/**
 * Wraps a dialog's outside-interaction handler so that clicks inside a toast
 * are ignored (`isInsideToast`), then calls the original handler for the rest.
 */
export function ignoringToasts<E extends OutsideEvent>(handler?: (event: E) => void): (event: E) => void {
    return (event) => {
        if (isInsideToast(event.target)) {
            event.preventDefault();
            return;
        }
        handler?.(event);
    };
}
