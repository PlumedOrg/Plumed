import { ReactNode, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { GraduationCap, RotateCcw, SkipForward } from 'lucide-react';
import { toast } from 'react-toastify';
import { Page } from '@/components/page';
import { Textarea } from '@/components/textarea';
import { Typography } from '@/components/typography';
import { useTranslation } from '@/i18n';
import { CONTEXT_EXAMPLE, TutorialSection, TutorialStep } from './tutorial.data';
import {
    completeCurrentStep,
    markTutorialCompleted,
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

/** What to say for `step`, and what Plumed writes. */
const StepCommands = ({ step }: { step: TutorialStep }) => {
    const { t } = useTranslation();
    return (
        <ul className="space-y-1">
            {step.commands.map((command) => (
                <li key={command.say} className="flex items-baseline justify-between gap-3">
                    <span className="text-lg font-medium text-violet-400">« {command.say} »</span>
                    <code className="rounded bg-muted px-1.5 py-0.5 text-sm">
                        {step.section === 'template' ? t('A complete normal clinical exam') : command.writes}
                    </code>
                </li>
            ))}
        </ul>
    );
};

/** The step to dictate now, a field to dictate into, and what Plumed heard last. */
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
    const commands = <StepCommands step={current} />;
    return (
        <Section title={`${done + 1}/${total} · ${section.title}`} intro={section.intro}>
            <div className="rounded-md border border-violet-500/40 bg-violet-500/5 p-3 space-y-2">
                {current.section === 'template' ? <TutorialTemplate>{commands}</TutorialTemplate> : commands}
                {current.commands.length > 1 && (
                    <Typography.Paragraph className="text-xs text-muted-foreground">
                        {t('Say both in the same dictation, with a few words in between.')}
                    </Typography.Paragraph>
                )}
            </div>
            <Textarea
                autoFocus
                rows={4}
                placeholder={t('Click here, then dictate with your shortcut: the text lands here.')}
                data-testid="tutorial-field"
            />
            {lastDictation !== null && (
                <Typography.Paragraph className="text-sm" data-testid="tutorial-heard">
                    <span className="text-muted-foreground">{t('Plumed heard:')}</span> «{' '}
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

    useEffect(() => {
        invoke('mark_tutorial_opened').catch((e) => console.error('Failed to mark the tutorial as opened:', e));
    }, []);

    const finish = async () => {
        try {
            await markTutorialCompleted();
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
                    {t('Dictate each command shown: the next one appears once Plumed has heard it.')}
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
