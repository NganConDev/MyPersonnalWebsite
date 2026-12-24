# CLI contract: API binary subcommands

These commands are added to the existing ones: `serve`, `healthcheck` and `openapi`. None of them
is reachable over HTTP.

| Command | Credentials | Behaviour | Exit codes |
|---|---|---|---|
| `api migrate` | `MIGRATION_DATABASE_URL` | Retries the connection for up to 60 s, applies the embedded migrations, then exits. Run by the compose `migrate` service before `api` (R17) | 0 when applied; 1 on failure; 6 if the roles have not been upgraded ("run make db-roles") |
| `api owner create --username <u> [--password-file <path>]` | `DATABASE_URL` (runtime) | Creates the single owner in one transaction, with no TOTP | 0 when created; 3 if an owner exists; 4 on a policy violation; 1 on other errors |
| `api owner reset (--password \| --second-factor \| --all) [--password-file <path>]` | `DATABASE_URL` | Invalidates the chosen credentials, revokes every session and challenge, records an event, all in one transaction | 0 when done; 5 if there is no owner; 4 on a policy violation; 1 on other errors |
| `api owner reset --throttle` | `DATABASE_URL` | Clears the account gap and ceiling only, with no session effects; records `throttle_cleared` | 0, or 5 if there is no owner |

**Password input** (create, and reset with `--password` or `--all`), in this order:

1. `--password-file`, which must be a regular file of mode 0600 or stricter. A trailing newline is
   trimmed.
2. Standard input, when it is not a TTY.
3. A hidden TTY prompt, asked twice.

There is no `--password` flag, and the process never echoes, logs or exits with the value.

**Output**: one line on stdout, for example `owner created: <username>` or
`owner reset: password, second factor; sessions revoked: 3`. Errors go to stderr with no secret
values.

**Compose usage**: `docker compose run --rm api owner create --username nnk < secret-file`, plus a
`make owner-create` wrapper.
