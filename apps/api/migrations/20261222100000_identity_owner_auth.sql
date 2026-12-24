-- Feature 004 US1 (T047): the owner, the TOTP credential, sign-in challenges and the source
-- throttle (data-model.md § owner, § owner_totp, § auth_challenges, § auth_throttle; research
-- R4–R6). Applied by `api migrate` as app_migrator; grants name the group roles only.

CREATE TABLE public.owner (
  id                  uuid PRIMARY KEY,
  -- At most one row, ever: a unique index on a constant (R12).
  owner_singleton     boolean NOT NULL DEFAULT true UNIQUE CHECK (owner_singleton),
  username            text NOT NULL CHECK (username ~ '^[a-z0-9._-]{3,32}$'),
  password_hash       text NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
  password_changed_at timestamptz NOT NULL,
  failed_attempts     integer NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
  next_attempt_at     timestamptz NULL,
  ceiling_until       timestamptz NULL,
  created_at          timestamptz NOT NULL
);

CREATE TYPE public.totp_state AS ENUM ('pending', 'verified');

CREATE TABLE public.owner_totp (
  owner_id          uuid NOT NULL REFERENCES public.owner (id) ON DELETE CASCADE,
  state             public.totp_state NOT NULL,
  secret_ciphertext bytea NOT NULL,
  nonce             bytea NOT NULL CHECK (octet_length(nonce) = 24),
  key_id            text NOT NULL CHECK (char_length(key_id) BETWEEN 1 AND 32),
  last_used_step    bigint NULL,
  created_at        timestamptz NOT NULL,
  verified_at       timestamptz NULL,
  CHECK ((state = 'verified') = (verified_at IS NOT NULL)),
  -- At most one row in each state per owner.
  PRIMARY KEY (owner_id, state)
);

-- The pre-authentication challenge (R4): grants only the code step.
CREATE TABLE public.auth_challenges (
  id          uuid PRIMARY KEY,
  token_hash  bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
  csrf_hash   bytea NOT NULL CHECK (octet_length(csrf_hash) = 32),
  attempts    smallint NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
  created_at  timestamptz NOT NULL DEFAULT now(),
  expires_at  timestamptz NOT NULL,
  consumed_at timestamptz NULL,
  source      text NOT NULL CHECK (char_length(source) <= 64),
  browser     text NOT NULL CHECK (char_length(browser) <= 64)
);
CREATE INDEX auth_challenges_expires_idx ON public.auth_challenges (expires_at);

-- The source throttle (R6). Rows live at most 24 hours (R11).
CREATE TABLE public.auth_throttle (
  scope_key     text PRIMARY KEY CHECK (scope_key LIKE 'src:%' AND char_length(scope_key) <= 64),
  window_start  timestamptz NOT NULL,
  attempts      integer NOT NULL CHECK (attempts >= 0),
  blocked_until timestamptz NULL
);
CREATE INDEX auth_throttle_window_idx ON public.auth_throttle (window_start);

-- Sessions belong to the owner from now on (T019 deferred this foreign key).
ALTER TABLE public.sessions ADD COLUMN owner_id uuid NULL REFERENCES public.owner (id) ON DELETE CASCADE;

GRANT SELECT, INSERT, UPDATE, DELETE
  ON public.owner, public.owner_totp, public.auth_challenges, public.auth_throttle
  TO app_runtime;
