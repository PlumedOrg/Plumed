import { ReactNode, useEffect, useRef, useState } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { CircleCheck, ExternalLink, FolderOpen, Loader2 } from 'lucide-react';
import { Button } from '@/components/button';
import { ErrorLines } from '@/components/error-lines';
import { useTranslation } from '@/i18n';
import { linkFileName } from '../offline-update.helpers';
import { logError } from '@/components/lib/log';

const openLink = (url: string) => {
    openUrl(url).catch((e: unknown) => logError('Failed to open the download link', e));
};

interface OfflineRowProps {
    title: string;
    /** The files to download with the browser, one link each. */
    links: string[];
    /** Scrolled to and highlighted when the window opens. */
    focused: boolean;
    /** The picker(s) and install button. */
    children: ReactNode;
    /** Why the last install failed. */
    error?: { title: string; detail?: string } | null;
    /** Shown once the last install worked. */
    installed?: boolean;
    'data-testid': string;
}

// Plumed fork (written with Claude Code): one thing to update offline (models,
// rules, app): its download links, then what picks the downloaded files.
export const OfflineRow = ({
    title,
    links,
    focused,
    children,
    error,
    installed = false,
    'data-testid': testId,
}: OfflineRowProps) => {
    const { t } = useTranslation();
    const ref = useRef<HTMLElement>(null);

    useEffect(() => {
        if (focused) {
            ref.current?.scrollIntoView({ block: 'nearest' });
        }
    }, [focused]);

    return (
        <section
            ref={ref}
            className={`space-y-3 rounded-md border p-3 ${focused ? 'border-primary' : 'border-border'}`}
            aria-label={title}
            data-testid={testId}
        >
            <h3 className="font-semibold">{title}</h3>
            <div className="space-y-1">
                <p className="text-sm">{t('1. Download these files with your browser:')}</p>
                <div className="flex flex-wrap gap-x-3 gap-y-1">
                    {links.map((url) => (
                        <button
                            key={url}
                            type="button"
                            className="inline-flex items-center gap-1 text-sm text-primary underline underline-offset-2 break-all cursor-pointer"
                            onClick={() => openLink(url)}
                            title={url}
                        >
                            <ExternalLink className="w-3 h-3 flex-shrink-0" aria-hidden />
                            {linkFileName(url)}
                        </button>
                    ))}
                </div>
                {links.length > 1 && (
                    <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => links.forEach(openLink)}
                        data-testid={`${testId}-open-all`}
                    >
                        <ExternalLink />
                        {t('Open all')}
                    </Button>
                )}
            </div>
            <div className="space-y-2">
                <p className="text-sm">{t('2. Choose the downloaded files:')}</p>
                {children}
            </div>
            {error != null && <ErrorLines {...error} data-testid={`${testId}-error`} />}
            {installed && error == null && (
                <p className="flex items-center gap-2 text-sm text-green-500" data-testid={`${testId}-installed`}>
                    <CircleCheck className="w-4 h-4" aria-hidden />
                    {t('Installed.')}
                </p>
            )}
        </section>
    );
};

interface PickFilesButtonProps {
    /** Asks for the files and installs them; resolves once done. */
    onPick: () => Promise<void>;
    'data-testid': string;
}

/** Picks several downloaded files at once and installs them, with a spinner meanwhile. */
export const PickFilesButton = ({ onPick, 'data-testid': testId }: PickFilesButtonProps) => {
    const { t } = useTranslation();
    const [installing, setInstalling] = useState(false);

    const pick = async () => {
        setInstalling(true);
        try {
            await onPick();
        } finally {
            setInstalling(false);
        }
    };

    return (
        <Button variant="secondary" size="sm" disabled={installing} onClick={() => void pick()} data-testid={testId}>
            {installing ? <Loader2 className="animate-spin" /> : <FolderOpen />}
            {t('Choose the files')}
        </Button>
    );
};
