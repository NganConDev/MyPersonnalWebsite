//! Publish validation (005 FR-006, data model "Validation summary"). Collects every problem so
//! the owner sees them all at once; never stops at the first.

use crate::core::error::{ApiError, FieldProblem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    Vi,
}

impl Locale {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Vi => "vi",
        }
    }
}

/// Collects problems for one item. `omitted_locales` is the item's own list (at most one of
/// `en`/`vi`); that locale is exempt from completeness checks.
pub struct Validator {
    omitted: Option<Locale>,
    problems: Vec<FieldProblem>,
}

fn blank(s: Option<&str>) -> bool {
    s.is_none_or(|s| s.trim().is_empty())
}

impl Validator {
    pub fn new(omitted_locales: &[String]) -> Self {
        let mut v = Self {
            omitted: None,
            problems: Vec::new(),
        };
        match omitted_locales {
            [] => {}
            [one] if one == "en" => v.omitted = Some(Locale::En),
            [one] if one == "vi" => v.omitted = Some(Locale::Vi),
            _ => v.push(
                "omittedLocales",
                None,
                "invalid-omitted-locales",
                "Omit at most one locale, either en or vi.",
            ),
        }
        v
    }

    fn push(&mut self, field: &str, locale: Option<Locale>, code: &'static str, message: &str) {
        self.problems.push(FieldProblem {
            field: field.to_owned(),
            locale: locale.map(|l| l.as_str().to_owned()),
            code,
            message: message.to_owned(),
        });
    }

    fn active_locales(&self) -> impl Iterator<Item = Locale> {
        let omitted = self.omitted;
        [Locale::En, Locale::Vi]
            .into_iter()
            .filter(move |l| Some(*l) != omitted)
    }

    /// A required localized field: every non-omitted locale must be non-blank.
    pub fn localized(&mut self, field: &str, en: Option<&str>, vi: Option<&str>) {
        let locales: Vec<Locale> = self.active_locales().collect();
        for l in locales {
            let value = if l == Locale::En { en } else { vi };
            if blank(value) {
                self.push(
                    field,
                    Some(l),
                    "missing-locale",
                    "This field is required in this language.",
                );
            }
        }
    }

    /// An optional localized field (003 D6): absent in every locale is fine; present in one means
    /// present in every non-omitted locale, so the public site never shows a half translation.
    pub fn optional_localized(&mut self, field: &str, en: Option<&str>, vi: Option<&str>) {
        if blank(en) && blank(vi) {
            return;
        }
        self.localized(field, en, vi);
    }

    /// An optional localized list kept as one array per locale (e.g. `bioLong`): empty in every
    /// locale is fine; otherwise each non-omitted locale needs as many non-blank entries as the
    /// longest one.
    pub fn optional_list(&mut self, field: &str, en: &[String], vi: &[String]) {
        let filled = |a: &[String]| a.iter().filter(|s| !s.trim().is_empty()).count();
        let want = filled(en).max(filled(vi));
        if want == 0 {
            return;
        }
        let locales: Vec<Locale> = self.active_locales().collect();
        for l in locales {
            let have = if l == Locale::En {
                filled(en)
            } else {
                filled(vi)
            };
            if have < want {
                self.push(
                    field,
                    Some(l),
                    "missing-locale",
                    "Every entry needs this language too.",
                );
            }
        }
    }

    /// A required field that is not localized.
    pub fn required(&mut self, field: &str) {
        self.push(field, None, "required", "This field is required.");
    }

    /// Experience contributions: 1–5 non-blank entries in each non-omitted locale.
    pub fn contributions(&mut self, field: &str, en: &[String], vi: &[String]) {
        let locales: Vec<Locale> = self.active_locales().collect();
        for l in locales {
            let items = if l == Locale::En { en } else { vi };
            let filled = items.iter().filter(|s| !s.trim().is_empty()).count();
            if filled == 0 || filled > 5 || filled != items.len() {
                self.push(
                    field,
                    Some(l),
                    "contributions-count",
                    "Add one to five contributions, none empty.",
                );
            }
        }
    }

    /// An image used by the item: needs alt text in each non-omitted locale unless decorative.
    pub fn image_alt(
        &mut self,
        field: &str,
        decorative: bool,
        alt_en: Option<&str>,
        alt_vi: Option<&str>,
    ) {
        if decorative {
            return;
        }
        let locales: Vec<Locale> = self.active_locales().collect();
        for l in locales {
            let value = if l == Locale::En { alt_en } else { alt_vi };
            if blank(value) {
                self.push(
                    field,
                    Some(l),
                    "alt-required",
                    "Describe the image, or mark it decorative.",
                );
            }
        }
    }

