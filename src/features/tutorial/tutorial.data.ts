// Plumed fork (written with Claude Code): the spoken commands the tutorial
// lists. Every entry is a real default rule, checked against the example pairs
// of src-tauri/medical-data/regex-fixes/dictation_rules.csv (the UltiMed
// dictation rules seeded in the formatting rules). They are spoken French, so they are not translated.

export interface SpokenCommand {
    /** What to say. */
    say: string;
    /** What Plumed writes (`\n` is a line break). */
    writes: string;
    /**
     * The words that show the example was dictated, when `say` has numbers the
     * model may write differently ("trois" or "3"). Defaults to `say`.
     */
    heard?: string;
}

export const LAYOUT_COMMANDS: SpokenCommand[] = [
    { say: 'à la ligne', writes: '\\n' },
    { say: 'saute une ligne', writes: '\\n' },
    { say: 'saut de ligne', writes: '\\n\\n (blank line)' },
    { say: 'nouveau tiret', writes: '- ' },
];

export const PUNCTUATION_COMMANDS: SpokenCommand[] = [
    { say: 'virgule', writes: ',' },
    { say: 'point', writes: '.' },
    { say: 'point final', writes: '.' },
    { say: 'deux points', writes: ':' },
    { say: 'point virgule', writes: ';' },
    { say: "point d'exclamation", writes: '!' },
    { say: 'trois points', writes: '...' },
    { say: 'slash', writes: '/' },
    { say: "trait d'union", writes: '-' },
];

/** Commands that go in pairs, tried together in one dictation. */
export const PAIRED_COMMANDS: SpokenCommand[][] = [
    [
        { say: 'ouvrez la parenthèse', writes: '(' },
        { say: 'fermez la parenthèse', writes: ')' },
    ],
    [
        { say: 'ouvrez les guillemets', writes: '"' },
        { say: 'fermez les guillemets', writes: '"' },
    ],
];

export const SHORTHAND_COMMANDS: SpokenCommand[] = [
    { say: '15 mg par kilo par jour', writes: '15 mg/kg/j', heard: 'mg par kilo par jour' },
    { say: 'tension 120 80', writes: 'TA : 120/80', heard: 'tension' },
    { say: 'saturation 98', writes: 'SpO2 98%', heard: 'saturation' },
    { say: 'pouls 75', writes: 'FC 75 bpm', heard: 'pouls' },
    { say: '3 fois par jour', writes: '3/j', heard: 'fois par jour' },
];

/**
 * The bundled text template (src-tauri/medical-data/text-templates/templates.jsonl).
 * What it writes is translated, so `writes` is filled in by the tutorial.
 */
export const TEMPLATE_EXAMPLE: SpokenCommand = { say: "Insère l'examen clinique normal.", writes: '' };

export type TutorialSection = 'layout' | 'punctuation' | 'shorthand' | 'template';

/** One thing to dictate: a command, or a pair said in the same dictation. */
export interface TutorialStep {
    /** Identifies the step in the stored progress (the spoken phrase for a single command). */
    id: string;
    section: TutorialSection;
    commands: SpokenCommand[];
}

const single = (section: TutorialSection) => (command: SpokenCommand) => ({
    id: command.say,
    section,
    commands: [command],
});

/**
 * The tutorial, in order: each step shows once the previous one is done.
 * Example: TUTORIAL_STEPS[13] is { id: 'ouvrez la parenthèse + fermez la parenthèse', section: 'punctuation', commands: [open, close] }.
 */
export const TUTORIAL_STEPS: TutorialStep[] = [
    ...LAYOUT_COMMANDS.map(single('layout')),
    ...PUNCTUATION_COMMANDS.map(single('punctuation')),
    ...PAIRED_COMMANDS.map((commands) => ({
        id: commands.map((command) => command.say).join(' + '),
        section: 'punctuation' as const,
        commands,
    })),
    ...SHORTHAND_COMMANDS.map(single('shorthand')),
    single('template')(TEMPLATE_EXAMPLE),
];

/** A word alone is ambiguous for the model, a sentence gives it context. */
export const CONTEXT_EXAMPLE = {
    tooShort: 'venlafaxine',
    full: 'Le patient prend de la venlafaxine 75 mg le matin.',
};
