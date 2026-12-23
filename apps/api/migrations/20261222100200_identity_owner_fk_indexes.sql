-- Feature 004 (005 database verification): index the owner foreign keys, so deleting or
-- locking the owner row and the per-owner lookups do not scan these tables. Additive only.
-- The tables are tiny, and migrations run in a transaction, so plain CREATE INDEX (not
-- CONCURRENTLY) is used.

CREATE INDEX sessions_owner_id_idx ON public.sessions (owner_id);
CREATE INDEX recovery_codes_owner_id_idx ON public.recovery_codes (owner_id);
