// Fail-closed CI summary (research R13). Entry point: ci-gate-cli.mjs.
// Mandatory jobs must succeed. Path-filtered jobs may be skipped only when the changes job
// succeeded and reported their area unchanged. Failure, cancellation or any other skip fails.

export const MANDATORY = ['changes', 'contract', 'audit', 'secrets', 'stack'];
export const PATH_FILTERED = ['api', 'web'];

/** @returns {string[]} problems; empty means the gate passes. */
export function evaluate(needs) {
  const result = (job) => needs?.[job]?.result ?? 'missing';
  const problems = [];
  for (const job of MANDATORY) {
    if (result(job) !== 'success') problems.push(`mandatory job '${job}' result: ${result(job)}`);
  }
  for (const job of PATH_FILTERED) {
    const r = result(job);
    const changed = needs?.changes?.outputs?.[job];
    const allowedSkip = r === 'skipped' && changed === 'false' && result('changes') === 'success';
    if (r !== 'success' && !allowedSkip) {
      problems.push(`job '${job}' result: ${r} (changed=${changed ?? 'unknown'})`);
    }
  }
  return problems;
}
