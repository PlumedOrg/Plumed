import { ReactNode, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { useTranslation } from '@/i18n';
import { ListOverlay, ListPage, TextTemplate } from '@/features/corrections/corrections.types';
import { useListOverlay } from '@/features/corrections/hooks/use-list-overlay';
import { setEntryEnabled } from '@/features/corrections/overlay-list/overlay-list.helpers';
import { useDebouncedInvoke } from '@/features/personalize/medical-rules/hooks/use-debounced-invoke';
import { TEMPLATE_TRIGGER } from './tutorial.data';
import { logError } from '@/components/lib/log';

const EMPTY_PAGE: ListPage<TextTemplate> = { total: 0, entries: [] };

/**
 * Plumed fork (written with Claude Code): the bundled text template the
 * tutorial shows. Bundled templates start off, so while neither it nor an
 * edited copy is on, the step turns the bundled one on (once, and says so).
 * `children` shows the spoken example.
 */
export const TutorialTemplate = ({ children }: { children: ReactNode }) => {
    const { t } = useTranslation();
    const { overlay, saveOverlay } = useListOverlay<TextTemplate>(
        'get_text_template_overlay',
        'set_text_template_overlay'
    );
    // Refreshed with the overlay, so it shows as on once it is turned on.
    const page = useDebouncedInvoke(
        'search_text_templates',
        { query: TEMPLATE_TRIGGER, offset: 0, limit: 10 },
        EMPTY_PAGE,
        overlay
    );
    const bundled = page.entries.find((view) => view.origin === 'bundled');
    const isOn = page.entries.some((view) => view.enabled && view.entry.trigger === TEMPLATE_TRIGGER);
    const [turnedOn, setTurnedOn] = useState(false);
    const tried = useRef(false);

    useEffect(() => {
        if (bundled === undefined || isOn || tried.current) return;
        tried.current = true;
        // Read again rather than `overlay`, which may still be loading: saving
        // the empty one would drop the user's own templates.
        invoke<ListOverlay<TextTemplate>>('get_text_template_overlay')
            .then((current) => saveOverlay(setEntryEnabled(current, bundled.key, true)))
            .then(setTurnedOn)
            .catch((e: unknown) => logError('Failed to turn on the tutorial template', e));
    }, [bundled, isOn, saveOverlay]);

    return (
        <div className="space-y-2">
            {children}
            {turnedOn && (
                <p className="text-sm text-muted-foreground" data-testid="tutorial-template-on">
                    {t('Turned on for this step. You can turn it off in Corrections, Text templates.')}
                </p>
            )}
        </div>
    );
};
