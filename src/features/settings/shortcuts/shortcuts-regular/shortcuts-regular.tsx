import { Lightbulb } from 'lucide-react';
import { Typography } from '@/components/typography';
import { ShortcutButton } from './shortcut-button/shortcut-button';
import { SettingsUI } from '@/components/settings-ui';
import { formatKeys } from '@/components/render-keys';
import { useShortcut, SHORTCUT_CONFIGS } from '../hooks/use-shortcut';
import { useTranslation } from '@/i18n';
import {
    RecordMode,
    useRecordModeState,
} from '@/features/settings/system/record-mode-settings/hooks/use-record-mode-state';

interface RecordModeTexts {
    title: string;
    description: string;
    testId: string;
}

export const ShortcutsRegular = () => {
    const { t } = useTranslation();
    const { recordMode } = useRecordModeState();

    const {
        shortcut: recordShortcut,
        setShortcut: setRecordShortcut,
        resetShortcut: resetRecordShortcut,
        defaultShortcut: recordDefault,
    } = useShortcut(SHORTCUT_CONFIGS.record);

    const {
        shortcut: lastTranscriptShortcut,
        setShortcut: setLastTranscriptShortcut,
        resetShortcut: resetLastTranscriptShortcut,
        defaultShortcut: lastTranscriptDefault,
    } = useShortcut(SHORTCUT_CONFIGS.lastTranscript);

    const {
        shortcut: cancelShortcut,
        setShortcut: setCancelShortcut,
        resetShortcut: resetCancelShortcut,
        defaultShortcut: cancelDefault,
    } = useShortcut(SHORTCUT_CONFIGS.cancel);

    const recordTexts: Record<RecordMode, RecordModeTexts> = {
        push_to_talk: {
            title: t('Push to talk'),
            description: t('Hold to record, release to transcribe.'),
            testId: 'push-to-talk-button',
        },
        toggle_to_talk: {
            title: t('Toggle to talk'),
            description: t('Starts and stops the recording.'),
            testId: 'toggle-to-talk-button',
        },
        hold_or_toggle: {
            title: t('Hybrid (hold or press)'),
            description: t('Hybrid: hold for a quick dictation, or press briefly to keep recording hands-free.'),
            testId: 'hold-or-toggle-button',
        },
    };
    const { title: recordTitle, description: recordDescription, testId: recordTestId } = recordTexts[recordMode];

    const allShortcuts = [
        { id: 'record', name: recordTitle, value: recordShortcut },
        { id: 'lastTranscript', name: t('Paste last transcript'), value: lastTranscriptShortcut },
        { id: 'cancel', name: t('Cancel recording'), value: cancelShortcut },
    ];

    const othersOf = (id: string) =>
        allShortcuts.filter((entry) => entry.id !== id).map(({ name, value }) => ({ name, value }));

    return (
        <SettingsUI.Container data-testid="shortcuts-settings">
            <SettingsUI.Item>
                <SettingsUI.Description
                    className="flex-1 min-w-0"
                    factoryDefault={recordDefault == null ? null : formatKeys(recordDefault)}
                >
                    <Typography.Title>{recordTitle}</Typography.Title>
                    <Typography.Paragraph>{recordDescription}</Typography.Paragraph>
                </SettingsUI.Description>
                <ShortcutButton
                    keyName={recordTitle}
                    shortcut={recordShortcut}
                    saveShortcut={setRecordShortcut}
                    resetShortcut={resetRecordShortcut}
                    dataTestId={recordTestId}
                    existingShortcuts={othersOf('record')}
                />
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description
                    className="flex-1 min-w-0"
                    factoryDefault={lastTranscriptDefault == null ? null : formatKeys(lastTranscriptDefault)}
                >
                    <Typography.Title>{t('Paste last transcript')}</Typography.Title>
                    <Typography.Paragraph>{t('Pastes the last transcript.')}</Typography.Paragraph>
                    <div className="mt-2 flex items-start gap-2 rounded-md bg-muted/40 px-2.5 py-2 text-xs text-muted-foreground">
                        <Lightbulb className="w-4 h-4 mt-0.5 shrink-0 text-highlight-400" />
                        <span>{t('Useful when you forgot to select an input field when you started recording.')}</span>
                    </div>
                </SettingsUI.Description>
                <ShortcutButton
                    keyName={t('Paste last transcript')}
                    shortcut={lastTranscriptShortcut}
                    saveShortcut={setLastTranscriptShortcut}
                    resetShortcut={resetLastTranscriptShortcut}
                    dataTestId="paste-transcript-button"
                    existingShortcuts={othersOf('lastTranscript')}
                />
            </SettingsUI.Item>
            <SettingsUI.Separator />
            <SettingsUI.Item>
                <SettingsUI.Description
                    className="flex-1 min-w-0"
                    factoryDefault={cancelDefault == null ? null : formatKeys(cancelDefault)}
                >
                    <Typography.Title>{t('Cancel recording')}</Typography.Title>
                    <Typography.Paragraph>{t('Cancels the current recording.')}</Typography.Paragraph>
                </SettingsUI.Description>
                <ShortcutButton
                    keyName={t('Cancel recording')}
                    shortcut={cancelShortcut}
                    saveShortcut={setCancelShortcut}
                    resetShortcut={resetCancelShortcut}
                    dataTestId="cancel-recording-button"
                    existingShortcuts={othersOf('cancel')}
                />
            </SettingsUI.Item>
        </SettingsUI.Container>
    );
};
