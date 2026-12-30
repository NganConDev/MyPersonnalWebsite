-- Feature 005 (T010), data-model.md § Portfolio. Every portfolio table that is publishable
-- carries the shared publishable columns; skills and project links follow their parent.
-- Localized fields are `_en`/`_vi` pairs (R5), nullable: completeness is publish validation.
-- Months are stored as the first day of the month.

CREATE TYPE public.social_platform AS ENUM ('github', 'linkedin', 'gitlab', 'mastodon', 'website');
CREATE TYPE public.experience_kind AS ENUM
  ('full-time', 'part-time', 'contract', 'freelance', 'internship');

-- CHECK helper: at most `max_items` entries, each at most `max_len` characters.
CREATE FUNCTION public.text_array_within(a text[], max_items integer, max_len integer)
  RETURNS boolean
  LANGUAGE sql
  IMMUTABLE
  PARALLEL SAFE
  SET search_path = pg_catalog, pg_temp
AS $$
  SELECT pg_catalog.cardinality(a) <= max_items
     AND coalesce((SELECT pg_catalog.max(pg_catalog.char_length(x)) FROM pg_catalog.unnest(a) AS x), 0) <= max_len
$$;

-- Single row: profile (`id = 1`).
CREATE TABLE public.profile (
  id              smallint PRIMARY KEY CHECK (id = 1),
  name_en text NULL CHECK (char_length(name_en) <= 200),
  name_vi text NULL CHECK (char_length(name_vi) <= 200),
  role_en text NULL CHECK (char_length(role_en) <= 200),
  role_vi text NULL CHECK (char_length(role_vi) <= 200),
  positioning_en text NULL CHECK (char_length(positioning_en) <= 160),
  positioning_vi text NULL CHECK (char_length(positioning_vi) <= 160),
  bio_short_en text NULL CHECK (char_length(bio_short_en) <= 300),
  bio_short_vi text NULL CHECK (char_length(bio_short_vi) <= 300),
  bio_long_en text[] NOT NULL DEFAULT '{}' CHECK (public.text_array_within(bio_long_en, 6, 1200)),
  bio_long_vi text[] NOT NULL DEFAULT '{}' CHECK (public.text_array_within(bio_long_vi, 6, 1200)),
  location_en text NULL CHECK (char_length(location_en) <= 200),
  location_vi text NULL CHECK (char_length(location_vi) <= 200),
  availability_en text NULL CHECK (char_length(availability_en) <= 200),
  availability_vi text NULL CHECK (char_length(availability_vi) <= 200),
  name_confirmed  boolean NOT NULL DEFAULT false,
  portrait_id     uuid NULL REFERENCES public.media_assets (id) ON DELETE RESTRICT,
  share_image_id  uuid NULL REFERENCES public.media_assets (id) ON DELETE RESTRICT,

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
  -- Singletons allow only publish/unpublish (DM § State transitions).
  CHECK (state IN ('draft', 'published'))
);
CREATE INDEX profile_portrait_idx ON public.profile (portrait_id);
CREATE INDEX profile_share_image_idx ON public.profile (share_image_id);

-- Single row: contact channel (`id = 1`).
CREATE TABLE public.contact_channel (
  id              smallint PRIMARY KEY CHECK (id = 1),
  address         text NULL CHECK (char_length(address) <= 254 AND address ~ '^[^@[:space:]]+@[^@[:space:]]+$'),
  response_time_en text NULL CHECK (char_length(response_time_en) <= 200),
  response_time_vi text NULL CHECK (char_length(response_time_vi) <= 200),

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
  -- Singletons allow only publish/unpublish (DM § State transitions).
  CHECK (state IN ('draft', 'published'))
);

CREATE TABLE public.social_profiles (
  id              uuid PRIMARY KEY,
  platform        public.social_platform NOT NULL,
  url             text NOT NULL CHECK (url ~ '^https://[^[:space:]]+$' AND char_length(url) <= 2000),
  label_en text NULL CHECK (char_length(label_en) <= 100),
  label_vi text NULL CHECK (char_length(label_vi) <= 100),
  verified        boolean NOT NULL DEFAULT false,
  checked_on      date NULL,
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),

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
  CHECK (state <> 'published' OR published_at IS NOT NULL)
);
CREATE INDEX social_profiles_position_idx ON public.social_profiles (position);
CREATE INDEX social_profiles_state_idx ON public.social_profiles (state, visibility);
CREATE INDEX social_profiles_due_idx ON public.social_profiles (scheduled_at) WHERE state = 'scheduled';

