import { open } from '@tauri-apps/plugin-dialog';

/** The formats the Rust side decodes (rodio, see `audio::helpers::open_audio_file`). */
const AUDIO_EXTENSIONS = ['wav', 'mp3', 'm4a', 'mp4', 'aac', 'flac', 'ogg'];

/** Plumed fork: asks for one audio file, `null` when cancelled. `filterName` is the translated "Audio". */
export const pickAudioFile = async (filterName: string): Promise<string | null> => {
    const path = await open({ multiple: false, filters: [{ name: filterName, extensions: AUDIO_EXTENSIONS }] });
    return typeof path === 'string' ? path : null;
};
