// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { Info, Settings } from 'lucide-react';
import { SettingsUI } from '@/components/settings-ui';
import { SettingsSearchResults, type SearchableTab } from './settings-search-results';

vi.mock('@/i18n', () => ({
    useTranslation: () => ({
        t: (key: string, values?: Record<string, string>) =>
            key.replace(/\{\{(\w+)\}\}/g, (_, name: string) => values?.[name] ?? ''),
    }),
}));

afterEach(cleanup);

// Tailwind hides [hidden] elements; jsdom has no stylesheet, so check the attribute.
const shown = (element: HTMLElement) => element.closest('[hidden]') == null;

const TABS: SearchableTab<'general' | 'about'>[] = [
    {
        value: 'general',
        label: 'Général',
        icon: Settings,
        content: (
            <SettingsUI.Container>
                <SettingsUI.Item>Microphone</SettingsUI.Item>
                <SettingsUI.Separator />
                <SettingsUI.Item>Méthode de collage</SettingsUI.Item>
            </SettingsUI.Container>
        ),
    },
    { value: 'about', label: 'À propos', icon: Info, content: <p>Version de Plumed</p> },
];

describe('SettingsSearchResults', () => {
    it('shows only the matching entries, under their tab', () => {
        render(<SettingsSearchResults query="methode" tabs={TABS} onOpenTab={() => undefined} />);
        expect(shown(screen.getByText('Méthode de collage'))).toBe(true);
        expect(shown(screen.getByText('Microphone'))).toBe(false);
        expect(shown(screen.getByRole('button', { name: 'Open the Général tab' }))).toBe(true);
        expect(shown(screen.getByText('Version de Plumed'))).toBe(false);
        expect(screen.queryByRole('status')).toBeNull();
    });

    it('says when nothing matches', () => {
        render(<SettingsSearchResults query="xyz" tabs={TABS} onOpenTab={() => undefined} />);
        expect(screen.getByRole('status').textContent).toBe('No setting matches "xyz".');
    });

    it('opens the tab of a result', () => {
        const onOpenTab = vi.fn();
        render(<SettingsSearchResults query="version" tabs={TABS} onOpenTab={onOpenTab} />);
        fireEvent.click(screen.getByRole('button', { name: 'Open the À propos tab' }));
        expect(onOpenTab).toHaveBeenCalledWith('about');
    });
});
