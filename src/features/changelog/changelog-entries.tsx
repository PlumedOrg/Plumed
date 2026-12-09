import { ChangelogText } from '@/components/changelog-text';
import { ChangelogEntry } from './changelog.helpers';

// Plumed fork (written with Claude Code): the release notes of several
// versions, newest first, shared by the "What's new" and app update dialogs.

export const ChangelogEntries = ({ entries }: { entries: ChangelogEntry[] }) => (
    <div className="space-y-6">
        {entries.map((entry) => (
            <ChangelogText key={entry.version} markdown={entry.markdown} />
        ))}
    </div>
);
