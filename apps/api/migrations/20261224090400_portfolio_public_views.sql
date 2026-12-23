-- Feature 005 (T011), research R2, data-model.md § Public views. The only definition of "visible
-- to the public": state = 'published' AND visibility = 'public'. Public handlers read these views
-- and never a base table (checked by tests/public_queries_use_views.rs). Owner-only columns
-- (state, visibility, scheduled_at, version, import_key, attention) are not exposed.
-- Child tables (skills, links, joins) are exposed only through a public parent, so a draft
-- parent hides its children. Views beyond the DM list (public_skills, public_experience_skills,
-- public_project_skills, public_experience_projects) exist for exactly that reason.

CREATE VIEW public.public_media WITH (security_barrier = true) AS
  SELECT id, kind, content_type, bytes, width, height, sha256, original_name, alt_en, alt_vi, decorative, caption_en, caption_vi, rights, variants, published_at, updated_at, omitted_locales
  FROM public.media_assets
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_profile WITH (security_barrier = true) AS
  SELECT id, name_en, name_vi, role_en, role_vi, positioning_en, positioning_vi, bio_short_en, bio_short_vi, bio_long_en, bio_long_vi, location_en, location_vi, availability_en, availability_vi, name_confirmed, portrait_id, share_image_id, published_at, updated_at, omitted_locales
  FROM public.profile
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_contact_channel WITH (security_barrier = true) AS
  SELECT id, address, response_time_en, response_time_vi, published_at, updated_at, omitted_locales
  FROM public.contact_channel
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_social_profiles WITH (security_barrier = true) AS
  SELECT id, platform, url, label_en, label_vi, verified, checked_on, position, published_at, updated_at, omitted_locales
  FROM public.social_profiles
  WHERE state = 'published' AND visibility = 'public' AND verified;

CREATE VIEW public.public_experiences WITH (security_barrier = true) AS
  SELECT id, organization_en, organization_vi, title_en, title_vi, kind, start_month, end_month, location_en, location_vi, remote, contributions_en, contributions_vi, position, published_at, updated_at, omitted_locales
  FROM public.experiences
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_education WITH (security_barrier = true) AS
  SELECT id, institution_en, institution_vi, qualification_en, qualification_vi, field_en, field_vi, start_month, end_month, notes_en, notes_vi, position, published_at, updated_at, omitted_locales
  FROM public.education
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_skill_groups WITH (security_barrier = true) AS
  SELECT id, area_en, area_vi, position, published_at, updated_at, omitted_locales
  FROM public.skill_groups
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_projects WITH (security_barrier = true) AS
  SELECT id, slug, title_en, title_vi, summary_en, summary_vi, role_en, role_vi, start_month, end_month, featured, position, case_study, published_at, updated_at, omitted_locales
  FROM public.projects
  WHERE state = 'published' AND visibility = 'public';

CREATE VIEW public.public_project_links WITH (security_barrier = true) AS
  SELECT l.id, l.project_id, l.url, l.label_en, l.label_vi, l.verified, l.checked_on, l.position
  FROM public.project_links l
  JOIN public.public_projects p ON p.id = l.project_id
  WHERE l.verified;

CREATE VIEW public.public_resumes WITH (security_barrier = true) AS
  SELECT r.id, r.locale, r.media_id, r.updated_on, r.filename, r.published_at, r.updated_at
  FROM public.resumes r
  JOIN public.public_media m ON m.id = r.media_id
  WHERE r.state = 'published' AND r.visibility = 'public' AND m.kind = 'document';

CREATE VIEW public.public_skills WITH (security_barrier = true) AS
  SELECT s.id, s.group_id, s.name, s.position
  FROM public.skills s
  JOIN public.public_skill_groups g ON g.id = s.group_id;

CREATE VIEW public.public_experience_skills WITH (security_barrier = true) AS
  SELECT es.experience_id, es.skill_id
  FROM public.experience_skills es
  JOIN public.public_experiences e ON e.id = es.experience_id
  JOIN public.public_skills s ON s.id = es.skill_id;

CREATE VIEW public.public_project_skills WITH (security_barrier = true) AS
  SELECT ps.project_id, ps.skill_id
  FROM public.project_skills ps
  JOIN public.public_projects p ON p.id = ps.project_id
  JOIN public.public_skills s ON s.id = ps.skill_id;

CREATE VIEW public.public_experience_projects WITH (security_barrier = true) AS
  SELECT ep.experience_id, ep.project_id
  FROM public.experience_projects ep
  JOIN public.public_experiences e ON e.id = ep.experience_id
  JOIN public.public_projects p ON p.id = ep.project_id;

GRANT SELECT ON
  public.public_media, public.public_profile, public.public_contact_channel,
  public.public_social_profiles, public.public_experiences, public.public_education,
  public.public_skill_groups, public.public_projects, public.public_project_links,
  public.public_resumes, public.public_skills, public.public_experience_skills,
  public.public_project_skills, public.public_experience_projects
  TO app_runtime;
