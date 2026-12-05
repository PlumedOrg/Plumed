// Plumed fork (written with Claude Code): links of the offline update window.

/**
 * The file a download link gives, for example "config.json" for
 * "https://huggingface.co/<repo>/resolve/<rev>/config.json?download=true".
 */
export const linkFileName = (url: string): string => {
    try {
        const segments = new URL(url).pathname.split('/').filter((segment) => segment.length > 0);
        return decodeURIComponent(segments[segments.length - 1] ?? url);
    } catch {
        return url;
    }
};

/**
 * The app files to download: the installer the last check offered and its
 * signature (published next to it as "<installer>.sig"), else the latest
 * release page, where the user picks them.
 */
export const appOfflineLinks = (installerUrl: string | null, latestReleaseUrl: string): string[] =>
    installerUrl == null ? [latestReleaseUrl] : [installerUrl, `${installerUrl}.sig`];
