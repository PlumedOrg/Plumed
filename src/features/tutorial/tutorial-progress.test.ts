import { describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/features/home/history/hooks/use-history-state';
import { isStepDone, recognizedText, writesTarget } from './tutorial-progress';
import { TUTORIAL_STEPS } from './tutorial.data';

const entry = (text: string, steps?: { step_id: string; text_after: string }[]): HistoryEntry =>
    ({ id: 1, text, timestamp: 0, steps }) as unknown as HistoryEntry;

describe('writesTarget', () => {
    it('accepts the target inside the final text, case and spaces aside', () => {
        expect(writesTarget('Le patient est calme, il dort.', 'le patient est  calme, il dort')).toBe(true);
    });

    it('refuses the spoken command left as words', () => {
        expect(writesTarget('Le patient est calme virgule il dort', 'Le patient est calme, il dort')).toBe(false);
    });

    it('accepts punctuation the model added on its own', () => {
        expect(writesTarget("À l'entrée, TA : 120/80.", "À l'entrée TA : 120/80")).toBe(true);
        expect(writesTarget('Au repos, SpO2 98%.', 'Au repos SpO2 98%')).toBe(true);
        expect(writesTarget('Au repos , FC 75 bpm', 'Au repos FC 75 bpm')).toBe(true);
        expect(writesTarget('Attention, allergie !', 'Attention allergie !')).toBe(true);
    });

    it('still needs the punctuation of the target', () => {
        expect(writesTarget('Le patient est calme il dort', 'Le patient est calme, il dort')).toBe(false);
        expect(writesTarget('Le patient est calme, il dort', 'Le patient est calme. Il dort')).toBe(false);
        expect(writesTarget('Retour à domicile', 'Retour à domicile.')).toBe(false);
        expect(writesTarget('Le patient (45 ans) est arrivé', 'Le patient (45 ans) est arrivé')).toBe(true);
    });

    it('keeps line breaks meaningful', () => {
        expect(writesTarget('Bilan\nNormal', 'Bilan\nnormal')).toBe(true);
        expect(writesTarget('Bilan normal', 'Bilan\nnormal')).toBe(false);
    });
});

describe('isStepDone', () => {
    const template = TUTORIAL_STEPS.find((step) => step.section === 'template');
    const other = TUTORIAL_STEPS.find((step) => step.section !== 'template');

    it('needs the target for a normal step', () => {
        if (other == null) throw new Error('no normal step');
        expect(isStepDone(other, entry(other.target))).toBe(true);
        expect(isStepDone(other, entry(other.read))).toBe(other.read.toLowerCase() === other.target.toLowerCase());
    });

    it('needs the templates step to change the text for the template step', () => {
        if (template == null) throw new Error('no template step');
        const changed = [
            { step_id: 'grammar', text_after: 'examen clinique normal' },
            { step_id: 'templates', text_after: 'Examen clinique :\n- ...' },
        ];
        const unchanged = [
            { step_id: 'grammar', text_after: 'examen clinique normal' },
            { step_id: 'templates', text_after: 'examen clinique normal' },
        ];
        expect(isStepDone(template, entry('x', changed))).toBe(true);
        expect(isStepDone(template, entry('x', unchanged))).toBe(false);
        expect(isStepDone(template, entry('x'))).toBe(false);
    });
});

describe('recognizedText', () => {
    it('reads the recognition step, else the final text', () => {
        expect(recognizedText(entry('Final.', [{ step_id: 'recognition', text_after: 'final point' }]))).toBe(
            'final point'
        );
        expect(recognizedText(entry('Final.'))).toBe('Final.');
    });
});
