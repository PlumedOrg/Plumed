import { Typography } from '@/components/typography';
import { SettingsUI } from '@/components/settings-ui';
import { Page } from '@/components/page';
import { OverlaySettings } from './overlay-settings/overlay-settings';
import { StartOnBootSettings } from './start-on-boot-settings/start-on-boot-settings';
import { DockSettings } from './dock-settings/dock-settings';
import { isMac, isWindows } from '@/utils/os';
import { CopyToClipboardSettings } from './copy-to-clipboard-settings/copy-to-clipboard-settings';
import { PasteMethodSettings } from './paste-method-settings/paste-method-settings';
import { AutoInsertSettings } from './auto-insert-settings/auto-insert-settings';
import { HistorySettings } from './history-settings/history-settings';
import { LanguageSettings } from './language-settings/language-settings';
import { TutorialSettings } from './tutorial-settings/tutorial-settings';
import { InstitutionModeCard } from '@/features/admin-policy/institution-mode-card/institution-mode-card';
import { ThemeSettings } from './theme-settings/theme-settings';
import { SoundSettings } from './sound-settings/sound-settings';
import { MicSettings } from './mic-settings/mic-settings';
import { LowerOutputSettings } from './lower-output-settings/lower-output-settings';
import { useTranslation } from '@/i18n';
import { RecordModeSettings } from '@/features/settings/system/record-mode-settings/record-mode-settings.tsx';
import { LogLevelSettings } from './log-level-settings/log-level-settings';
import { KeepRecordingsSettings } from './keep-recordings-settings/keep-recordings-settings';
import { ShortenPausesSettings } from './shorten-pauses-settings/shorten-pauses-settings';
import { SpeechMikeSettings } from './speechmike-settings/speechmike-settings';
import { ShortDictationContextSettings } from './short-dictation-context-settings/short-dictation-context-settings';
import { SlowDownAudioSettings } from './slow-down-audio-settings/slow-down-audio-settings';
import { BlockCliImportSettings } from './block-cli-import-settings/block-cli-import-settings';
import { DecodingDetailsSettings } from './decoding-details-settings/decoding-details-settings';
import { LocalApiSettings } from './local-api-settings/local-api-settings';
import { OnlineSettings } from './online-settings/online-settings';
import {
    ArrowDownUp,
    AudioLines,
    Brain,
    CircleHelp,
    Globe,
    Info,
    Keyboard,
    Monitor,
    ScrollText,
    Search,
    Settings,
    Wrench,
    type LucideIcon,
} from 'lucide-react';
import { ReactNode, useState } from 'react';
import { Input } from '@/components/input';
import { SettingsSearchResults, type SearchableTab } from '@/features/settings/settings-search/settings-search-results';
import { LogsSettings } from './logs-settings/logs-settings';
import { About } from '@/features/about/about';
import { Faq } from '@/features/faq/faq';
import { ImportExport } from '@/features/settings/import-export/import-export';
import { ModelSettings } from '@/features/model/model-settings/model-settings';
import { useLocation, useNavigate } from '@tanstack/react-router';
import { Tabs } from '@/components/tabs';
import { pickTabFromHash } from '@/components/tabs.helpers';
import { Shortcuts } from '@/features/settings/shortcuts/shortcuts';
import { useAdminPolicy } from '@/features/admin-policy/hooks/use-admin-policy';
import { allowsSpeechMike, hidesSettingsTab } from '@/features/admin-policy/admin-policy.helpers';

// Plumed fork (written with Claude Code): the Settings page (once "System"), its
// sections are tabs. "Audio" holds how the recording is prepared for the model. "Model" picks the speech model. "Online" holds every setting
// that reaches the network. Then import / export, the FAQ (bundled website FAQ), About, and Logs last (the log file as it is written). The URL hash selects the tab. A search box above
// the tabs shows every tab at once, filtered to the entries matching (settings-search/).
const SYSTEM_TABS = [
    'general',
    'shortcuts',
    'audio',
    'online',
    'model',
    'overlay',
    'import-export',
    'advanced',
    'faq',
    'about',
    'logs',
] as const;
type SystemTab = (typeof SYSTEM_TABS)[number];

