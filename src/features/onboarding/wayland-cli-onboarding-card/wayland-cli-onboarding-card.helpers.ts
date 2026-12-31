import { appImageShortcutCommand, PLUMED_SHORTCUT_OPTIONS, shortcutCommand } from '@/utils/plumed-cli';

export const WAYLAND_CLI_SETUP_COMMAND = shortcutCommand(PLUMED_SHORTCUT_OPTIONS.transcription);
export const WAYLAND_APPIMAGE_SETUP_COMMAND = appImageShortcutCommand(PLUMED_SHORTCUT_OPTIONS.transcription);

export const DEFAULT_SHORTCUT_PATH = 'Settings → Keyboard → Keyboard Shortcuts';

export const DESKTOP_ENV_SHORTCUT_PATH: Record<string, string> = {
    gnome: 'Settings → Keyboard → Keyboard Shortcuts',
    kde: 'System Settings → Shortcuts → Custom Shortcuts',
    cinnamon: 'System Settings → Keyboard → Shortcuts → Custom Shortcuts',
    xfce: 'Settings → Keyboard → Application Shortcuts',
    mate: 'System → Preferences → Keyboard Shortcuts',
};
