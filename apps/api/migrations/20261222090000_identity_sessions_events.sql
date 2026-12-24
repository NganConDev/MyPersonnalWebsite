-- Feature 004, identity foundation (data-model.md § sessions, § security_events, § Role privileges;
-- research R10). Applied by `api migrate` as app_migrator, which owns every object created here.
-- Grants name the fixed group roles; login users only inherit them.

REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO app_runtime, app_retention;
-- Readiness compares the migration history with the binary (R17).
GRANT SELECT ON public._sqlx_migrations TO app_runtime;

-- Server-side sessions (R3). Only SHA-256 hashes of the cookie token and CSRF token are stored.
CREATE TYPE public.session_level AS ENUM ('enrollment', 'full');
CREATE TYPE public.session_end_reason AS ENUM (
  'sign_out', 'revoked', 'revoke_others', 'password_changed', 'authenticator_replaced',
  'recovery_used', 'operator_reset', 'rotated'
);

CREATE TABLE public.sessions (
  id                  uuid PRIMARY KEY,
  token_hash          bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
  csrf_hash           bytea NOT NULL CHECK (octet_length(csrf_hash) = 32),
  level               public.session_level NOT NULL,
  created_at          timestamptz NOT NULL,
  last_seen_at        timestamptz NOT NULL,
  idle_expires_at     timestamptz NOT NULL,
  absolute_expires_at timestamptz NOT NULL,
  reauthenticated_at  timestamptz NULL,
  rotated_from        uuid NULL,
  browser             text NOT NULL CHECK (char_length(browser) <= 64),
  source              text NOT NULL CHECK (char_length(source) <= 64),
  revoked_at          timestamptz NULL,
  revoked_reason      public.session_end_reason NULL,
  CHECK ((revoked_at IS NULL) = (revoked_reason IS NULL)),
  CHECK (idle_expires_at <= absolute_expires_at OR revoked_at IS NOT NULL)
);
-- Listing active sessions and cleanup (R11).
CREATE INDEX sessions_active_idx ON public.sessions (absolute_expires_at) WHERE revoked_at IS NULL;
CREATE INDEX sessions_revoked_idx ON public.sessions (revoked_at) WHERE revoked_at IS NOT NULL;

GRANT SELECT, INSERT, UPDATE, DELETE ON public.sessions TO app_runtime;

-- Security events (R13): append-only for the application.
CREATE TYPE public.security_event_type AS ENUM (
  'sign_in_succeeded', 'password_failed', 'code_failed', 'password_verified_code_failed',
  'challenge_expired', 'challenge_exhausted', 'rate_limited', 'signed_out', 'session_revoked',
  'other_sessions_revoked', 'session_expired', 'enrollment_started', 'enrollment_completed',
  'authenticator_replaced', 'recovery_codes_regenerated', 'recovery_code_used',
  'reauth_succeeded', 'reauth_failed', 'password_changed', 'csrf_rejected', 'owner_provisioned',
  'operator_password_reset', 'operator_second_factor_reset', 'totp_decrypt_failed',
  'hash_capacity_exceeded', 'throttle_cleared', 'retention_purge'
);
CREATE TYPE public.security_event_outcome AS ENUM ('success', 'failure', 'info');

CREATE TABLE public.security_events (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  occurred_at timestamptz NOT NULL DEFAULT now(),
  event_type  public.security_event_type NOT NULL,
  outcome     public.security_event_outcome NOT NULL,
  -- No foreign key: cleaning up sessions never touches events.
  session_id  uuid NULL,
  source      text NULL CHECK (char_length(source) <= 64),
  browser     text NULL CHECK (char_length(browser) <= 64),
  details     jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(details) = 'object')
);
CREATE INDEX security_events_recent_idx ON public.security_events (occurred_at DESC, id DESC);

GRANT SELECT, INSERT ON public.security_events TO app_runtime;
GRANT USAGE ON SEQUENCE public.security_events_id_seq TO app_runtime;
REVOKE UPDATE, DELETE, TRUNCATE, REFERENCES, TRIGGER ON public.security_events
  FROM PUBLIC, app_runtime, app_retention;

-- Retention (R10, R11): the only thing app_retention can do. No arguments, so the 180-day
-- interval is fixed; SECURITY DEFINER with a pg_temp-last search_path, and every object is
-- schema-qualified.
CREATE FUNCTION public.purge_expired_security_events()
  RETURNS bigint
  LANGUAGE sql
  SECURITY DEFINER
  SET search_path = pg_catalog, pg_temp
AS $$
  WITH purged AS (
    DELETE FROM public.security_events
    WHERE occurred_at < pg_catalog.now() - interval '180 days'
    RETURNING 1
  )
  SELECT pg_catalog.count(*) FROM purged
$$;
REVOKE ALL ON FUNCTION public.purge_expired_security_events() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION public.purge_expired_security_events() TO app_retention;
