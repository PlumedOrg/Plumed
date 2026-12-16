import { ReactNode, useCallback, useLayoutEffect, useRef, useState } from 'react';
import { ArrowRight, type LucideIcon } from 'lucide-react';
import { Typography } from '@/components/typography';
import type { TabItem } from '@/components/tabs';
import { useTranslation } from '@/i18n';
import { filterSearchUnits } from './settings-search.helpers';

// Plumed fork (written with Claude Code): while a search is typed, Settings
// shows every searchable tab at once, each filtered down to the entries
// matching the query (live controls, usable from the results).

export interface SearchableTab<T extends string> extends TabItem<T> {
    icon: LucideIcon;
    content: ReactNode;
}

interface SettingsSearchResultsProps<T extends string> {
    query: string;
    tabs: SearchableTab<T>[];
    onOpenTab: (tab: T) => void;
}

export const SettingsSearchResults = <T extends string>({ query, tabs, onOpenTab }: SettingsSearchResultsProps<T>) => {
    const { t } = useTranslation();
    const [counts, setCounts] = useState<Partial<Record<T, number>>>({});
    const report = useCallback(
        (tab: T, count: number) =>
            setCounts((previous) => (previous[tab] === count ? previous : { ...previous, [tab]: count })),
        []
    );
    const nothingMatches = tabs.every((tab) => counts[tab.value] === 0);
    return (
        <div className="space-y-6" data-testid="settings-search-results">
            {nothingMatches && (
                <Typography.Paragraph role="status">
                    {t('No setting matches "{{query}}".', { query })}
                </Typography.Paragraph>
            )}
            {tabs.map((tab) => (
                <TabResults key={tab.value} tab={tab} query={query} onCount={report} onOpen={onOpenTab} />
            ))}
        </div>
    );
};

interface TabResultsProps<T extends string> {
    tab: SearchableTab<T>;
    query: string;
    onCount: (tab: T, count: number) => void;
    onOpen: (tab: T) => void;
}

const TabResults = <T extends string>({ tab, query, onCount, onOpen }: TabResultsProps<T>) => {
    const { t } = useTranslation();
    const contentRef = useRef<HTMLDivElement>(null);
    const [count, setCount] = useState<number | null>(null);
    // Filters before the first paint, and again whenever the tab's content
    // changes (data loaded after mounting, a row added): hiding only sets
    // attributes, which the observer ignores, so it cannot loop.
    useLayoutEffect(() => {
        const root = contentRef.current;
        if (root == null) return;
        const apply = () => {
            const matches = filterSearchUnits(root, query);
            setCount(matches);
            onCount(tab.value, matches);
        };
        apply();
        const observer = new MutationObserver(apply);
        observer.observe(root, { childList: true, subtree: true, characterData: true });
        return () => observer.disconnect();
    }, [query, tab.value, onCount]);
    return (
        <section hidden={count === 0} aria-label={tab.label} className="space-y-2">
            <button
                type="button"
                onClick={() => onOpen(tab.value)}
                aria-label={t('Open the {{tab}} tab', { tab: tab.label })}
                className="flex cursor-pointer items-center gap-2 font-medium text-sky-400 hover:text-sky-300"
            >
                <tab.icon className="h-4 w-4" />
                {tab.label}
                <ArrowRight className="h-4 w-4" />
            </button>
            {/* Literal class (Tailwind only sees literals): hides SEARCH_SEPARATOR lines. */}
            <div ref={contentRef} className="[&_[data-search-separator]]:hidden">
                {tab.content}
            </div>
        </section>
    );
};
