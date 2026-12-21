import { createOpenStore } from '@/utils/open-store';

// Plumed fork (written with Claude Code): whether the user asked for the
// update popup (sidebar "Update available" button). Shows it even after "Not
// now" or "Skip this version", which only stop it from opening by itself.

const store = createOpenStore();

export const setAppUpdateDialogRequested = store.setOpen;

export const openAppUpdateDialog = () => setAppUpdateDialogRequested(true);

export const useAppUpdateDialogRequested = store.useOpen;
