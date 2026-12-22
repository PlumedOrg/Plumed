import { logWarn } from '@/components/lib/log';

// Plumed fork: logs when the page's JavaScript thread is blocked (long render,
// heavy computation), the frontend half of `main_thread_watchdog.rs`. A timer
// ticking every INTERVAL_MS that fires much later than planned means nothing
// else could run meanwhile: clicks, typing and animations were frozen too.

const INTERVAL_MS = 500;
const FROZEN_MS = 500;
// Later than this, the computer was most likely asleep, not frozen.
const ASLEEP_MS = 300_000;

/** How long the page was frozen when a tick came `lateMs` late, or null. */
export const frozenMs = (lateMs: number, visible: boolean): number | null => {
    if (!visible || lateMs < FROZEN_MS || lateMs >= ASLEEP_MS) {
        return null;
    }
    return Math.round(lateMs);
};

/** Starts the freeze log for this window; returns its stop function. */
export const startFreezeLog = (): (() => void) => {
    let expected = performance.now() + INTERVAL_MS;
    // Hidden windows get throttled timers, which is no freeze.
    const restart = () => {
        expected = performance.now() + INTERVAL_MS;
    };
    const tick = () => {
        const now = performance.now();
        const frozen = frozenMs(now - expected, document.visibilityState === 'visible');
        expected = now + INTERVAL_MS;
        if (frozen != null) {
            logWarn('Interface frozen', `${frozen} ms on ${window.location.pathname}${window.location.hash}`);
        }
    };
    const timer = setInterval(tick, INTERVAL_MS);
    document.addEventListener('visibilitychange', restart);
    return () => {
        clearInterval(timer);
        document.removeEventListener('visibilitychange', restart);
    };
};
