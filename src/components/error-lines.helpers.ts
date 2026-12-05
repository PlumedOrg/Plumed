/**
 * Splits an error detail into one line per source. Every backend error that
 * tried several sources joins them with "; " (for example
 * "huggingface.co: HTTP 403; models.plumed.fr: connection timed out").
 */
export const errorLines = (detail: string): string[] =>
    detail
        .split('; ')
        .map((line) => line.trim())
        .filter((line) => line.length > 0);

/**
 * Whether the network's proxy asked for a login (HTTP 407), which Plumed
 * cannot answer: reqwest does no NTLM or Kerberos proxy login. Every request
 * then fails, so only a download with the browser works. reqwest words it
 * "tunnel error: proxy authorization required" for https.
 */
export const needsProxyLogin = (detail: string): boolean => /proxy authorization required|\bHTTP 407\b/i.test(detail);
