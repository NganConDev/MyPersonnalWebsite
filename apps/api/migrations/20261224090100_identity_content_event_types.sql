-- Feature 005 (T006), research R11/R12. Identity-owned: extends the audit enum and the source
-- throttle key space. The new enum values are not used in this migration (a value added in a
-- transaction cannot be used in it), only declared.

ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_published';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_unpublished';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_scheduled';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_archived';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_restored';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_deleted';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_schedule_failed';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_visibility_changed';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'media_uploaded';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'media_replaced';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'media_deleted';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'media_upload_refused';
ALTER TYPE public.security_event_type ADD VALUE IF NOT EXISTS 'content_imported';

-- R12: the `media_upload` throttle scope reuses auth_throttle with key `media:<session uuid>`
-- (42 characters, within the 64-character limit). The old CHECK only allowed `src:` keys.
-- The table holds throttle counters only (rows live at most 24 hours), no owner data.
ALTER TABLE public.auth_throttle DROP CONSTRAINT IF EXISTS auth_throttle_scope_key_check;
ALTER TABLE public.auth_throttle ADD CONSTRAINT auth_throttle_scope_key_check
  CHECK ((scope_key LIKE 'src:%' OR scope_key LIKE 'media:%') AND char_length(scope_key) <= 64);