    /// A case-study result: evidence is mandatory and must be an https URL.
    /// A result claim needs evidence (003 rule 5): a private note or a public link. A link, when
    /// given, must be https. Problems are reported on `field` (the link's field).
    pub fn evidence(&mut self, field: &str, url: Option<&str>, note: Option<&str>) {
        match url {
            Some(u) if !blank(Some(u)) => self.https_url(field, u),
            _ if !blank(note) => {}
            _ => self.push(
                field,
                None,
                "evidence-required",
                "Add a private evidence note or a link that backs this result.",
            ),
        }
    }

    /// A link the item publishes (social, project, evidence): https only.
    pub fn https_url(&mut self, field: &str, url: &str) {
        if !is_https_url(url) {
            self.push(field, None, "url-not-https", "Use a full https:// address.");
        }
    }

    /// Project slug: kebab-case, at most 80 characters.
    pub fn slug(&mut self, field: &str, slug: &str) {
        if !is_kebab_slug(slug) {
            self.push(
                field,
                None,
                "invalid-slug",
                "Use lowercase letters, digits and single hyphens (max 80).",
            );
        }
    }

    /// Résumé entry: the media must be a document and the download name must end in `.pdf`.
    pub fn resume(&mut self, field: &str, media_is_document: bool, filename: &str) {
        if !media_is_document {
            self.push(field, None, "not-a-document", "Pick a PDF document.");
        }
        let f = filename.trim();
        if f.is_empty() || f.chars().count() > 100 || !f.to_ascii_lowercase().ends_with(".pdf") {
            self.push(
                field,
                None,
                "invalid-filename",
                "File name must end in .pdf (max 100 characters).",
            );
        }
    }

    pub fn problems(&self) -> &[FieldProblem] {
        &self.problems
    }

    pub fn finish(self) -> Result<(), Vec<FieldProblem>> {
        if self.problems.is_empty() {
            Ok(())
        } else {
            Err(self.problems)
        }
    }

    /// `finish` mapped to the `422 publish-invalid` response.
    pub fn into_result(self) -> Result<(), ApiError> {
        self.finish()
            .map_err(|problems| ApiError::PublishInvalid { problems })
    }
}

