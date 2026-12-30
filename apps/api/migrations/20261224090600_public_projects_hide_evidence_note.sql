-- 005 amendment (2026-12-24, data-model "result evidence"): results[].evidence_note is owner-only.
-- The public view strips it, so no public read path can return it. Column list and order are
-- unchanged, so CREATE OR REPLACE keeps dependent grants.
CREATE OR REPLACE VIEW public.public_projects WITH (security_barrier = true) AS
  SELECT id, slug, title_en, title_vi, summary_en, summary_vi, role_en, role_vi, start_month,
         end_month, featured, position,
         CASE WHEN jsonb_typeof(case_study -> 'results') = 'array' THEN
           jsonb_set(case_study, '{results}',
             (SELECT coalesce(jsonb_agg(
                       CASE WHEN jsonb_typeof(r) = 'object' THEN r - 'evidence_note' ELSE r END
                       ORDER BY o), '[]'::jsonb)
              FROM jsonb_array_elements(case_study -> 'results') WITH ORDINALITY AS e(r, o)))
         ELSE case_study END AS case_study,
         published_at, updated_at, omitted_locales
  FROM public.projects
  WHERE state = 'published' AND visibility = 'public';
