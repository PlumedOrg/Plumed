/** Single source of truth for Plumed's public project URLs. */
export const PLUMED_REPO_URL = 'https://github.com/PlumedOrg/Plumed';
export const PLUMED_RELEASES_URL = `${PLUMED_REPO_URL}/releases`;
export const PLUMED_LATEST_RELEASE_URL = `${PLUMED_RELEASES_URL}/latest`;
/** The signed medical rules sets (rules, sound-alike groups, vocabulary), see `src-tauri/medical-data/SOURCE.md`. */
export const PLUMED_MEDICAL_DATA_RELEASE_URL = `${PLUMED_RELEASES_URL}/tag/medical-data`;
/** The signed dictation rules sets (a newer `dictation_rules.csv`), same distribution as the medical rules. */
export const PLUMED_DICTATION_RULES_RELEASE_URL = `${PLUMED_RELEASES_URL}/tag/dictation-rules`;
export const PLUMED_NEW_ISSUE_URL = `${PLUMED_REPO_URL}/issues/new`;
/**
 * An address at plumed.fr, joined at run time so the public repository never
 * holds an address that crawlers harvest.
 */
const plumedAddress = (user: string): string => [user, 'plumed.fr'].join('@');
/** Where bug reports can be emailed instead of a GitHub issue (bug report dialog). */
export const PLUMED_BUG_EMAIL = plumedAddress('bug');
/** General contact address (About page; plumed.fr and the privacy policy spell it out). */
export const PLUMED_CONTACT_EMAIL = plumedAddress('contact');
/** The documentation on plumed.fr (sources in website/), no trailing slash. */
export const PLUMED_DOCS_URL = 'https://plumed.fr/docs';
/** Plumed's phone microphone relay, built in (same as `DEFAULT_RELAY` in `remote_mic/client.rs`, the default `AppSettings::remote_mic_url`; phonemic.plumed.olicorne.org is its automatic fallback). */
export const PLUMED_RELAY_URL = 'https://turn.plumed.fr';
/**
 * The author's site. Links open with rel="noreferrer", so `ref` is what tells
 * the site the visit came from Plumed.
 */
export const AUTHOR_URL = 'https://olicorne.org/fr?ref=plumed';
/** InterHop.org, the association that supports the author's work on Plumed. */
export const INTERHOP_URL = 'https://interhop.org/';

/** French health agency page explaining HDS (certified health data hosting). */
export const HDS_INFO_URL = 'https://esante.gouv.fr/produits-services/hds';
