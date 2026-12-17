import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { logError } from '@/components/lib/log';

/** A backend command giving download links, for example `get_model_download_links` for one variant. */
export interface LinksRequest {
    command: string;
    args: Record<string, unknown>;
}

// Plumed fork (written with Claude Code): the download links of a row of the
// offline update window, every request's links one after the other.
export const useDownloadLinks = (requests: LinksRequest[]): string[] => {
    const [links, setLinks] = useState<string[]>([]);
    // The requests are rebuilt on every render: compare their content.
    const key = JSON.stringify(requests);

    useEffect(() => {
        let live = true;
        const parsed = JSON.parse(key) as LinksRequest[];
        Promise.all(parsed.map(({ command, args }) => invoke<string[]>(command, args)))
            .then((lists) => {
                if (live) {
                    setLinks(lists.flat());
                }
            })
            .catch((e: unknown) => logError('Failed to get the download links', e));
        return () => {
            live = false;
        };
    }, [key]);

    return links;
};
