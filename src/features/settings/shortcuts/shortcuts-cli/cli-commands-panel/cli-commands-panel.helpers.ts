import { PLUMED_DOCS_URL } from '@/utils/plumed-links';
import { appImageShortcutCommand, PLUMED_SHORTCUT_OPTIONS, shortcutCommand } from '@/utils/plumed-cli';

export interface CliCommandDescriptor {
    id: string;
    label: string;
    command: string;
}

// New CLI flags must be added to PLUMED_SHORTCUT_OPTIONS AND in the Rust `CliCommand` enum and tauri.conf.json.
export const CLI_COMMANDS: CliCommandDescriptor[] = [
    {
        id: 'transcription',
        label: 'Toggle transcription',
        command: shortcutCommand(PLUMED_SHORTCUT_OPTIONS.transcription),
    },
    {
        id: 'paste-last',
        label: 'Paste last transcript',
        command: shortcutCommand(PLUMED_SHORTCUT_OPTIONS.pasteLast),
    },
    { id: 'cancel', label: 'Cancel recording', command: shortcutCommand(PLUMED_SHORTCUT_OPTIONS.cancel) },
];

export const APPIMAGE_CLI_EXAMPLE = appImageShortcutCommand(PLUMED_SHORTCUT_OPTIONS.transcription);

/** The Wayland section of the dictation doc: how to bind the commands in the desktop settings. */
export const CLI_DOC_URL = `${PLUMED_DOCS_URL}/fonctionnalites/dictee/#sous-linux-avec-wayland`;
