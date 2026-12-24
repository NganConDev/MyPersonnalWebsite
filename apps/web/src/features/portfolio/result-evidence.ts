/**
 * The link a public result shows: only an https address. The private evidence note is not part of
 * the public shape and never reaches the page; without a link the result shows its text alone.
 */
export function resultEvidenceHref(evidence: string | undefined): string | undefined {
  const url = evidence?.trim();
  return url && /^https:\/\/[^\s]+$/i.test(url) ? url : undefined;
}
