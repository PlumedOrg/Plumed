import { createOpenStore } from '@/utils/open-store';

// Plumed fork (written with Claude Code): whether the offline app update
// dialog (mounted once, in the sidebar) is open, so a failure toast or the
// settings can open it.

const store = createOpenStore();

export const setOfflineAppUpdateOpen = store.setOpen;

export const openOfflineAppUpdate = () => setOfflineAppUpdateOpen(true);

export const useOfflineAppUpdateOpen = store.useOpen;
