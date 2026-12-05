import { PLUMED_NEW_ISSUE_URL } from '@/utils/plumed-links';

/** One connection test of `get_bug_report` (`bug_report::probes::Connection`). */
export interface Connection {
    host: string;
    ok: boolean;
    millis: number;
    error: string | null;
    /** Answered through Windows' own HTTP stack (proxy asking for a Windows login). */
    via_winhttp: boolean;
}

/** What `get_bug_report` returns. */
export interface BugReport {
    toml: string;
    connections: Connection[];
}

/** The issue form `.github/ISSUE_TEMPLATE/bug_report.yml`, its field ids prefilled by query parameters. */
const ISSUE_TEMPLATE = 'bug_report.yml';

/**
 * A new GitHub issue on the bug report form with the version and the debug
 * information (in the "Informations de débogage" field) already filled in. Blank issues are
 * disabled (`config.yml`), so the template must be named.
 */
export const newIssueUrl = (version: string, toml: string): string => {
    const params = new URLSearchParams({ template: ISSUE_TEMPLATE, version, debug: toml });
    return `${PLUMED_NEW_ISSUE_URL}?${params.toString()}`;
};
