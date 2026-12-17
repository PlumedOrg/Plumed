import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { BugReport } from '../bug-report.helpers';
import { logError } from '@/components/lib/log';

/**
 * Gathers the debug information each time `open` turns true (the connection
 * tests take up to about 10 s), so a reopened dialog shows fresh results.
 */
export const useBugReport = (open: boolean) => {
    const [report, setReport] = useState<BugReport | null>(null);
    const [failed, setFailed] = useState(false);

    useEffect(() => {
        if (!open) return;
        let cancelled = false;
        setReport(null);
        setFailed(false);
        invoke<BugReport>('get_bug_report')
            .then((r) => {
                if (!cancelled) setReport(r);
            })
            .catch((e: unknown) => {
                logError('Failed to gather the debug information', e);
                if (!cancelled) setFailed(true);
            });
        return () => {
            cancelled = true;
        };
    }, [open]);

    return { report, failed };
};
