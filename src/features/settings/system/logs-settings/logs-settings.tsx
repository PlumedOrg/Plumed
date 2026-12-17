// Plumed fork (written with Claude Code): Settings > Logs, the log file as it is
// written (polled every second), colored by level, with filters, export, open and clear.
import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { save } from '@tauri-apps/plugin-dialog';
import { toast } from 'react-toastify';
import { Download, FileText, FolderOpen, Trash2 } from 'lucide-react';
import { Button } from '@/components/button';
import { Input } from '@/components/input';
import { Switch } from '@/components/switch';
import { Page } from '@/components/page';
import {
    Dialog,
    DialogClose,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/dialog';
import { useTranslation } from '@/i18n';
import { LogLevelWarning } from '@/features/log-level-warning/log-level-warning';
import { revealLogFolder } from '@/utils/log-folder';
import { useLogLines } from './hooks/use-log-lines';
import { filterEntries, LEVEL_COLORS, LOG_LEVELS, LogLevel, shortTarget } from './logs.helpers';
import { logError } from '@/components/lib/log';

/** Distance from the bottom (px) under which the view keeps following new lines. */
const FOLLOW_MARGIN = 40;

export const LogsSettings = () => {
    const { t } = useTranslation();
    const { entries, error, clear } = useLogLines();
    const [levels, setLevels] = useState<ReadonlySet<LogLevel>>(() => new Set(LOG_LEVELS));
    const [query, setQuery] = useState('');
    const [follow, setFollow] = useState(true);
    const [confirmClear, setConfirmClear] = useState(false);
    const box = useRef<HTMLDivElement>(null);

    const shown = useMemo(() => filterEntries(entries, levels, query), [entries, levels, query]);

    useEffect(() => {
        if (follow && box.current != null) {
            box.current.scrollTop = box.current.scrollHeight;
        }
    }, [shown, follow]);

    const toggleLevel = (level: LogLevel) =>
        setLevels((previous) => {
            const next = new Set(previous);
            if (next.has(level)) {
                next.delete(level);
            } else {
                next.add(level);
            }
            return next;
        });

    const handleScroll = () => {
        const element = box.current;
        if (element != null) {
            setFollow(element.scrollHeight - element.scrollTop - element.clientHeight < FOLLOW_MARGIN);
        }
    };

    const handleExport = async () => {
        try {
            const filePath = await save({
                title: t('Export the log'),
                filters: [{ name: 'Log', extensions: ['log', 'txt'] }],
                defaultPath: `plumed-${new Date().toISOString().slice(0, 10)}.log`,
            });
            if (filePath == null) {
                return;
            }
            await invoke('export_log', { filePath });
            toast.success(t('Log exported'), { autoClose: 2000 });
        } catch (e: unknown) {
            toast.error(`${t('Could not export the log')}: ${String(e)}`);
        }
    };

    const handleOpenFile = async () => {
        try {
            await invoke('open_log_file');
        } catch (e: unknown) {
            toast.error(`${t('Could not open the log file')}: ${String(e)}`);
        }
    };

    const handleOpenFolder = async () => {
        try {
            await revealLogFolder();
        } catch (e: unknown) {
            logError('Failed to open log folder', e);
            toast.error(t('Failed to open log folder'));
        }
    };

    const handleClear = async () => {
        try {
            await clear();
            setConfirmClear(false);
        } catch (e: unknown) {
            toast.error(`${t('Could not clear the log')}: ${String(e)}`);
        }
    };

    return (
        <div className="space-y-4" data-testid="logs-settings">
            <LogLevelWarning />
            <div className="flex flex-wrap items-center gap-2">
                <Button variant="subtle" size="sm" onClick={() => void handleExport()}>
                    <Download className="w-4 h-4" />
                    {t('Export')}
                </Button>
                <Button variant="subtle" size="sm" onClick={() => void handleOpenFile()}>
                    <FileText className="w-4 h-4" />
                    {t('Open the file')}
                </Button>
                <Button variant="subtle" size="sm" onClick={() => void handleOpenFolder()}>
                    <FolderOpen className="w-4 h-4" />
                    {t('Open the folder')}
                </Button>
                <Button variant="destructive" size="sm" onClick={() => setConfirmClear(true)}>
                    <Trash2 className="w-4 h-4" />
                    {t('Clear')}
                </Button>
            </div>
            <div className="flex flex-wrap items-center gap-2">
                {LOG_LEVELS.map((level) => (
                    <Button
                        key={level}
                        variant={levels.has(level) ? 'secondary' : 'ghost'}
                        size="sm"
                        aria-pressed={levels.has(level)}
                        onClick={() => toggleLevel(level)}
                        className={`font-mono ${levels.has(level) ? LEVEL_COLORS[level] : 'line-through'}`}
                    >
                        {level}
                    </Button>
                ))}
                <Input
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                    placeholder={t('Filter the lines')}
                    aria-label={t('Filter the lines')}
                    className="w-56"
                />
                <label className="flex items-center gap-2 text-sm ml-auto">
                    <Switch checked={follow} onCheckedChange={setFollow} />
                    {t('Follow new lines')}
                </label>
            </div>
            {error != null && <p className="text-sm text-red-400">{`${t('Could not read the log')}: ${error}`}</p>}
            <div
                ref={box}
                onScroll={handleScroll}
                className="h-[calc(100vh-24rem)] min-h-64 overflow-auto rounded-md border border-border bg-background p-2 font-mono text-xs"
                role="log"
                aria-live="off"
            >
                {shown.length === 0 && <p className="p-2">{t('No log lines.')}</p>}
                {shown.map((entry) => (
                    <div key={entry.id} className="whitespace-pre-wrap break-all leading-5">
                        {entry.level != null && (
                            <>
                                <span>{`${entry.date} ${entry.time} `}</span>
                                <span className={`font-bold ${LEVEL_COLORS[entry.level]}`}>
                                    {entry.level.padEnd(5)}
                                </span>
                                <span className="text-sky-200">{` ${shortTarget(entry.target)} `}</span>
                            </>
                        )}
                        <span>{entry.message}</span>
                    </div>
                ))}
            </div>
            <p className="text-xs">
                {t('{{shown}} of {{total}} lines shown', { shown: shown.length, total: entries.length })}
            </p>
            <Dialog open={confirmClear} onOpenChange={setConfirmClear}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>{t('Clear the log?')}</DialogTitle>
                        <DialogDescription>
                            {t(
                                'Every line of the log file is deleted. Export it first if you want to attach it to a bug report.'
                            )}
                        </DialogDescription>
                    </DialogHeader>
                    <DialogFooter>
                        <DialogClose asChild>
                            <Page.SecondaryButton>{t('Cancel')}</Page.SecondaryButton>
                        </DialogClose>
                        <Button variant="destructive" onClick={() => void handleClear()}>
                            {t('Clear')}
                        </Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </div>
    );
};
