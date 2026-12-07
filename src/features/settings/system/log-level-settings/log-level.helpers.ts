/** Levels whose logs may hold dictated words (debug and trace lines quote them). */
const SENSITIVE_LEVELS = new Set(['debug', 'trace']);

export const isSensitiveLogLevel = (level: string): boolean => SENSITIVE_LEVELS.has(level.toLowerCase());
