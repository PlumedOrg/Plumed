import steps from './tutorial-steps.json';

// Plumed fork (written with Claude Code): the spoken commands the tutorial
// asks for. Every command is a real default rule of
// src-tauri/medical-data/regex-fixes/dictation_rules.csv (the UltiMed
// dictation rules seeded in the formatting rules), checked by `medical::tutorial_tests`. They are spoken French, so they are not translated.

export type TutorialSection = 'layout' | 'punctuation' | 'shorthand' | 'template';

/** One sentence to dictate, using a command (or a pair said in the same dictation). */
export interface TutorialStep {
    /** Identifies the step in the stored progress: the spoken phrases joined by " + ". */
    id: string;
    section: TutorialSection;
    /** The spoken commands, highlighted in `read`. */
    commands: string[];
    /** The sentence to read out loud. */
    read: string;
    /**
     * What Plumed should write (`\n` is a line break), empty for the template.
     * The step is done when the final text of a dictation contains it.
     */
    target: string;
    /** Advice shown under the sentence, an English key translated by the page. */
    tip?: string;
}

const SECTIONS: TutorialSection[] = ['layout', 'punctuation', 'shorthand', 'template'];

const isSection = (value: string): value is TutorialSection => (SECTIONS as string[]).includes(value);

/**
 * The tutorial, in order: each step shows once the previous one is done.
 * From the most used commands to the rarest, so stopping early still teaches the useful ones.
 * The sentences live in tutorial-steps.json, shared with the Rust test
 * `medical::tutorial_tests`, which runs each `read` through the default
 * corrections and checks it gives `target`.
 * Example: TUTORIAL_STEPS[0] is { id: 'virgule', read: 'Le patient est calme ce matin virgule il dort bien depuis hier soir', target: 'Le patient est calme ce matin, il dort bien depuis hier soir', ... }.
 */
export const TUTORIAL_STEPS: TutorialStep[] = steps.map((step) => {
    if (!isSection(step.section)) {
        throw new Error(`Unknown tutorial section: ${step.section}`);
    }
    return { ...step, id: step.commands.join(' + '), section: step.section };
});

/**
 * The trigger of the bundled text template (src-tauri/medical-data/text-templates/templates.jsonl),
 * said by the template step. What it writes is translated, so the tutorial shows its own description.
 */
export const TEMPLATE_TRIGGER = TUTORIAL_STEPS.find((step) => step.section === 'template')?.read ?? '';

/** A word alone is ambiguous for the model, a sentence gives it context. */
export const CONTEXT_EXAMPLE = {
    tooShort: 'venlafaxine',
    full: 'Le patient prend de la venlafaxine 75 mg le matin.',
};
