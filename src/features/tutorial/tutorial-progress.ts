import { useSyncExternalStore } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { HistoryEntry } from '@/features/home/history/hooks/use-history-state';
import type { AppSettings } from '@/features/settings/settings.types';
import { escapeRegExp } from '@/utils/escape-reg-exp';
import { TUTORIAL_STEPS, TutorialStep } from './tutorial.data';
import { logError } from '@/components/lib/log';

// Plumed fork (written with Claude Code): the tutorial steps already done, in
// order, plus whether the tutorial is finished, shared by the tutorial page
// and the sidebar counter. The steps are UI-only progress, kept in the
// webview's localStorage (never exported); "finished" is the
// `tutorial_completed` setting.

const STORAGE_KEY = 'plumed:tutorial-used';
const CHANGED_EVENT = 'plumed:tutorial-changed';

const notify = () => window.dispatchEvent(new Event(CHANGED_EVENT));

/**
 * Lower case, curly apostrophes made straight, spaces (no-break ones included)
 * collapsed, line breaks kept. Same as `normalize` in the Rust test
 * `medical::tutorial_tests` (which matches strictly: the rules alone add no
 * punctuation).
 * Example: normalizeWritten("  Traitement\u00a0:  paracétamol ") gives "traitement : paracétamol".
 */
const normalizeWritten = (text: string): string =>
    text
        .replace(/[\u2018\u2019]/g, "'")
        .split('\n')
        .map((line) =>
            line
                .split(/\s+/)
                .filter((word) => word.length > 0)
                .join(' ')
        )
        .join('\n')
        .trim()
        .toLowerCase();

/** Punctuation the model adds on its own (a comma after "À l'entrée"), with an optional space before it. */
const EXTRA_PUNCTUATION = '(?: ?[,.;:!?])*';

/**
 * Whether Plumed wrote `target`: the final text of the dictation, after every
 * correction, contains it (case and spaces aside). The text may hold extra
 * punctuation the target lacks, since the model punctuates by itself, but
 * every character of the target, its punctuation included, is required.
 * Example: "À l'entrée, TA : 120/80." and "Attention, allergie !" write
 * "À l'entrée TA : 120/80" and "Attention allergie !";
 * "Le patient est calme virgule il dort" does not write "Le patient est calme, il dort".
 */
export const writesTarget = (written: string, target: string): boolean => {
    const pattern = Array.from(normalizeWritten(target)).map(escapeRegExp).join(EXTRA_PUNCTUATION);
    return new RegExp(pattern).test(normalizeWritten(written));
};

/** Whether a text template replaced something in this dictation (its last step changed the text). */
const expandedTemplate = (entry: HistoryEntry): boolean => {
    const steps = entry.steps ?? [];
    const index = steps.findIndex((step) => step.step_id === 'templates');
    return index > 0 && steps[index].text_after !== steps[index - 1].text_after;
};

/** A step is done when the dictation's final text is the step's target (a template expanded, for the template step). */
export const isStepDone = (step: TutorialStep, entry: HistoryEntry): boolean =>
    step.section === 'template' ? expandedTemplate(entry) : writesTarget(entry.text, step.target);

/** What the model heard, before the rules replaced the spoken commands (the final text for older entries). */
export const recognizedText = (entry: HistoryEntry): string =>
    entry.steps?.find((step) => step.step_id === 'recognition')?.text_after ?? entry.text;

const readUsed = (): string[] => {
    try {
        const parsed: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? '[]');
        return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === 'string') : [];
    } catch {
        return [];
    }
};

const writeUsed = (ids: string[]) => {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(ids));
    notify();
};

/** Index of the first step not done yet, `TUTORIAL_STEPS.length` once all are. */
const currentIndex = (used: string[]): number => {
    const index = TUTORIAL_STEPS.findIndex((step) => !used.includes(step.id));
    return index === -1 ? TUTORIAL_STEPS.length : index;
};

// The last dictation that missed the current step, kept in memory to show it
// on the tutorial page. Replaced by the next try, cleared when a step is done.
let lastDictation: HistoryEntry | null = null;