CREATE TABLE public.experiences (
  id              uuid PRIMARY KEY,
  organization_en text NULL CHECK (char_length(organization_en) <= 200),
  organization_vi text NULL CHECK (char_length(organization_vi) <= 200),
  title_en text NULL CHECK (char_length(title_en) <= 200),
  title_vi text NULL CHECK (char_length(title_vi) <= 200),
  kind            public.experience_kind NOT NULL,
  start_month date NOT NULL CHECK (EXTRACT(day FROM start_month) = 1),
  end_month date NULL CHECK (EXTRACT(day FROM end_month) = 1),
  location_en text NULL CHECK (char_length(location_en) <= 200),
  location_vi text NULL CHECK (char_length(location_vi) <= 200),
  remote          boolean NOT NULL DEFAULT false,
  contributions_en text[] NOT NULL DEFAULT '{}' CHECK (public.text_array_within(contributions_en, 5, 400)),
  contributions_vi text[] NOT NULL DEFAULT '{}' CHECK (public.text_array_within(contributions_vi, 5, 400)),
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),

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
  CHECK (end_month IS NULL OR end_month >= start_month)
);
CREATE INDEX experiences_position_idx ON public.experiences (position);
CREATE INDEX experiences_state_idx ON public.experiences (state, visibility);
CREATE INDEX experiences_due_idx ON public.experiences (scheduled_at) WHERE state = 'scheduled';

CREATE TABLE public.education (
  id              uuid PRIMARY KEY,
  institution_en text NULL CHECK (char_length(institution_en) <= 200),
  institution_vi text NULL CHECK (char_length(institution_vi) <= 200),
  qualification_en text NULL CHECK (char_length(qualification_en) <= 200),
  qualification_vi text NULL CHECK (char_length(qualification_vi) <= 200),
  field_en text NULL CHECK (char_length(field_en) <= 200),
  field_vi text NULL CHECK (char_length(field_vi) <= 200),
  start_month date NOT NULL CHECK (EXTRACT(day FROM start_month) = 1),
  end_month date NULL CHECK (EXTRACT(day FROM end_month) = 1),
  notes_en text NULL CHECK (char_length(notes_en) <= 600),
  notes_vi text NULL CHECK (char_length(notes_vi) <= 600),
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),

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
  CHECK (end_month IS NULL OR end_month >= start_month)
);
CREATE INDEX education_position_idx ON public.education (position);
CREATE INDEX education_state_idx ON public.education (state, visibility);
CREATE INDEX education_due_idx ON public.education (scheduled_at) WHERE state = 'scheduled';

CREATE TABLE public.skill_groups (
  id              uuid PRIMARY KEY,
  area_en text NULL CHECK (char_length(area_en) <= 100),
  area_vi text NULL CHECK (char_length(area_vi) <= 100),
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),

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
  CHECK (state <> 'published' OR published_at IS NOT NULL)
);
CREATE INDEX skill_groups_position_idx ON public.skill_groups (position);
CREATE INDEX skill_groups_state_idx ON public.skill_groups (state, visibility);
CREATE INDEX skill_groups_due_idx ON public.skill_groups (scheduled_at) WHERE state = 'scheduled';

-- Skills follow their group's state. The name is not localized.
CREATE TABLE public.skills (
  id              uuid PRIMARY KEY,
  group_id        uuid NOT NULL REFERENCES public.skill_groups (id) ON DELETE CASCADE,
  name            text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 60),
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX skills_group_position_idx ON public.skills (group_id, position);

CREATE TABLE public.projects (
  id              uuid PRIMARY KEY,
  slug            text NOT NULL UNIQUE
    CHECK (slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND char_length(slug) <= 80),
  title_en text NULL CHECK (char_length(title_en) <= 200),
  title_vi text NULL CHECK (char_length(title_vi) <= 200),
  summary_en text NULL CHECK (char_length(summary_en) <= 300),
  summary_vi text NULL CHECK (char_length(summary_vi) <= 300),
  role_en text NULL CHECK (char_length(role_en) <= 200),
  role_vi text NULL CHECK (char_length(role_vi) <= 200),
  start_month date NOT NULL CHECK (EXTRACT(day FROM start_month) = 1),
  end_month date NULL CHECK (EXTRACT(day FROM end_month) = 1),
  -- Unique among all rows. DEFERRABLE INITIALLY IMMEDIATE: checked at the end of the statement
  -- rather than per row, so one UPDATE can swap or rotate slots (1↔2); a transaction may also
  -- SET CONSTRAINTS projects_featured_key DEFERRED. It cannot be an ON CONFLICT arbiter.
  featured        smallint NULL CHECK (featured BETWEEN 1 AND 3),
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  -- R5: validated by `portfolio::CaseStudy`; read whole; at most 64 KB.
  case_study      jsonb NULL
    CHECK (jsonb_typeof(case_study) = 'object' AND pg_catalog.octet_length(case_study::text) <= 65536),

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
  CHECK (end_month IS NULL OR end_month >= start_month),
  CONSTRAINT projects_featured_key UNIQUE (featured) DEFERRABLE INITIALLY IMMEDIATE
);
CREATE INDEX projects_position_idx ON public.projects (position);
CREATE INDEX projects_state_idx ON public.projects (state, visibility);
CREATE INDEX projects_due_idx ON public.projects (scheduled_at) WHERE state = 'scheduled';

