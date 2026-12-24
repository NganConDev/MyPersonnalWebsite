-- Feature 004 (T077, pulled forward for the MVP: enrollment issues the first batch). Recovery
-- codes (data-model.md § recovery_codes, research R8): only an Argon2id hash of the 16-character
-- secret is stored; the 4-character lookup is public and unique among unused codes.

CREATE TABLE public.recovery_codes (
  id          uuid PRIMARY KEY,
  owner_id    uuid NOT NULL REFERENCES public.owner (id) ON DELETE CASCADE,
  lookup      char(4) NOT NULL CHECK (lookup ~ '^[0-9A-HJKMNP-TV-Z]{4}$'),
  secret_hash text NOT NULL CHECK (secret_hash LIKE '$argon2id$%'),
  batch_id    uuid NOT NULL,
  created_at  timestamptz NOT NULL,
  used_at     timestamptz NULL
);
CREATE UNIQUE INDEX recovery_codes_unused_lookup ON public.recovery_codes (lookup)
  WHERE used_at IS NULL;

GRANT SELECT, INSERT, UPDATE, DELETE ON public.recovery_codes TO app_runtime;
