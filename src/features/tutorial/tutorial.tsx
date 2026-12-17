import { ReactNode, useEffect, useRef, useState } from 'react';
import { AnimatePresence, MotionConfig, motion, useAnimate } from 'framer-motion';
import { invoke } from '@tauri-apps/api/core';
import { CircleCheck, GraduationCap, RotateCcw, SkipForward, Undo2 } from 'lucide-react';
import { toast } from 'react-toastify';
import { Page } from '@/components/page';
import { Textarea } from '@/components/textarea';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { escapeRegExp } from '@/utils/escape-reg-exp';
import { CONTEXT_EXAMPLE, TUTORIAL_STEPS, TutorialSection, TutorialStep } from './tutorial.data';
import {
    completeCurrentStep,
    goBackOneStep,
    setTutorialCompleted,
    recognizedText,
    resetTutorialSteps,
    useTutorialProgress,
} from './tutorial-progress';
import { TutorialTemplate } from './tutorial-template';
import { useTutorialDictations } from './hooks/use-tutorial-dictations';
import { logError } from '@/components/lib/log';

interface SectionProps {
    title: string;
    intro?: string;
    children: ReactNode;
}

const Section = ({ title, intro, children }: SectionProps) => (
    <section className="space-y-2 rounded-md border border-border bg-background p-4">
        <Typography.Title>{title}</Typography.Title>
        {intro !== undefined && <Typography.Paragraph>{intro}</Typography.Paragraph>}
        {children}
    </section>
);

const useSectionTexts = (): Record<TutorialSection, { title: string; intro?: string }> => {
    const { t } = useTranslation();
    return {
        layout: { title: t('Line breaks') },
        punctuation: { title: t('Punctuation') },
        shorthand: {
            title: t('Medical shorthand'),
            intro: t('A few of the provided rules. You can see and edit all of them in Corrections.'),
        },
        template: {
            title: t('Ready-made notes'),
            intro: t(
                'A sentence can insert a whole note written in advance. You can see, edit and add text templates in Corrections.'
            ),
        },
    };
};

/**
 * `text` with the spoken commands of `commands` highlighted.
 * Example: highlight("Le patient virgule il dort", ['virgule']) shows "virgule" in violet.
 */
const highlight = (text: string, commands: string[]): ReactNode[] => {
    const escaped = commands.map(escapeRegExp);
    return text.split(new RegExp(`(${escaped.join('|')})`, 'i')).map((part, index) =>
        // split with a capturing group: the odd parts are the commands
        index % 2 === 1 ? (
            <strong key={index} className="font-semibold text-violet-400">
                {part}
            </strong>
        ) : (
            part
        )
    );
};

/** A small upper case label above a text, e.g. "TO WRITE" above the target sentence. */
const Labeled = ({ label, children }: { label: string; children: ReactNode }) => (
    <div>
        <div className="text-sm uppercase tracking-wide text-muted-foreground">{label}</div>
        {children}
    </div>
);

/** What Plumed should write for `step`, and below it the sentence to read. */
const StepSentence = ({ step }: { step: TutorialStep }) => {
    const { t } = useTranslation();
    return (
        <div className="space-y-3">
            <Labeled label={t('To write')}>
                <p className="whitespace-pre-wrap text-2xl font-medium" data-testid="tutorial-target">
                    {step.section === 'template' ? t('A complete normal clinical exam') : step.target}
                </p>
            </Labeled>
            <Labeled label={t('To read out loud')}>
                <p className="text-2xl" data-testid="tutorial-read">
                    « {highlight(step.read, step.commands)} »
                </p>
            </Labeled>
            {step.tip !== undefined && (
                <p className="text-base font-medium tracking-wide" data-testid="tutorial-tip">
                    {t(step.tip)}
                </p>
            )}
        </div>
    );
};

/** How long a dictated step stays on screen, in green, before the next one slides in. */
const SUCCESS_MS = 1200;

/**
 * The step whose success is being shown: the one just done, for
 * SUCCESS_MS after each new dictated success, else null.
 */
const useCelebratedStep = (done: number, successes: number): TutorialStep | null => {
    const [celebrated, setCelebrated] = useState<TutorialStep | null>(null);
    const seen = useRef(successes);
    useEffect(() => {
        if (successes === seen.current) return;
        seen.current = successes;
        // a success completes exactly the step before the new current one
        setCelebrated(TUTORIAL_STEPS[done - 1] ?? null);
        const timer = window.setTimeout(() => setCelebrated(null), SUCCESS_MS);
        return () => window.clearTimeout(timer);
    }, [successes]);
    return celebrated;
};

