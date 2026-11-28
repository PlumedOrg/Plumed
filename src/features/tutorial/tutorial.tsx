import { ReactNode, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { GraduationCap, RotateCcw, SkipForward } from 'lucide-react';
import { toast } from 'react-toastify';
import { useNavigate } from '@tanstack/react-router';
import { Page } from '@/components/page';
import { Textarea } from '@/components/textarea';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { CONTEXT_EXAMPLE, SpokenCommand, TutorialSection, TutorialStep } from './tutorial.data';
import {
    completeCurrentStep,
    setTutorialCompleted,
    recognizedText,
    resetTutorialSteps,
    useTutorialProgress,
} from './tutorial-progress';
import { TutorialTemplate } from './tutorial-template';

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
        layout: {
            title: t('Line breaks'),
            intro: t('Say the command out loud, in the middle of your dictation. Plumed replaces it.'),
        },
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
 * Example: highlight("Le patient virgule il dort", [{ say: 'virgule' }]) shows "virgule" in violet.
 */
const highlight = (text: string, commands: SpokenCommand[]): ReactNode[] => {
    const escaped = commands.map((command) => command.say.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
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

/** What Plumed should write for `step`, and below it the sentence to read. */
const StepSentence = ({ step }: { step: TutorialStep }) => {
    const { t } = useTranslation();
    return (
        <div className="space-y-3">
            <div>
                <div className="text-sm uppercase tracking-wide text-muted-foreground">{t('To write')}</div>
                <p className="whitespace-pre-wrap text-2xl font-medium" data-testid="tutorial-target">
                    {step.section === 'template' ? t('A complete normal clinical exam') : step.target}
                </p>
            </div>
            <div>
                <div className="text-sm uppercase tracking-wide text-muted-foreground">{t('To read out loud')}</div>
                <p className="text-2xl" data-testid="tutorial-read">
                    « {highlight(step.read, step.commands)} »
                </p>
            </div>
        </div>
    );
};

/** The sentence to dictate now, and what Plumed wrote when the last try missed. */
const Practice = () => {
    const { t } = useTranslation();
    const { done, total, current, lastDictation } = useTutorialProgress();
    const sections = useSectionTexts();

    if (current === undefined) {
        return (
            <Section title={t('All the commands are done')}>
                <Typography.Paragraph>
                    {t('You know the essentials. The full list of rules is in Corrections.')}
                </Typography.Paragraph>
                <Page.SecondaryButton onClick={resetTutorialSteps} data-testid="tutorial-restart">
                    <RotateCcw />
                    {t('Start over')}
                </Page.SecondaryButton>
            </Section>
        );
    }

    const section = sections[current.section];
    const sentence = <StepSentence step={current} />;
    return (
        <Section title={`${done + 1}/${total} · ${section.title}`} intro={section.intro}>
            <div className="rounded-md border border-violet-500/40 bg-violet-500/5 p-4">
                {current.section === 'template' ? <TutorialTemplate>{sentence}</TutorialTemplate> : sentence}
            </div>
            {/* Read-only: filled from the history, so each try replaces the previous one. */}
            <Textarea
                readOnly
                rows={3}
                value={lastDictation?.text ?? ''}
                placeholder={t(
                    'Dictate the sentence with your shortcut. If a command is missed, what Plumed wrote shows here.'
                )}
                className="text-xl"
                data-testid="tutorial-field"
            />
            {lastDictation !== null && (
                <Typography.Paragraph className="text-base" data-testid="tutorial-heard">
                    <span className="text-muted-foreground">{t('Not yet. Plumed heard:')}</span> «{' '}
                    {recognizedText(lastDictation)} »
                </Typography.Paragraph>
            )}
            <div className="flex flex-wrap gap-2">
                <Page.SecondaryButton onClick={completeCurrentStep} data-testid="tutorial-skip">
                    <SkipForward />
                    {t('Skip')}
                </Page.SecondaryButton>
                {done > 0 && (
                    <Page.SecondaryButton onClick={resetTutorialSteps} data-testid="tutorial-restart">
                        <RotateCcw />
                        {t('Start over')}
                    </Page.SecondaryButton>
                )}
            </div>
        </Section>
    );
};

// Plumed fork (written with Claude Code): a short guide to dictating well,
// shown on first launch. The spoken commands are the ones the default formatting
// rules support (see tutorial.data.ts), asked one at a time in order. Finishing
// it is stored locally as `tutorial_completed`, and sent as a yes/no in the
// opt-in usage statistics.
export const Tutorial = () => {
    const { t } = useTranslation();
    const { done, total, completed } = useTutorialProgress();
    const navigate = useNavigate();

    useEffect(() => {
        invoke('mark_tutorial_opened').catch((e) => console.error('Failed to mark the tutorial as opened:', e));
    }, []);

    const finish = async () => {
        try {
            await setTutorialCompleted(true);
            // its sidebar entry is gone now: back to dictating
            void navigate({ to: '/' });
        } catch (e) {
            toast.error(t('Failed to save the tutorial state'));
            console.error(e);
        }
    };

    return (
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
                        'Read each sentence out loud with your shortcut: the next one appears once Plumed has heard its command.'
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
                        <span className="text-muted-foreground">{t('Too short')}</span> « {CONTEXT_EXAMPLE.tooShort} »
                    </li>
                    <li>
                        <span className="text-emerald-400">{t('Better')}</span> « {CONTEXT_EXAMPLE.full} »
                    </li>
                </ul>
            </Section>

            <Practice />

            {/* Hidden once finished (and while loading): there is nothing left to do with it. */}
            {completed === false && (
                <div className="flex justify-end">
                    <Page.PrimaryButton onClick={() => void finish()} data-testid="tutorial-complete">
                        {t("I've finished the tutorial")}
                    </Page.PrimaryButton>
                </div>
            )}
        </main>
    );
};
