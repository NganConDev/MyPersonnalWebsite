# Quickstart: validating Feature 004

These steps prove the feature works once it is implemented. The details are in
[contracts/](contracts/) and [data-model.md](data-model.md).

## Prerequisites

- The local environment described in the project README (Node 24, Docker, `make env`).
- An authenticator app, or `oathtool`, for the manual path.

## 1. Fresh stack

```sh
make env            # generates database passwords and TOTP_ENCRYPTION_KEY
make up             # db → migrate (one-shot) → api → web → caddy
make owner-create   # prompts for username and password (hidden), or reads stdin
```

Expected:
- `migrate` exits 0.
- `/api/v1/health/ready` reports ready.
- `owner created: <username>` is printed.
- Running `make owner-create` again exits 3.

## 2. Existing volume upgrade

```sh
git checkout main && make up               # a pre-004 volume
git checkout feat/004-auth-workspace
make db-roles && make db-roles            # the second run is a no-op
make up
```

Expected: the canary data is intact, and `cargo test --test privileges` passes against the
upgraded volume.

## 3. Owner journey (browser)

1. Open `/workspace`. It redirects to sign-in.
2. Sign in with the password. You are sent to enrollment: scan, verify, save the 10 codes.
3. Sign out, then sign in with the password and a code. The Overview shows **Healthy**.
4. `docker compose stop db`, then Refresh. The Overview shows **Degraded** (database not ready).
5. `docker compose stop api`, then Refresh. It shows **Unavailable**, with the database
   **Unknown**.
6. Open Sessions from a second browser and revoke it. The second browser is sent back to sign-in.
7. Change the password. You are asked to confirm it's you, and the other sessions end.
8. Sign in with a recovery code. You must enroll a new authenticator, and the code fails when used
   again.
9. Security activity lists each step, with no secret values.

## Key management

Back up `TOTP_ENCRYPTION_KEY` and `TOTP_KEY_ID` in the password manager and one offline copy, never
with the database backups. A restore needs both. If the key is lost: set a new key, run
`docker compose run --rm api owner reset --second-factor`, and enroll again (research R18).

## 4. Automated gates

```sh
make check   # fmt, clippy, tsc, eslint, cargo test (+ privileges, upgrade), sqlx check,
             # contract drift, unit tests, audit, secret scan
make e2e     # Playwright journeys, axe, visual references (EN/VI × Light/Dark × 3 widths)
```

Record the results in `acceptance.md`. These items stay open until the owner completes them: the
security review, the CI and branch-protection gates, and the manual screen-reader pass.