pub fn is_kebab_slug(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && !s.starts_with('-')
        && !s.ends_with('-')
        && !s.contains("--")
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `https://host[:port][/…]`: non-empty host, no credentials, no whitespace or control chars.
pub fn is_https_url(u: &str) -> bool {
    if u.len() > 2048 || u.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(rest) = u
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .map(|_| &u[8..])
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit_once(':').map_or(authority, |(h, port)| {
        if port.bytes().all(|b| b.is_ascii_digit()) {
            h
        } else {
            authority
        }
    });
    !authority.contains('@')
        && !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        && !host.starts_with(['.', '-'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(v: Validator) -> Vec<(String, Option<String>, &'static str)> {
        v.problems
            .into_iter()
            .map(|p| (p.field, p.locale, p.code))
            .collect()
    }

    #[test]
    fn optional_text_is_all_or_nothing() {
        let mut v = Validator::new(&[]);
        v.optional_localized("location", None, Some("  "));
        v.optional_localized("notes", Some("Hi"), None);
        v.optional_list("bioLong", &["a".into(), "b".into()], &["x".into()]);
        v.optional_list("empty", &[], &[]);
        assert_eq!(
            codes(v),
            vec![
                ("notes".into(), Some("vi".into()), "missing-locale"),
                ("bioLong".into(), Some("vi".into()), "missing-locale"),
            ]
        );
        let mut v = Validator::new(&["vi".to_owned()]);
        v.optional_localized("notes", Some("Hi"), None);
        assert!(v.finish().is_ok(), "an omitted locale is not required");
    }

    #[test]
    fn complete_item_passes() {
        let mut v = Validator::new(&[]);
        v.localized("title", Some("Hi"), Some("Chào"));
        v.image_alt("portrait", false, Some("a"), Some("b"));
        v.evidence("results[0]", Some("https://example.com/x"), None);
        v.evidence("results[1]", None, Some("Measured in the 2025 load test."));
        assert!(v.finish().is_ok());
    }

    #[test]
    fn missing_locale_is_reported_per_locale_and_blank_counts() {
        let mut v = Validator::new(&[]);
        v.localized("title", Some("Hi"), Some("   "));
        v.localized("summary", None, None);
        assert_eq!(
            codes(v),
            vec![
                ("title".into(), Some("vi".into()), "missing-locale"),
                ("summary".into(), Some("en".into()), "missing-locale"),
                ("summary".into(), Some("vi".into()), "missing-locale"),
            ]
        );
    }

    #[test]
    fn omitted_locale_is_exempt() {
        let mut v = Validator::new(&["vi".into()]);
        v.localized("title", Some("Hi"), None);
        v.image_alt("img", false, Some("alt"), None);
        assert!(v.finish().is_ok());
        let mut v = Validator::new(&["en".into()]);
        v.localized("title", None, Some("Chào"));
        assert!(v.finish().is_ok());
        // The remaining locale is still required.
        let mut v = Validator::new(&["vi".into()]);
        v.localized("title", None, Some("Chào"));
        assert_eq!(codes(v).len(), 1);
    }

    #[test]
    fn omitting_both_or_unknown_locales_is_invalid() {
        for list in [vec!["en".into(), "vi".into()], vec!["fr".into()]] {
            let v = Validator::new(&list);
            assert_eq!(codes(v)[0].2, "invalid-omitted-locales");
        }
    }

    #[test]
    fn alt_required_unless_decorative() {
        let mut v = Validator::new(&[]);
        v.image_alt("cover", false, Some("ok"), None);
        v.image_alt("flourish", true, None, None);
        assert_eq!(
            codes(v),
            vec![("cover".into(), Some("vi".into()), "alt-required")]
        );
    }

    #[test]
    fn evidence_is_a_note_or_an_https_link() {
        let mut v = Validator::new(&[]);
        v.evidence("a", None, None);
        v.evidence("b", Some(" "), Some("  "));
        v.evidence("c", Some("http://example.com"), None);
        // A note does not excuse a bad link.
        v.evidence("d", Some("javascript:alert(1)"), Some("A note"));
        v.evidence("ok1", None, Some("A private note"));
        v.evidence("ok2", Some(" "), Some("A private note"));
        v.evidence("ok3", Some("https://example.com/proof"), None);
        let c = codes(v);
        assert_eq!(
            c.iter().map(|x| x.2).collect::<Vec<_>>(),
            vec![
                "evidence-required",
                "evidence-required",
                "url-not-https",
                "url-not-https"
            ]
        );
    }

    #[test]
    fn https_url_rules() {
        for ok in [
            "https://example.com",
            "HTTPS://Example.com/a?b#c",
            "https://a-b.example.org:8443/x",
        ] {
            assert!(is_https_url(ok), "{ok}");
        }
        for bad in [
            "http://example.com",
            "https://",
            "https:///x",
            "https://user:pw@example.com",
            "https://exa mple.com",
            "//example.com",
            "ftp://example.com",
            "https://.example.com",
            "https://exa_mple.com",
            "",
        ] {
            assert!(!is_https_url(bad), "{bad}");
        }
        assert!(!is_https_url(&format!(
            "https://e.com/{}",
            "a".repeat(2050)
        )));
    }

    #[test]
    fn slug_rules() {
        for ok in ["a", "my-project-2"] {
            assert!(is_kebab_slug(ok));
        }
        for bad in ["", "-a", "a-", "a--b", "A", "a_b", "a b", &"a".repeat(81)] {
            assert!(!is_kebab_slug(bad), "{bad}");
        }
    }

    #[test]
    fn resume_rules() {
        let mut v = Validator::new(&[]);
        v.resume("resume", true, "CV.PDF");
        assert!(v.finish().is_ok());
        let mut v = Validator::new(&[]);
        v.resume("resume", false, "cv.docx");
        assert_eq!(codes(v).len(), 2);
    }

    #[test]
    fn into_result_is_publish_invalid_with_all_problems() {
        let mut v = Validator::new(&[]);
        v.localized("a", None, None);
        match v.into_result() {
            Err(ApiError::PublishInvalid { problems }) => assert_eq!(problems.len(), 2),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn contributions_need_one_to_five_in_each_active_locale() {
        let some = |n: usize| vec!["did a thing".to_owned(); n];
        let mut v = Validator::new(&[]);
        v.contributions("c", &some(1), &some(5));
        assert!(v.problems().is_empty());
        let mut v = Validator::new(&[]);
        v.contributions("c", &some(0), &some(6));
        assert_eq!(v.problems().len(), 2);
        let mut v = Validator::new(&["vi".to_owned()]);
        v.contributions("c", &["x".to_owned(), " ".to_owned()], &[]);
        assert_eq!(v.problems().len(), 1, "blank entry in en; vi omitted");
        let mut v = Validator::new(&[]);
        v.required("address");
        assert_eq!(v.problems()[0].code, "required");
    }
}