export const System = () => {
    const { t } = useTranslation();
    const { hash } = useLocation();
    const navigate = useNavigate();
    const policy = useAdminPolicy();
    const [query, setQuery] = useState('');
    const tabs = useSystemTabs().filter((tab) => !hidesSettingsTab(policy, tab.value));
    // Plumed fork: tabs the administrator's policy.json hides are left out.
    const activeTab = pickTabFromHash(
        hash,
        tabs.map((tab) => tab.value),
        'general'
    );
    const selectTab = (tab: SystemTab) => void navigate({ to: '/settings', hash: tab, replace: true });
    const openFromSearch = (tab: SystemTab) => {
        setQuery('');
        selectTab(tab);
    };
    return (
        <main>
            <div className="space-y-8">
                <Page.Header>
                    <Typography.MainTitle data-testid="settings-title">{t('Settings')}</Typography.MainTitle>
                    <Typography.Paragraph className="text-muted-foreground">
                        {t("Adjust system preferences to control Murmure's behavior at startup and more.")}
                    </Typography.Paragraph>
                </Page.Header>

                <div className="relative">
                    <Search className="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2" />
                    <Input
                        type="search"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder={t('Search the settings')}
                        aria-label={t('Search the settings')}
                        className="pl-9"
                    />
                </div>

                {query.trim().length > 0 ? (
                    <SettingsSearchResults
                        query={query}
                        tabs={tabs.filter((tab) => !UNSEARCHED_TABS.includes(tab.value))}
                        onOpenTab={openFromSearch}
                    />
                ) : (
                    <Tabs value={activeTab} onValueChange={selectTab} tabs={tabs}>
                        {tabs.find((tab) => tab.value === activeTab)?.content}
                    </Tabs>
                )}
            </div>
        </main>
    );
};

// The Logs tab shows the log file, not settings: searching it would match log lines.
const UNSEARCHED_TABS: readonly SystemTab[] = ['logs'];

// Every tab with its content, in SYSTEM_TABS order, shared by the tab view and the search results.
const useSystemTabs = (): SearchableTab<SystemTab>[] => {
    const { t } = useTranslation();
    const policy = useAdminPolicy();
    const content: Record<SystemTab, ReactNode> = {
        general: (
            <SettingsUI.Container>
                <InstitutionModeCard />
                <SettingsUI.Separator />
                <TutorialSettings />
                <SettingsUI.Separator />
                <LanguageSettings />
                <SettingsUI.Separator />
                <ThemeSettings />
                <SettingsUI.Separator />
                <MicSettings />
                <SettingsUI.Separator />
                <RecordModeSettings />
                <SettingsUI.Separator />
                <PasteMethodSettings />
                <SettingsUI.Separator />
                <AutoInsertSettings />
                <SettingsUI.Separator />
                <StartOnBootSettings />
                {isWindows && allowsSpeechMike(policy) && (
                    <>
                        <SettingsUI.Separator />
                        <SpeechMikeSettings />
                    </>
                )}
                {isMac && (
                    <>
                        <SettingsUI.Separator />
                        <DockSettings />
                    </>
                )}
                <SettingsUI.Separator />
                <HistorySettings />
                <SettingsUI.Separator />
                <SoundSettings />
            </SettingsUI.Container>
        ),
        shortcuts: <Shortcuts />,
        audio: (
            <SettingsUI.Container>
                <SlowDownAudioSettings />
                <SettingsUI.Separator />
                <ShortenPausesSettings />
                <SettingsUI.Separator />
                <ShortDictationContextSettings />
                <SettingsUI.Separator />
                <LowerOutputSettings />
            </SettingsUI.Container>
        ),
        online: <OnlineSettings />,
        model: <ModelSettings />,
        overlay: (
            <SettingsUI.Container>
                <OverlaySettings />
            </SettingsUI.Container>
        ),
        'import-export': <ImportExport />,
        advanced: (
            <SettingsUI.Container>
                <LogLevelSettings />
                <SettingsUI.Separator />
                <KeepRecordingsSettings />
                <SettingsUI.Separator />
                <CopyToClipboardSettings />
                <SettingsUI.Separator />
                <BlockCliImportSettings />
                <SettingsUI.Separator />
                <DecodingDetailsSettings />
                <SettingsUI.Separator />
                <LocalApiSettings />
            </SettingsUI.Container>
        ),
        faq: <Faq />,
        about: <About />,
        logs: <LogsSettings />,
    };
    const labels: Record<SystemTab, [string, LucideIcon]> = {
        general: [t('General'), Settings],
        shortcuts: [t('Shortcuts'), Keyboard],
        audio: [t('Audio'), AudioLines],
        online: [t('Online'), Globe],
        model: [t('Model'), Brain],
        overlay: [t('Overlay'), Monitor],
        'import-export': [t('Import / Export'), ArrowDownUp],
        advanced: [t('Advanced'), Wrench],
        faq: [t('FAQ'), CircleHelp],
        about: [t('About'), Info],
        logs: [t('Logs'), ScrollText],
    };
    return SYSTEM_TABS.map((value) => ({
        value,
        label: labels[value][0],
        icon: labels[value][1],
        content: content[value],
    }));
};
