import { createValueStore } from '@/utils/open-store';

// Plumed fork (written with Claude Code): what the offline update window
// (mounted once, in the sidebar) shows. Every failed download and the
// settings open it on their row.

/** A row of the window. */
export type OfflineRow = 'models' | 'rules' | 'app';

/** Models whose download failed, to install from files instead. */
export interface OfflineModels {
    variants: string[];
    onInstalled: () => void;
}

export interface OfflineRequest {
    /** The row scrolled to and highlighted. */
    focus: OfflineRow;
    /** The models row is shown only for a failed model download. */
    models?: OfflineModels;
    onRulesInstalled?: () => void;
}

const store = createValueStore<OfflineRequest | null>(null);

export const openOfflineUpdate = (request: OfflineRequest) => store.set(request);

export const closeOfflineUpdate = () => store.set(null);

/** The open request, null while the window is closed. */
export const useOfflineUpdateRequest = store.useValue;
