# Feature 004 security fixes

- **F2 Resolution** (frontend): account and enrollment forms render `session.csrfToken` in a hidden `csrf` field; `reauthenticate`, `changePassword`, `regenerateCodes`, `startReplacement`, `verifyEnrollment` and `startEnrollment` forward `field(form, 'csrf', 64)`; both `sessionCsrf()` helpers deleted. Audit: sign-in, sign-out, sessions and preferences handlers already took the token from the form. Tests: `csrf-source.test.ts`; e2e `workspace-csrf.spec.ts` (run in the T092 gate).
