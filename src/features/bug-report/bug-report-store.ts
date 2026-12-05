import { createOpenStore } from '@/utils/open-store';

// Plumed fork (written with Claude Code): whether the bug report dialog is
// open. The dialog is mounted once (in the sidebar); any failure message can
// open it with `openBugReport()`, even from inside another dialog.

const store = createOpenStore();

export const setBugReportOpen = store.setOpen;

export const openBugReport = () => setBugReportOpen(true);

export const useBugReportOpen = store.useOpen;
