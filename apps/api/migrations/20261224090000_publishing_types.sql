-- Feature 005 (T005), data-model.md § Shared types and § Publishing. Additive only.

CREATE TYPE public.publish_state AS ENUM ('draft', 'scheduled', 'published', 'archived');
CREATE TYPE public.publish_visibility AS ENUM ('private', 'public');

-- Old slugs keep resolving: a public lookup by an old slug answers 308 to the current one (FR-009).
CREATE TABLE public.slug_history (
  kind       text NOT NULL CHECK (kind ~ '^[a-z][a-z_]{0,39}$'),
  old_slug   text NOT NULL CHECK (old_slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND char_length(old_slug) <= 80),
  item_id    uuid NOT NULL,
  changed_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (kind, old_slug)
);
-- Drop a row's history with the row, and look up all history of one item.
CREATE INDEX slug_history_item_idx ON public.slug_history (kind, item_id);

GRANT SELECT, INSERT, UPDATE, DELETE ON public.slug_history TO app_runtime;