/** Marks the current step done (dictated, or skipped). */
export const completeCurrentStep = () => {
    lastDictation = null;
    const used = readUsed();
    const step = TUTORIAL_STEPS[currentIndex(used)];
    if (step !== undefined) {
        writeUsed([...used, step.id]);
    }
};

/** Goes back to the step before the current one (or the last one once all are done). */
export const goBackOneStep = () => {
    lastDictation = null;
    const used = readUsed();
    const previous = TUTORIAL_STEPS[currentIndex(used) - 1];
    if (previous !== undefined) {
        writeUsed(used.filter((id) => id !== previous.id));
    }
};

export const resetTutorialSteps = () => {
    lastDictation = null;
    writeUsed([]);
};

// Steps done by dictating them (not skipped) since the app started: the page
// celebrates each increase.
let dictatedSuccesses = 0;

// The newest entry when the tutorial page opened, so a dictation made
// elsewhere does not count.
let seenId: number | null | undefined;

/** Called when the tutorial page opens: the next history read becomes the baseline. */
export const forgetSeenDictation = () => {
    seenId = undefined;
    lastDictation = null;
};

/**
 * Called with the history (newest first) when the tutorial page opens and after
 * each change while it is open: a new dictation that does the current step
 * completes it. Only the current step can
 * be done, so they come in order.
 */
export const checkLatestDictation = (entries: HistoryEntry[]) => {
    const latest = entries[0];
    if (seenId === undefined) {
        seenId = latest?.id ?? null;
        return;
    }
    if (latest === undefined || latest.id === seenId) {
        return;
    }
    seenId = latest.id;
    const step = TUTORIAL_STEPS[currentIndex(readUsed())];
    if (step !== undefined && isStepDone(step, latest)) {
        dictatedSuccesses += 1;
        completeCurrentStep();
    } else {
        lastDictation = latest;
        notify();
    }
};

// null while loading
let completed: boolean | null = null;
let completedLoad: Promise<void> | null = null;

const loadCompleted = () => {
    completedLoad ??= invoke<AppSettings>('get_all_settings')
        .then((settings) => {
            completed = settings.tutorial_completed;
            notify();
        })
        .catch((e: unknown) => logError('Failed to load the tutorial state', e));
};

/**
 * Saves the tutorial as finished (hidden from the sidebar), or not finished
 * again (Settings > General); throws when the setting cannot be saved.
 */
export const setTutorialCompleted = async (value: boolean) => {
    await invoke('set_tutorial_completed', { completed: value });
    completed = value;
    notify();
};

const subscribe = (onChange: () => void) => {
    loadCompleted();
    window.addEventListener(CHANGED_EVENT, onChange);
    return () => window.removeEventListener(CHANGED_EVENT, onChange);
};

// useSyncExternalStore needs stable snapshots: primitives, parsed by the hook.
const usedSnapshot = () => window.localStorage.getItem(STORAGE_KEY) ?? '[]';

export interface TutorialProgress {
    /** Steps done, also the index of the current one. */
    done: number;
    total: number;
    /** The step to dictate now, undefined once all are done. */
    current: TutorialStep | undefined;
    /** Whether the tutorial is saved as finished, null while loading. */
    completed: boolean | null;
    /** The last try that missed the current step, null after a success. */
    lastDictation: HistoryEntry | null;
    /** Steps done by dictating them since the app started, grows on each success. */
    successes: number;
}

/**
 * The tutorial progress, updated live.
 * Example after the first three steps: { done: 3, total: 21, current: the 'saut de ligne' step, ... }.
 */
export const useTutorialProgress = (): TutorialProgress => {
    useSyncExternalStore(subscribe, usedSnapshot);
    const isCompleted = useSyncExternalStore(subscribe, () => completed);
    const last = useSyncExternalStore(subscribe, () => lastDictation);
    const successes = useSyncExternalStore(subscribe, () => dictatedSuccesses);
    const done = currentIndex(readUsed());
    return {
        done,
        total: TUTORIAL_STEPS.length,
        current: TUTORIAL_STEPS[done],
        completed: isCompleted,
        lastDictation: last,
        successes,
    };
};
