import { appLogDir } from '@tauri-apps/api/path';
import { revealItemInDir } from '@tauri-apps/plugin-opener';

/** Shows the log folder in the file manager (Settings > Advanced and Settings > Logs). */
export const revealLogFolder = async () => {
    await revealItemInDir(await appLogDir());
};
