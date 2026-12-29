# Data model: Feature 004

This is a conceptual schema for the `identity` backend module. Migrations are written at
implementation, not now. Every table lives in `public` and is owned by `app_migrator`. Times are
`timestamptz` in UTC.

## Tables

### owner

| Column | Type | Rules |
|---|---|---|
| id | uuid PK | |
| owner_singleton | boolean NOT NULL DEFAULT true UNIQUE CHECK (owner_singleton) | At most one row, ever |
| username | text NOT NULL | 3–32 characters from `[a-z0-9._-]`, compared case-folded |
| password_hash | text NOT NULL | Argon2id PHC string |
| password_changed_at | timestamptz NOT NULL | Moves with every password change and reset, never with a rehash; a sign-in in progress is checked against it (R21) |
| failed_attempts | integer NOT NULL DEFAULT 0 | Consecutive failures for the account slow-down (R6) |
| next_attempt_at | timestamptz NULL | Reserved atomically before each attempt (R6) |
| ceiling_until | timestamptz NULL | Set after 100 consecutive failures within 24 h |
| created_at | timestamptz NOT NULL | |

### owner_totp

| Column | Type | Rules |
|---|---|---|
| owner_id | uuid FK → owner | |
| state | enum `pending`, `verified` | At most one row in each state per owner (partial unique indexes) |
| secret_ciphertext | bytea NOT NULL | XChaCha20-Poly1305 output |
| nonce | bytea NOT NULL | 24 bytes |
| key_id | text NOT NULL | Label of `TOTP_ENCRYPTION_KEY`, used as associated data |
| last_used_step | bigint NULL | Replay guard (R5) |
| created_at, verified_at | timestamptz | A `pending` row expires 10 minutes after `created_at` |
| sign_in_id | uuid NULL | `sessions.sign_in_id` of the sign-in that started a `pending` row; only its sessions can read or verify it (R20). NULL when verified |

Replacing the authenticator inserts a `pending` row. Verifying it deletes the old `verified` row and
promotes the new one in one transaction, and only if the `pending` row still holds the secret whose
code was checked.

### recovery_codes

| Column | Type | Rules |
|---|---|---|
| id | uuid PK | |
| owner_id | uuid FK | |
| lookup | char(4) NOT NULL | Not secret. Unique among unused codes |
| secret_hash | text NOT NULL | Argon2id hash of the 16-character secret |
| batch_id | uuid NOT NULL | Regeneration replaces the whole batch |
| created_at | timestamptz NOT NULL | |
| used_at | timestamptz NULL | Set once through a conditional update (R8) |

### auth_challenges

| Column | Type | Rules |
|---|---|---|
| id | uuid PK | |
| token_hash | bytea NOT NULL UNIQUE | SHA-256 of the cookie value |
| csrf_hash | bytea NOT NULL | |
| attempts | smallint NOT NULL DEFAULT 0 | Burned at 5 |
| expires_at | timestamptz NOT NULL | Created time + 5 minutes |
| consumed_at | timestamptz NULL | Single use. Also set when the challenge is cancelled, or used after it expired (recorded once) |
| source, browser | text | As in sessions |

### sessions

| Column | Type | Rules |
|---|---|---|
| id | uuid PK | Shown to the owner as an opaque reference to revoke; it is not the token |
| token_hash | bytea NOT NULL UNIQUE | SHA-256 of the 32-byte token |
| csrf_hash | bytea NOT NULL | |
| level | enum `enrollment`, `full` | |
| created_at | timestamptz NOT NULL | |
| last_seen_at | timestamptz NOT NULL | Written at most once a minute |
| idle_expires_at | timestamptz NOT NULL | `last_seen_at` + 60 minutes |
| absolute_expires_at | timestamptz NOT NULL | `created_at` + 12 hours. Kept when the token rotates |
| reauthenticated_at | timestamptz NULL | |
| rotated_from | uuid NULL | The session this token replaced |
| recovery_sign_in | boolean NOT NULL DEFAULT false | The sign-in used a recovery code (R20). Kept when the token rotates |
| sign_in_id | uuid NULL | The id of the sign-in's first session, kept when the token rotates (R20). NULL (rows from before the column) means the session's own id |
| browser | text NOT NULL | For example "Firefox on Windows", at most 64 characters |
| source | text NOT NULL | Client address, validated |
| revoked_at | timestamptz NULL | |
| revoked_reason | enum | `sign_out`, `revoked`, `revoke_others`, `password_changed`, `authenticator_replaced`, `recovery_used`, `operator_reset`, `rotated`, `authenticator_enrolled` (the first authenticator was verified in another session) |

