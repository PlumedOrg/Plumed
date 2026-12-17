import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { MedicalRuleEdit } from '../types';
import { logError } from '@/components/lib/log';

/** Patterns of the saved edits whose rule the medical rules in use no longer has (after a data update). */
export const useOrphanedEdits = (edits: MedicalRuleEdit[]) => {
    const [orphaned, setOrphaned] = useState<Set<string>>(new Set());

    useEffect(() => {
        invoke<string[]>('get_orphaned_medical_rule_edits')
            .then((patterns) => setOrphaned(new Set(patterns)))
            .catch((error: unknown) => logError('Failed to check medical rule edits', error));
    }, [edits]);

    return orphaned;
};
