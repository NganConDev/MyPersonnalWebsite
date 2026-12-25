-- Feature 004 follow-up (data-model.md § sessions, § owner_totp; research R20): enrollment is
-- bound to the sign-in that started it. Additive: the API version before this one ignores the
-- new columns, and rows it wrote get the value that grants less.

-- Whether the sign-in behind this session used a recovery code. Only then may an `enrollment`
-- session replace a verified authenticator; existing and unknown rows may not.
ALTER TABLE public.sessions ADD COLUMN recovery_sign_in boolean NOT NULL DEFAULT false;
-- One value for a sign-in, kept when its token rotates. NULL (older rows): the session's own id.
ALTER TABLE public.sessions ADD COLUMN sign_in_id uuid NULL;

-- The sign-in that started this pending enrollment. NULL (verified, or older) matches none.
ALTER TABLE public.owner_totp ADD COLUMN sign_in_id uuid NULL;

-- Other sessions end at the first enrollment too, when nothing is "replaced".
ALTER TYPE public.session_end_reason ADD VALUE 'authenticator_enrolled';

-- No new grants: app_runtime's table privileges on both tables cover their new columns, and
-- app_retention has none.