A session is valid when `revoked_at IS NULL` and `now()` is earlier than both expiry times. An
`enrollment` level session expires 10 minutes after creation.

### auth_throttle

| Column | Type | Rules |
|---|---|---|
| scope_key | text PK | `src:` plus the client address (reduced to /64 for IPv6). Rows are kept for at most 24 hours |
| window_start | timestamptz NOT NULL | |
| attempts | integer NOT NULL | Reserved before the credentials are checked (R6) |
| blocked_until | timestamptz NULL | |

### security_events (append-only)

| Column | Type | Rules |
|---|---|---|
| id | bigint identity PK | |
| occurred_at | timestamptz NOT NULL DEFAULT now() | Indexed with `id`, descending |
| event_type | enum | The FR-028 list, plus `password_verified_code_failed`, `challenge_expired`, `totp_decrypt_failed`, `hash_capacity_exceeded`, `throttle_cleared`, `retention_purge` |
| outcome | enum `success`, `failure`, `info` | |
| session_id | uuid NULL | No foreign key, so cleaning up sessions never touches events |
| source, browser | text NULL | |
| details | jsonb NOT NULL DEFAULT '{}' | Typed, with no secret fields (R13) |

## State transitions

**Sign-in**

```text
anonymous ──password ok, TOTP verified──▶ challenge(second_factor)
           ──password ok, no TOTP───────▶ session(enrollment)
challenge ──valid code────────▶ session(full)           [challenge consumed]
          ──valid recovery code─▶ session(enrollment)   [code used, other sessions revoked]
          ──5 failures or 5 min──▶ burned                [event]
session(enrollment) ──new TOTP verified──▶ session(full) [token rotated; recovery batch issued;
                                                          other sessions and challenges ended]
session(full) ──reauthenticate──▶ session(full)          [reauthenticated_at set, rotated]
any session ──sign-out, revoke, idle, absolute, operator reset──▶ ended
```

**TOTP credential**

```text
none ──enroll──▶ pending ──verify──▶ verified
pending ──10 min──▶ deleted
verified ──replace (pending, then verify)──▶ new verified (old one deleted)
verified ──operator second-factor reset──▶ none
```

## Role privileges (the target of the privilege tests)

| Object | app_migrator | app_runtime | app_retention |
|---|---|---|---|
| schema public | owner | USAGE (no CREATE) | USAGE (no CREATE) |
| owner, owner_totp, recovery_codes, auth_challenges, sessions, auth_throttle | owner | SELECT, INSERT, UPDATE, DELETE | none |
| security_events | owner | SELECT, INSERT (sequence USAGE). UPDATE, DELETE, TRUNCATE, REFERENCES and TRIGGER are explicitly revoked | none (explicitly revoked) |
| `purge_expired_security_events()` | owner (SECURITY DEFINER) | none | EXECUTE |
| _sqlx_migrations | owner | SELECT | none |
| CREATE/ALTER/DROP, roles, ownership | yes, within its schema | no | no |

The login users hold no privileges directly; they inherit them from these group roles.

## Environment variables (added or changed)

| Name | Secret | Used by |
|---|---|---|
| `MIGRATION_DB_USER`, `MIGRATION_DB_PASSWORD`, `MIGRATION_DATABASE_URL` | password, URL | Init script and the `migrate` service only |
| `RETENTION_DB_USER`, `RETENTION_DB_PASSWORD`, `RETENTION_DATABASE_URL` | password, URL | Init script and the API's retention pool |
| `TOTP_ENCRYPTION_KEY` (base64, 32 bytes), `TOTP_KEY_ID` | key | API |
| `SITE_ORIGIN` | no | API, for the Origin check |
| `TRUSTED_PROXY_CIDRS` | no | API, for the client address |
| `DATABASE_URL` | URL | API runtime (unchanged name; now runtime-only) |

`make env` generates the secret values locally. `.env.example` lists names only. The release check
fails if any development value is present in an image.
