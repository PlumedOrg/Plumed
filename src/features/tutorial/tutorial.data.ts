// Plumed fork (written with Claude Code): the spoken commands the tutorial
// asks for. Every command is a real default rule, checked against the example pairs
// of src-tauri/medical-data/regex-fixes/dictation_rules.csv (the UltiMed
// dictation rules seeded in the formatting rules). They are spoken French, so they are not translated.

export interface SpokenCommand {
    /** What to say. */
    say: string;
    /**
     * The words that show the command was dictated, when `say` has numbers the
     * model may write differently ("trois" or "3"), or a pattern tested on the
     * folded text (see foldForMatch) when the rule accepts several forms
     * ("ouvrait la parenthese" opens one too). Defaults to `say`.
     */
    heard?: string | RegExp;
}

/**
 * The bundled text template (src-tauri/medical-data/text-templates/templates.jsonl).
 * What it writes is translated, so the tutorial shows its own description.
 */
export const TEMPLATE_EXAMPLE: SpokenCommand = { say: "Texte type de l'examen clinique normal." };

export type TutorialSection = 'layout' | 'punctuation' | 'shorthand' | 'template';

/** One sentence to dictate, using a command (or a pair said in the same dictation). */
export interface TutorialStep {
    /** Identifies the step in the stored progress: the spoken phrases joined by " + ". */
    id: string;
    section: TutorialSection;
    commands: SpokenCommand[];
    /** The sentence to read out loud. */
    read: string;
    /** What Plumed should write (`\n` is a line break), empty for the template. */
    target: string;
    /** Advice shown under the sentence, an English key translated by the page. */
    tip?: string;
}

const step = (
    section: TutorialSection,
    commands: SpokenCommand[],
    read: string,
    target: string,
    tip?: string
): TutorialStep => ({
    id: commands.map((command) => command.say).join(' + '),
    section,
    commands,
    read,
    target,
    tip,
});

/**
 * The tutorial, in order: each step shows once the previous one is done.
 * From the most used commands to the rarest, so stopping early still teaches the useful ones.
 * Example: TUTORIAL_STEPS[0] is { id: 'virgule', read: 'Le patient est calme virgule il dort', target: 'Le patient est calme, il dort', ... }.
 */
export const TUTORIAL_STEPS: TutorialStep[] = [
    step('punctuation', [{ say: 'virgule' }], 'Le patient est calme virgule il dort', 'Le patient est calme, il dort'),
    step('punctuation', [{ say: 'point' }], 'Le patient est calme point il dort', 'Le patient est calme. Il dort'),
    step(
        'layout',
        [{ say: 'à la ligne' }],
        'Le patient va bien à la ligne pas de fièvre',
        'Le patient va bien\npas de fièvre'
    ),
    step(
        'layout',
        [{ say: 'saut de ligne', heard: / (?:(?:sauts?|sots?|sceau) de|sous d une) lignes? / }],
        "Fin de l'examen saut de ligne conclusion",
        "Fin de l'examen\n\nconclusion"
    ),
    step(
        'punctuation',
        [{ say: 'deux points' }],
        'Traitement deux points paracétamol',
        'Traitement : paracétamol',
        // The model often hears "de points", which must stay as it is ("pas de points de suture").
        'Say a clear "deux", not "de", with a short pause before and after "deux points".'
    ),
    step('layout', [{ say: 'nouveau tiret' }], 'Nouveau tiret paracétamol 1 g', '- paracétamol 1 g'),
    step(
        'shorthand',
        [{ say: '15 mg par kilo par jour', heard: 'par kilo par jour' }],
        'Amoxicilline 15 mg par kilo par jour',
        'Amoxicilline 15 mg/kg/j'
    ),
    step(
        'shorthand',
        [{ say: 'tension 120 80', heard: 'tension' }],
        "À l'entrée tension 120 80",
        "À l'entrée TA : 120/80"
    ),
    step('shorthand', [{ say: 'saturation 98', heard: 'saturation' }], 'Au repos saturation 98', 'Au repos SpO2 98%'),
    step('shorthand', [{ say: 'pouls 75', heard: 'pouls' }], 'Au repos pouls 75', 'Au repos FC 75 bpm'),
    step(
        'shorthand',
        [{ say: '3 fois par jour', heard: 'fois par jour' }],
        'Paracétamol 1 g 3 fois par jour',
        'Paracétamol 1 g 3/j'
    ),
    step('template', [TEMPLATE_EXAMPLE], TEMPLATE_EXAMPLE.say, ''),
    step(
        'punctuation',
        [
            { say: 'ouvrez la parenthèse', heard: / ouvr\w* (?:la |les )?parentheses? / },
            { say: 'fermez la parenthèse', heard: / ferm\w* (?:la |les )?parentheses? / },
        ],
        'Le patient ouvrez la parenthèse 45 ans fermez la parenthèse est arrivé',
        'Le patient (45 ans) est arrivé'
    ),
    step(
        'punctuation',
        [{ say: 'point virgule' }],
        'Pas de fièvre point virgule pas de toux',
        'Pas de fièvre ; pas de toux'
    ),
    step(
        'punctuation',
        [{ say: 'trois petits points', heard: / (?:trois|3) petits? points / }],
        'Le patient hésite trois petits points',
        'Le patient hésite...'
    ),
    step(
        'punctuation',
        [
            { say: 'ouvrez les guillemets', heard: / ouvr\w* (?:les? )?guill(?:em)?ets? / },
            { say: 'fermez les guillemets', heard: / (?:ferm\w*|ferre\w*) (?:les? )?guill(?:em)?ets? / },
        ],
        "Il dit ouvrez les guillemets j'ai mal fermez les guillemets depuis hier",
        'Il dit "j\'ai mal" depuis hier'
    ),
    step(
        'punctuation',
        [{ say: "point d'exclamation" }],
        "Attention allergie point d'exclamation",
        'Attention allergie !'
    ),
    step('punctuation', [{ say: 'slash' }], 'Rapport bénéfice slash risque', 'Rapport bénéfice/risque'),
    step(
        'layout',
        [{ say: 'saute une ligne', heard: / (?:sautes?|sceau) une lignes? / }],
        'Antécédents saute une ligne aucun',
        'Antécédents\naucun'
    ),
    step('punctuation', [{ say: 'point final' }], 'Retour à domicile point final', 'Retour à domicile.'),
];

/** A word alone is ambiguous for the model, a sentence gives it context. */
export const CONTEXT_EXAMPLE = {
    tooShort: 'venlafaxine',
    full: 'Le patient prend de la venlafaxine 75 mg le matin.',
};
