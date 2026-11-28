// Plumed fork (written with Claude Code): signed medical rules updates, see
// `src-tauri/src/medical/data_update.rs`.

/** Rust `SetKind`: the drug and medical term rules, or the dictation rules. */
export type MedicalDataSetKind = 'medical' | 'dictation';

/** Rust `SetVersion`: one version of one set. */
export interface MedicalDataSetVersion {
    kind: MedicalDataSetKind;
    version: string;
}

/** Rust `OfferPart`: one newer set found online. */
export interface MedicalDataOfferPart extends MedicalDataSetVersion {
    notes: string;
    file_count: number;
    total_size: number;
}

/** Every newer signed set found online (Rust `UpdateOffer`). */
export interface MedicalDataOffer {
    parts: MedicalDataOfferPart[];
}

/** The data in use after a download or a reset (Rust `DataChange`). */
export interface MedicalDataChange {
    version: string;
    dictation_version: string;
    orphaned_edits: number;
}

/** Rust `CheckReport`: the last check of this launch. */
export type MedicalDataCheckReport = { checked_at: number } & (
    | { outcome: 'up_to_date' }
    | { outcome: 'update_found'; found: MedicalDataSetVersion[] }
    | { outcome: 'failed'; error: string }
);

/** Rust `DataStatus`. */
export interface MedicalDataStatus {
    available: boolean;
    bundled_version: string;
    downloaded_version: string | null;
    dictation_bundled_version: string;
    dictation_downloaded_version: string | null;
    /** The startup check runs (the user agreed to it). */
    check_enabled: boolean;
    last_check: MedicalDataCheckReport | null;
}

/** Rust `SetError`: why downloaded files were refused. */
export type MedicalDataSetError =
    | { kind: 'missing_file'; name: string }
    | { kind: 'bad_signature'; detail: string }
    | { kind: 'invalid_manifest'; detail: string }
    | { kind: 'wrong_model'; model: string; expected: string }
    | { kind: 'app_too_old'; min_app_version: string }
    | { kind: 'not_newer'; version: string; active: string }
    | { kind: 'file_mismatch'; name: string }
    | { kind: 'other'; detail: string };

export interface MedicalDataProgress {
    downloaded: number;
    total: number;
}

/** Rust `FileDiff`: what an update changes in one file of the set. */
export interface MedicalDataFileDiff {
    name: string;
    added: number;
    removed: number;
    /** Capped samples, the counts stay exact. */
    added_samples: string[];
    removed_samples: string[];
}
