// Plumed fork (written with Claude Code): the shapes of the model commands
// and events (see src-tauri/src/model/manager.rs and download.rs).

export type ModelSource = 'hugging_face' | 'relay' | 'offline';

export interface ModelVariantStatus {
    id: string;
    family: string;
    name: string;
    /** A few English words, translated with `t`. */
    summary: string;
    /** Bytes. */
    size: number;
    /** False while the variant cannot run yet ("coming soon"). */
    available: boolean;
    /** Listed last with "(EXPERIMENTAL)"; choosing it shows a warning. */
    experimental: boolean;
    /** Where the installed copy came from, null when it is not installed. */
    installed: ModelSource | null;
    /** Bytes already on disk: a download to resume. */
    downloaded: number;
}

export interface ModelStatus {
    active: string | null;
    /** A development build uses the model of resources/: nothing to download. */
    dev: boolean;
    downloading: string | null;
    /** The variant to preselect, lighter on a machine with little RAM. */
    recommended: string;
    variants: ModelVariantStatus[];
    /** The administrator imposes the model folder: nothing to choose or download. */
    admin: boolean;
}

export interface ModelDownloadProgress {
    variant: string;
    downloaded: number;
    total: number;
    /** Bytes per second, smoothed. */
    speed: number;
    source: ModelSource;
}

export type ModelDownloadError =
    | { kind: 'network'; detail: string }
    | { kind: 'disk_space'; needed: number; available: number }
    | { kind: 'checksum'; file: string }
    | { kind: 'cancelled' }
    | { kind: 'busy' }
    | { kind: 'unavailable' }
    | { kind: 'io'; detail: string };

/** A model download running now (`get_model_downloads`, `model-downloads` event). */
export interface RunningModelDownload {
    variant: string;
    name: string;
    /** Bytes. */
    size: number;
    /** Null until the first bytes arrive. */
    progress: ModelDownloadProgress | null;
}

/** Why an offline install (files picked by the user) installed nothing. */
export type OfflineInstallError =
    | { kind: 'missing'; files: string[] }
    | { kind: 'busy' }
    | { kind: 'unavailable' }
    | { kind: 'io'; detail: string };
