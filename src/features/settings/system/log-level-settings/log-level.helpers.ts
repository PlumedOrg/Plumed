/** The level whose logs quote dictated words, the clipboard and the dictionary: the backend logs user text only at
 * trace (guarded by `utils/log_privacy_tests.rs`). */
export const logsUserText = (level: string): boolean => level.toLowerCase() === 'trace';

/** Levels an administrator's `allow_debug_logs: false` forbids: trace, and debug out of caution (most detailed after it). */
export const isDebugOrTraceLevel = (level: string): boolean => ['debug', 'trace'].includes(level.toLowerCase());
