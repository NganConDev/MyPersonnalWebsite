-- Feature 005 (marker for fixture content): the public site labels fixture-imported content
-- "Sample content". `--fixtures` writes `import_key` values starting 'fixture:' and refuses a
-- database holding any other row, so the profile's key says whether the public content is a
-- fixture. The view exposes only this boolean, never `import_key` itself. A column appended with
-- CREATE OR REPLACE keeps the existing grants.
CREATE OR REPLACE VIEW public.public_profile WITH (security_barrier = true) AS
  SELECT p.id, p.name_en, p.name_vi, p.role_en, p.role_vi, p.positioning_en, p.positioning_vi,
         p.bio_short_en, p.bio_short_vi, p.bio_long_en, p.bio_long_vi, p.location_en, p.location_vi,
         p.availability_en, p.availability_vi, p.name_confirmed,
         pm.id AS portrait_id, sm.id AS share_image_id,
         p.published_at, p.updated_at, p.omitted_locales,
         COALESCE(p.import_key LIKE 'fixture:%', false) AS is_sample
  FROM public.profile p
  LEFT JOIN public.public_media pm ON pm.id = p.portrait_id
  LEFT JOIN public.public_media sm ON sm.id = p.share_image_id
  WHERE p.state = 'published' AND p.visibility = 'public';