/** 1 when the steps moved forward since the last render, -1 when back: the side the next sentence slides in from. */
const useDirection = (index: number): number => {
    const previous = useRef(index);
    const direction = useRef(1);
    if (index !== previous.current) {
        direction.current = index > previous.current ? 1 : -1;
        previous.current = index;
    }
    return direction.current;
};

/** The sentence to dictate now, and what Plumed wrote when the last try missed. */
const Practice = () => {
    const { t } = useTranslation();
    const { done, total, current, lastDictation, successes } = useTutorialProgress();
    const sections = useSectionTexts();
    const celebrated = useCelebratedStep(done, successes);
    const [card, animate] = useAnimate<HTMLDivElement>();

    // a missed try shakes the card
    useEffect(() => {
        if (lastDictation !== null && card.current !== null) {
            void animate(card.current, { x: [0, -12, 12, -8, 8, -4, 0] }, { duration: 0.45 });
        }
    }, [lastDictation, animate, card]);

    const shown = celebrated ?? current;
    const index = celebrated === null ? done : done - 1;
    const direction = useDirection(index);

    if (shown === undefined) {
        return (
            <motion.div initial={{ opacity: 0, scale: 0.95 }} animate={{ opacity: 1, scale: 1 }}>
                <Section title={t('All the commands are done')}>
                    <Typography.Paragraph>
                        {t('You know the essentials. The full list of rules is in Corrections.')}
                    </Typography.Paragraph>
                    <div className="flex flex-wrap gap-2">
                        <Page.SecondaryButton onClick={goBackOneStep} data-testid="tutorial-back">
                            <Undo2 />
                            {t('Go back')}
                        </Page.SecondaryButton>
                        <Page.SecondaryButton onClick={resetTutorialSteps} data-testid="tutorial-restart">
                            <RotateCcw />
                            {t('Start over')}
                        </Page.SecondaryButton>
                    </div>
                </Section>
            </motion.div>
        );
    }

    const section = sections[shown.section];
    // the first step explains how commands work, whatever its section
    const intro =
        index === 0
            ? t('Say the command out loud, in the middle of your dictation. Plumed replaces it.')
            : section.intro;
    const sentence = <StepSentence step={shown} />;
    const missed = celebrated === null && lastDictation !== null;
    const tone =
        celebrated !== null
            ? 'border-emerald-500 bg-emerald-500/10'
            : missed
              ? 'border-red-500/70 bg-red-500/5'
              : 'border-violet-500/40 bg-violet-500/5';
    return (
        <Section title={`${index + 1}/${total} · ${section.title}`} intro={intro}>
            <div ref={card}>
                <AnimatePresence mode="wait" initial={false} custom={direction}>
                    <motion.div
                        key={shown.id}
                        custom={direction}
                        variants={{
                            enter: (d: number) => ({ opacity: 0, x: 60 * d }),
                            center: { opacity: 1, x: 0 },
                            exit: (d: number) => ({ opacity: 0, x: -60 * d }),
                        }}
                        initial="enter"
                        animate="center"
                        exit="exit"
                        transition={{ duration: 0.25 }}
                        className={`relative rounded-md border p-4 transition-colors duration-300 ${tone}`}
                        data-testid="tutorial-card"
                    >
                        {shown.section === 'template' && celebrated === null ? (
                            <TutorialTemplate>{sentence}</TutorialTemplate>
                        ) : (
                            sentence
                        )}
                        <AnimatePresence>
                            {celebrated !== null && (
                                <motion.div
                                    initial={{ opacity: 0, scale: 0.4 }}
                                    animate={{ opacity: 1, scale: [0.4, 1.25, 1] }}
                                    exit={{ opacity: 0 }}
                                    transition={{ duration: 0.4 }}
                                    className="absolute right-4 top-4 flex items-center gap-2 font-semibold text-emerald-400"
                                    data-testid="tutorial-success"
                                >
                                    <CircleCheck className="h-7 w-7" />
                                    {t('Well done!')}
                                </motion.div>
                            )}
                        </AnimatePresence>
                    </motion.div>
                </AnimatePresence>
            </div>
            {/* Read-only: filled from the history, so each try replaces the previous one. */}
            <Textarea
                readOnly
                rows={3}
                value={missed ? lastDictation.text : ''}
                placeholder={t(
                    'Dictate the sentence with your shortcut. If a command is missed, what Plumed wrote shows here.'
                )}
                className="text-xl"
                data-testid="tutorial-field"
            />
            <AnimatePresence>
                {missed && (
                    <motion.div
                        key={lastDictation.id}
                        initial={{ opacity: 0, y: -6 }}
                        animate={{ opacity: 1, y: 0 }}
                        exit={{ opacity: 0 }}
                    >
                        <div className="rounded-md border border-red-500/70 bg-red-500/5 p-4">
                            <Labeled label={t('Not yet. Plumed heard:')}>
                                <p className="text-2xl" data-testid="tutorial-heard">
                                    « {recognizedText(lastDictation)} »
                                </p>
                            </Labeled>
                        </div>
                    </motion.div>
                )}
            </AnimatePresence>
            {/* Fixed places: back on the left, start over in the middle, skip on the right. */}
            <div className="grid grid-cols-3 items-center">
                <div className="justify-self-start">
                    {done > 0 && (
                        <Page.SecondaryButton onClick={goBackOneStep} data-testid="tutorial-back">
                            <Undo2 />
                            {t('Go back')}
                        </Page.SecondaryButton>
                    )}
                </div>
                <div className="justify-self-center">
                    {done > 0 && (
                        <Page.SecondaryButton onClick={resetTutorialSteps} data-testid="tutorial-restart">
                            <RotateCcw />
                            {t('Start over')}
                        </Page.SecondaryButton>
                    )}
                </div>
                <div className="justify-self-end">
                    <Page.SecondaryButton onClick={completeCurrentStep} data-testid="tutorial-skip">
                        <SkipForward />
                        {t('Skip')}
                    </Page.SecondaryButton>
                </div>
            </div>
        </Section>
    );
};