-- Links follow their project's state.
CREATE TABLE public.project_links (
  id              uuid PRIMARY KEY,
  project_id      uuid NOT NULL REFERENCES public.projects (id) ON DELETE CASCADE,
  url             text NOT NULL CHECK (url ~ '^https://[^[:space:]]+$' AND char_length(url) <= 2000),
  label_en text NULL CHECK (char_length(label_en) <= 100),
  label_vi text NULL CHECK (char_length(label_vi) <= 100),
  verified        boolean NOT NULL DEFAULT false,
  checked_on      date NULL,
  position        integer NOT NULL DEFAULT 0 CHECK (position >= 0),
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX project_links_project_position_idx ON public.project_links (project_id, position);

-- Résumés: no omitted_locales (one file per locale). Media kind = document is checked on publish.
CREATE TABLE public.resumes (
  id              uuid PRIMARY KEY,
  locale          text NOT NULL UNIQUE CHECK (locale IN ('en', 'vi')),
  media_id        uuid NOT NULL REFERENCES public.media_assets (id) ON DELETE RESTRICT,
  updated_on      date NOT NULL,
  -- The public download name (F7): a safe file name with a stem, ending in lowercase `.pdf`.
  filename        text NOT NULL
    CHECK (public.is_safe_file_name(filename) AND char_length(filename) >= 5 AND filename ~ '\.pdf$'),

  -- Publishable columns (DM § Shared types).
  state           public.publish_state NOT NULL DEFAULT 'draft',
  visibility      public.publish_visibility NOT NULL DEFAULT 'private',
  scheduled_at    timestamptz NULL,
  published_at    timestamptz NULL,
  version         integer NOT NULL DEFAULT 1 CHECK (version >= 1),
  created_at      timestamptz NOT NULL DEFAULT now(),
  updated_at      timestamptz NOT NULL DEFAULT now(),
  import_key      text NULL UNIQUE CHECK (char_length(import_key) BETWEEN 1 AND 200),
  attention       jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(attention) = 'array'),

  CHECK ((state = 'scheduled') = (scheduled_at IS NOT NULL)),
  CHECK (state <> 'published' OR published_at IS NOT NULL)
);
CREATE INDEX resumes_media_idx ON public.resumes (media_id);
CREATE INDEX resumes_state_idx ON public.resumes (state, visibility);
CREATE INDEX resumes_due_idx ON public.resumes (scheduled_at) WHERE state = 'scheduled';

-- Join tables. Deleting an experience drops its links; skills and projects that are still
-- referenced cannot be deleted (RESTRICT). The leading primary-key column covers the first FK.
CREATE TABLE public.experience_skills (
  experience_id uuid NOT NULL REFERENCES public.experiences (id) ON DELETE CASCADE,
  skill_id      uuid NOT NULL REFERENCES public.skills (id) ON DELETE RESTRICT,
  PRIMARY KEY (experience_id, skill_id)
);
CREATE INDEX experience_skills_skill_idx ON public.experience_skills (skill_id);

CREATE TABLE public.project_skills (
  project_id uuid NOT NULL REFERENCES public.projects (id) ON DELETE CASCADE,
  skill_id   uuid NOT NULL REFERENCES public.skills (id) ON DELETE RESTRICT,
  PRIMARY KEY (project_id, skill_id)
);
CREATE INDEX project_skills_skill_idx ON public.project_skills (skill_id);

CREATE TABLE public.experience_projects (
  experience_id uuid NOT NULL REFERENCES public.experiences (id) ON DELETE CASCADE,
  project_id    uuid NOT NULL REFERENCES public.projects (id) ON DELETE RESTRICT,
  PRIMARY KEY (experience_id, project_id)
);
CREATE INDEX experience_projects_project_idx ON public.experience_projects (project_id);

GRANT SELECT, INSERT, UPDATE, DELETE ON
  public.profile, public.contact_channel, public.social_profiles, public.experiences,
  public.education, public.skill_groups, public.skills, public.projects, public.project_links,
  public.resumes, public.experience_skills, public.project_skills, public.experience_projects
  TO app_runtime;
