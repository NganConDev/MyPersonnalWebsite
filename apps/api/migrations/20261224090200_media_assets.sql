-- Feature 005 (T010), data-model.md § Media. Publishable columns follow § Shared types.

CREATE TYPE public.media_kind AS ENUM ('image', 'document');

-- CHECK helper (security review F7): a file name that is safe in a Content-Disposition header and
-- on any file system. It matches the output of `media::filename` (the Rust sanitizer): at most
-- 100 characters; no control characters (C0, DEL, C1), no bidi embeddings or isolates
-- (U+202A–202E, U+2066–2069), none of " ; \ / : * ? < > |; no leading dot or space, no trailing
-- space. Unicode letters are allowed (the header carries RFC 6266 filename*=UTF-8'').
CREATE FUNCTION public.is_safe_file_name(name text)
  RETURNS boolean
  LANGUAGE sql
  IMMUTABLE
  PARALLEL SAFE
  SET search_path = pg_catalog, pg_temp
AS $$
  SELECT pg_catalog.char_length(name) BETWEEN 1 AND 100
     AND name OPERATOR(pg_catalog.!~) U&'[\0001-\001F\007F-\009F\202A-\202E\2066-\2069]'
     AND name OPERATOR(pg_catalog.!~) '[";\\/:*?<>|]'
     AND name OPERATOR(pg_catalog.!~) '^[. ]'
     AND name OPERATOR(pg_catalog.!~) ' $'
$$;

CREATE TABLE public.media_assets (
  id              uuid PRIMARY KEY,
  kind            public.media_kind NOT NULL,
  content_type    text NOT NULL
    CHECK (content_type IN ('image/jpeg', 'image/png', 'image/webp', 'application/pdf')),
  bytes           bigint NOT NULL CHECK (bytes > 0 AND bytes <= 10485760),
  width           integer NULL CHECK (width BETWEEN 1 AND 8000),
  height          integer NULL CHECK (height BETWEEN 1 AND 8000),
  sha256          bytea NOT NULL CHECK (octet_length(sha256) = 32),
  -- Owner-only (not in public_media, F6); sanitized on ingest, checked again here (F7).
  original_name   text NOT NULL CHECK (public.is_safe_file_name(original_name)),
  alt_en          text NULL CHECK (char_length(alt_en) <= 300),
  alt_vi          text NULL CHECK (char_length(alt_vi) <= 300),
  decorative      boolean NOT NULL DEFAULT false,
  caption_en      text NULL CHECK (char_length(caption_en) <= 300),
  caption_vi      text NULL CHECK (char_length(caption_vi) <= 300),
  rights          text NOT NULL CHECK (char_length(rights) BETWEEN 1 AND 200),
  variants        integer[] NOT NULL DEFAULT '{}',

  -- Publishable columns (DM § Shared types).
  state           public.publish_state NOT NULL DEFAULT 'draft',
  visibility      public.publish_visibility NOT NULL DEFAULT 'private',
  scheduled_at    timestamptz NULL,
  published_at    timestamptz NULL,
  version         integer NOT NULL DEFAULT 1 CHECK (version >= 1),
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  import_key      text NULL UNIQUE CHECK (char_length(import_key) BETWEEN 1 AND 200),
  omitted_locales text[] NOT NULL DEFAULT '{}'
    CHECK (omitted_locales <@ ARRAY['en', 'vi']::text[] AND cardinality(omitted_locales) <= 1),
  attention       jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(attention) = 'array'),

  CHECK ((state = 'scheduled') = (scheduled_at IS NOT NULL)),
  CHECK (state <> 'published' OR published_at IS NOT NULL),
  -- Kind, content type and image-only fields agree.
  CHECK ((kind = 'image' AND content_type IN ('image/jpeg', 'image/png', 'image/webp')
          AND width IS NOT NULL AND height IS NOT NULL)
      OR (kind = 'document' AND content_type = 'application/pdf'
          AND width IS NULL AND height IS NULL AND decorative = false))
);
-- Owner list: keyset pagination on (created_at, id) (R15).
CREATE INDEX media_assets_created_idx ON public.media_assets (created_at DESC, id DESC);
-- Owner filters and the public predicate.
CREATE INDEX media_assets_state_idx ON public.media_assets (state, visibility);
CREATE INDEX media_assets_kind_idx ON public.media_assets (kind);
-- Scheduler (R3): only scheduled rows, ordered by due time.
CREATE INDEX media_assets_due_idx ON public.media_assets (scheduled_at) WHERE state = 'scheduled';
-- Duplicate detection by content hash.
CREATE INDEX media_assets_sha256_idx ON public.media_assets (sha256);

-- Where each asset is used. RESTRICT blocks deleting an asset that is in use (FR-013, FR-020).
CREATE TABLE public.media_usages (
  media_id   uuid NOT NULL REFERENCES public.media_assets (id) ON DELETE RESTRICT,
  owner_kind text NOT NULL CHECK (char_length(owner_kind) BETWEEN 1 AND 40),
  owner_id   uuid NOT NULL,
  field      text NOT NULL CHECK (char_length(field) BETWEEN 1 AND 80),
  PRIMARY KEY (media_id, owner_kind, owner_id, field)
);
-- Rewriting an owner's usages on save. media_id is the leading primary-key column.
CREATE INDEX media_usages_owner_idx ON public.media_usages (owner_kind, owner_id);

GRANT SELECT, INSERT, UPDATE, DELETE ON public.media_assets, public.media_usages TO app_runtime;