// Plumed fork (written with Claude Code): a short guide to dictating well,
// shown on first launch. The spoken commands are the ones the default formatting
// rules support (see tutorial.data.ts), asked one at a time in order. Reaching
// the end (dictated or skipped) is stored locally as `tutorial_completed`,
// which hides it from the sidebar, and sent as a yes/no in the opt-in usage
// statistics.
export const Tutorial = () => {
    const { t } = useTranslation();
    const { done, total, current, completed } = useTutorialProgress();
    useTutorialDictations();

    useEffect(() => {
        invoke('mark_tutorial_opened').catch((e) => logError('Failed to mark the tutorial as opened', e));
    }, []);

    const allDone = current === undefined;
    useEffect(() => {
        if (allDone && completed === false) {
            setTutorialCompleted(true).catch((e: unknown) => {
                toast.error(t('Failed to save the tutorial state'));
                logError('Failed to save the tutorial state', e);
            });
        }
    }, [allDone, completed, t]);

    return (
        <MotionConfig reducedMotion="user">
            <main className="space-y-4" data-testid="tutorial-page">
                <Page.Header>
                    <Typography.MainTitle className="flex items-center gap-3">
                        <GraduationCap className="w-6 h-6 text-sky-400" />
                        {t('Tutorial')}
                        <span
                            className="ml-auto font-mono text-2xl tabular-nums text-violet-400"
                            data-testid="tutorial-count"
                        >
                            {done}/{total}
                        </span>
                    </Typography.MainTitle>
                    <div className="h-2 w-full overflow-hidden rounded bg-surface-border">
                        <div
                            className="h-full bg-violet-400 transition-[width]"
                            style={{ width: `${(done / total) * 100}%` }}
                        />
                    </div>
                    <Typography.Paragraph>
                        {t('Five minutes to dictate well. You can come back to this page at any time.')}
                    </Typography.Paragraph>
                    <Typography.Paragraph>
                        {t(
                            'Read each sentence out loud with your shortcut: the next one appears once Plumed writes the expected text.'
                        )}
                    </Typography.Paragraph>
                </Page.Header>

                <Section
                    title={t('Dictate whole sentences')}
                    intro={t(
                        'The speech model needs context to pick the right word. A single word is ambiguous: "venlafaxine" alone can come out as "Vend la faxine". In a sentence, it is understood.'
                    )}
                >
                    <ul className="space-y-1 text-sm">
                        <li>
                            <span className="text-muted-foreground">{t('Too short')}</span> « {CONTEXT_EXAMPLE.tooShort}{' '}
                            »
                        </li>
                        <li>
                            <span className="text-emerald-400">{t('Better')}</span> « {CONTEXT_EXAMPLE.full} »
                        </li>
                    </ul>
                </Section>

                <Practice />
            </main>
        </MotionConfig>
    );
};
