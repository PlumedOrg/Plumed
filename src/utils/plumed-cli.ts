export const PLUMED_SHORTCUT_OPTIONS = {
    transcription: '--transcription',
    pasteLast: '--paste-last',
    cancel: '--cancel',
} as const;

export type PlumedShortcutOption = (typeof PLUMED_SHORTCUT_OPTIONS)[keyof typeof PLUMED_SHORTCUT_OPTIONS];

// A fictional example, not a detected runtime path. Inside an AppImage,
// current_exe and argv[0] can point into its extracted cache instead.
export const APPIMAGE_PATH_EXAMPLE = '/home/alice/Downloads/Plumed_amd64.AppImage';

export const shortcutCommand = (option: PlumedShortcutOption, executable = 'plumed') => `${executable} ${option}`;

export const appImageShortcutCommand = (option: PlumedShortcutOption) => shortcutCommand(option, APPIMAGE_PATH_EXAMPLE);
