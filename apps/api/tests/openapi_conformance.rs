//! Feature 005 contract gate: real requests and responses of every operation tagged
//! `owner-portfolio`, `owner-media` or `public` validated against the generated OpenAPI document.
//!
//! `make contract-check` only proves the document regenerates the same; this proves it describes
//! the wire. For each JSON body (request and 2xx response): every required property present, every
//! key declared (no undeclared or snake_case leftovers), every value of the declared type or enum.
//! The test fails if a JSON operation of those tags is never exercised, so a new route must be
//! added here.
mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use api::features::identity::sessions::{self, Level};
use api::features::media::Media;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::identity::*;
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const TAGS: [&str; 3] = ["owner-portfolio", "owner-media", "public"];

// --- A small validator for the subset utoipa emits -------------------------------------------

struct Doc(Value);

impl Doc {
    fn resolve<'a>(&'a self, s: &'a Value) -> &'a Value {
        match s.get("$ref").and_then(Value::as_str) {
            Some(r) => {
                let name = r.trim_start_matches("#/components/schemas/");
                self.resolve(&self.0["components"]["schemas"][name])
            }
            None => s,
        }
    }

    /// Declared properties and required names of an object schema, through `allOf`.
    fn shape(&self, s: &Value, props: &mut serde_json::Map<String, Value>, req: &mut Vec<String>) {
        let s = self.resolve(s);
        if let Some(p) = s.get("properties").and_then(Value::as_object) {
            props.extend(p.clone());
        }
        if let Some(r) = s.get("required").and_then(Value::as_array) {
            req.extend(r.iter().filter_map(|v| v.as_str().map(str::to_owned)));
        }
        for part in s
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            self.shape(part, props, req);
        }
    }

    fn check(&self, s: &Value, v: &Value, at: &str, errs: &mut Vec<String>) {
        let s = self.resolve(s);
        for key in ["oneOf", "anyOf"] {
            if let Some(branches) = s.get(key).and_then(Value::as_array) {
                let ok = branches.iter().any(|b| {
                    let mut e = Vec::new();
                    self.check(b, v, at, &mut e);
                    e.is_empty()
                });
                if !ok {
                    errs.push(format!("{at}: matches no {key} branch: {v}"));
                }
                return;
            }
        }
        if let Some(allowed) = s.get("enum").and_then(Value::as_array)
            && !allowed.contains(v)
        {
            errs.push(format!("{at}: {v} not in enum {allowed:?}"));
        }
        let types: Vec<&str> = match s.get("type") {
            Some(Value::String(t)) => vec![t.as_str()],
            Some(Value::Array(ts)) => ts.iter().filter_map(Value::as_str).collect(),
            _ if s.get("allOf").is_some() || s.get("properties").is_some() => vec!["object"],
            _ => vec![],
        };
        if !types.is_empty() {
            let ok = types.iter().any(|t| match *t {
                "null" => v.is_null(),
                "string" => v.is_string(),
                "boolean" => v.is_boolean(),
                "integer" => v.is_i64() || v.is_u64(),
                "number" => v.is_number(),
                "array" => v.is_array(),
                "object" => v.is_object(),
                _ => true,
            });
            if !ok {
                errs.push(format!("{at}: {v} is not {types:?}"));
                return;
            }
        }
        if let Some(items) = v.as_array() {
            if let Some(item) = s.get("items") {
                for (i, x) in items.iter().enumerate() {
                    self.check(item, x, &format!("{at}[{i}]"), errs);
                }
            }
            return;
        }
        let Some(obj) = v.as_object() else { return };
        let (mut props, mut req) = (serde_json::Map::new(), Vec::new());
        self.shape(s, &mut props, &mut req);
        for r in &req {
            if !obj.contains_key(r) {
                errs.push(format!("{at}: required `{r}` missing"));
            }
        }
        if props.is_empty() {
            return; // a free-form object (e.g. stored attention problems)
        }
        for (k, x) in obj {
            match props.get(k) {
                Some(ps) => self.check(ps, x, &format!("{at}.{k}"), errs),
                None => errs.push(format!("{at}: key `{k}` is not in the schema")),
            }
        }
    }

    fn operation(&self, method: &str, template: &str) -> &Value {
        let op = &self.0["paths"][template][method];
        assert!(op.is_object(), "{method} {template} is not documented");
        op
    }
}

fn snake_keys(v: &Value, at: &str, errs: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                if k.contains('_') {
                    errs.push(format!("{at}: snake_case key `{k}`"));
                }
                snake_keys(x, &format!("{at}.{k}"), errs);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| snake_keys(x, at, errs)),
        _ => {}
    }
}

// --- The walk --------------------------------------------------------------------------------

struct Walk {
    doc: Doc,
    b: Browser,
    csrf: String,
    covered: BTreeSet<(String, String)>,
    errs: Vec<String>,
}

impl Walk {
    fn json_schema(content: &Value) -> Option<&Value> {
        content.get("application/json").map(|c| &c["schema"])
    }

    /// Sends a JSON request, validating the body and the 2xx response against `template`.
    async fn call(
        &mut self,
        method: &str,
        template: &str,
        path: &str,
        body: Option<Value>,
    ) -> Value {
        let op = self.doc.operation(method, template).clone();
        let tag = format!("{method} {template}");
        if let Some(b) = &body {
            match op["requestBody"]["content"].get("application/json") {
                Some(c) => {
                    self.doc
                        .check(&c["schema"], b, &format!("{tag} request"), &mut self.errs);
                    snake_keys(b, &format!("{tag} request"), &mut self.errs);
                }
                None => self
                    .errs
                    .push(format!("{tag}: sent JSON, no JSON request body documented")),
            }
        }
        let csrf = self.csrf.clone();
        let r = self
            .b
            .request(&method.to_uppercase(), path, body, Some(&csrf))
            .await;
        self.response(&op, &tag, r.status, &r.text)
    }

    fn response(&mut self, op: &Value, tag: &str, status: StatusCode, text: &str) -> Value {
        assert!(status.is_success(), "{tag}: {status} {text}");
        self.covered.insert(
            tag.split_once(' ')
                .map(|(m, p)| (m.into(), p.into()))
                .unwrap(),
        );
        let documented = &op["responses"][status.as_str()];
        assert!(
            documented.is_object(),
            "{tag}: status {status} is not documented"
        );
        if text.is_empty() {
            return Value::Null;
        }
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        match Self::json_schema(&documented["content"]) {
            Some(schema) => {
                let schema = schema.clone();
                self.doc
                    .check(&schema, &v, &format!("{tag} response"), &mut self.errs);
                snake_keys(&v, &format!("{tag} response"), &mut self.errs);
            }
            None => self.errs.push(format!("{tag}: JSON body, none documented")),
        }
        v
    }

    async fn multipart(
        &mut self,
        template: &str,
        path: &str,
        parts: &[(&str, Option<&str>, Vec<u8>)],
    ) -> Value {
        let op = self.doc.operation("post", template).clone();
        let boundary = "nnk-conformance-boundary";
        let mut body = Vec::new();
        for (name, file, bytes) in parts {
            body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
            let cd = match file {
                Some(f) => format!(
                    "Content-Disposition: form-data; name=\"{name}\"; filename=\"{f}\"\r\n\r\n"
                ),
                None => format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n"),
            };
            body.extend_from_slice(cd.as_bytes());
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"\r\n");
        }
        body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
        let req = Request::builder()
            .method("POST")
            .uri(format!("/api/v1{path}"))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .header("origin", ORIGIN)
            .header("x-csrf-token", &self.csrf)
            .header(
                "cookie",
                format!("nnk_session={}", self.b.jar["nnk_session"]),
            )
            .body(Body::from(body))
            .unwrap();
        let res = send(self.b.app.clone(), req).await;
        let status = res.status();
        let text = body_text(res).await;
        self.response(&op, &format!("post {template}"), status, &text)
    }
}

fn fixture(rel: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/media")
            .join(rel),
    )
    .unwrap()
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = false)]
async fn every_005_operation_matches_the_document(admin: PgPool) {
    let pool = runtime_pool(&admin).await;
    let owner = provision(&pool, true).await;
    let s = sessions::create(&pool, owner, Level::Full, "192.0.2.1", "Test")
        .await
        .unwrap();
    let root = std::env::temp_dir().join(format!("nnk-conformance-{}", Uuid::new_v4()));
    let mut b = Browser::new(pool.clone(), "192.0.2.90:4000");
    b.app = with_peer(
        api::build_app(state(pool).with_media(Media::on_disk(&root))),
        "192.0.2.90:4000",
    );
    b.jar
        .insert("nnk_session".into(), s.token.expose().to_owned());
    let mut w = Walk {
        doc: Doc(serde_json::from_str(&api::openapi::json()).unwrap()),
        b,
        csrf: sessions::csrf_token(s.token.expose()),
        covered: BTreeSet::new(),
        errs: Vec::new(),
    };

    // Media: an image (used by the profile and a case study) and a PDF (the résumé).
    let image = w
        .multipart(
            "/owner/media",
            "/owner/media",
            &[
                (
                    "file",
                    Some("portrait.png"),
                    fixture("accepted/text-chunk.png"),
                ),
                ("rights", None, b"mine".to_vec()),
                ("altEn", None, b"Portrait".to_vec()),
                ("altVi", None, "Chân dung".as_bytes().to_vec()),
            ],
        )
        .await;
    let img = id(&image);
    let pdf = w
        .multipart(
            "/owner/media",
            "/owner/media",
            &[
                ("file", Some("cv.pdf"), fixture("accepted/metadata.pdf")),
                ("rights", None, b"mine".to_vec()),
            ],
        )
        .await;
    let doc_id = id(&pdf);
    w.call("get", "/owner/media", "/owner/media", None).await;
    w.call(
        "get",
        "/owner/media/{id}",
        &format!("/owner/media/{img}"),
        None,
    )
    .await;
    w.call(
        "put",
        "/owner/media/{id}",
        &format!("/owner/media/{img}"),
        Some(
            json!({"version": 1, "altEn": "Portrait", "altVi": "Chân dung", "rights": "mine",
                    "captionEn": "Me", "captionVi": "Tôi", "decorative": false, "omittedLocales": []}),
        ),
    )
    .await;
    w.multipart(
        "/owner/media/{id}/replace",
        &format!("/owner/media/{img}/replace"),
        &[
            ("version", None, b"2".to_vec()),
            ("file", Some("p.png"), fixture("accepted/text-chunk.png")),
        ],
    )
    .await;

    // Singletons.
    w.call("get", "/owner/profile", "/owner/profile", None)
        .await;
    w.call("put", "/owner/profile", "/owner/profile", Some(json!({
        "version": 0, "nameEn": "Khanh", "nameVi": "Khánh", "roleEn": "Engineer", "roleVi": "Kỹ sư",
        "positioningEn": "Backend", "positioningVi": "Máy chủ", "bioShortEn": "Hi", "bioShortVi": "Chào",
        "bioLongEn": ["Long"], "bioLongVi": ["Dài"], "locationEn": "Hanoi", "locationVi": "Hà Nội",
        "availabilityEn": "Open", "availabilityVi": "Sẵn sàng", "nameConfirmed": true,
        "portraitId": img, "shareImageId": null, "omittedLocales": []
    }))).await;
    w.call(
        "post",
        "/owner/{type}/publish",
        "/owner/profile/publish",
        Some(json!({"version": 1, "visibility": "public", "alsoPublishMedia": true})),
    )
    .await;
    w.call(
        "put",
        "/owner/{type}/visibility",
        "/owner/profile/visibility",
        Some(json!({"version": 2, "visibility": "public"})),
    )
    .await;
    w.call("get", "/owner/contact", "/owner/contact", None)
        .await;
    w.call(
        "put",
        "/owner/contact",
        "/owner/contact",
        Some(json!({"version": 0, "address": "me@example.com",
        "responseTimeEn": "A day", "responseTimeVi": "Một ngày", "omittedLocales": []})),
    )
    .await;
    w.call(
        "post",
        "/owner/{type}/publish",
        "/owner/contact/publish",
        Some(json!({"version": 1, "visibility": "public"})),
    )
    .await;

    // List types: create, list, get, save, order, publish as public.
    let social = w
        .call(
            "post",
            "/owner/social-profiles",
            "/owner/social-profiles",
            Some(json!({
        "version": 0, "platform": "github", "url": "https://github.com/nnk", "labelEn": "GitHub",
        "labelVi": "GitHub", "verified": true, "checkedOn": "2026-12-01", "omittedLocales": []})),
        )
        .await;
    let group = w
        .call(
            "post",
            "/owner/skill-groups",
            "/owner/skill-groups",
            Some(json!({
        "version": 0, "areaEn": "Backend", "areaVi": "Máy chủ", "omittedLocales": [],
        "skills": [{"name": "Rust"}, {"name": "SQL"}]})),
        )
        .await;
    let rust = group["skills"][0]["id"].clone();
    let project_body = |version: i32| {
        json!({
            "version": version, "slug": "atlas", "titleEn": "Atlas", "titleVi": "Atlas",
            "summaryEn": "S", "summaryVi": "Tóm tắt", "roleEn": "Lead", "roleVi": "Trưởng nhóm",
            "startMonth": "2024-02", "endMonth": "2024-08", "featured": 1, "omittedLocales": [],
            "links": [{"url": "https://example.com/repo", "labelEn": "Code", "labelVi": "Mã",
                       "verified": true, "checkedOn": "2026-12-01"}],
            "skillIds": [rust],
            "caseStudy": {
                "overview": {"team": {"en": "Two", "vi": "Hai"}},
                "context": [{"en": "Why", "vi": "Vì sao"}],
                "architecture": {"text": [{"en": "API", "vi": "API"}], "diagrams": [img]},
                "challenges": [{"challenge": {"en": "Load", "vi": "Tải"}, "solution": {"en": "Cache", "vi": "Bộ đệm"}}],
                "screenshots": [img],
                "results": [
                    {"text": {"en": "Faster", "vi": "Nhanh"}, "evidenceUrl": "https://example.com/proof"},
                    {"text": {"en": "Cheaper", "vi": "Rẻ"}, "evidenceNote": "Private note"}
                ]
            }
        })
    };
    let project = w
        .call(
            "post",
            "/owner/projects",
            "/owner/projects",
            Some(project_body(0)),
        )
        .await;
    let experience = w
        .call(
            "post",
            "/owner/experiences",
            "/owner/experiences",
            Some(json!({
        "version": 0, "organizationEn": "Acme", "organizationVi": "Acme", "titleEn": "Engineer",
        "titleVi": "Kỹ sư", "kind": "full-time", "startMonth": "2023-01", "endMonth": null,
        "locationEn": "Hanoi", "locationVi": "Hà Nội", "remote": true,
        "contributionsEn": ["Built"], "contributionsVi": ["Xây"], "omittedLocales": [],
        "skillIds": [rust], "projectIds": [id(&project)]})),
        )
        .await;
    let education = w
        .call(
            "post",
            "/owner/education",
            "/owner/education",
            Some(json!({
        "version": 0, "institutionEn": "HUST", "institutionVi": "ĐHBK", "qualificationEn": "BSc",
        "qualificationVi": "Cử nhân", "fieldEn": "CS", "fieldVi": "KHMT", "startMonth": "2018-09",
        "endMonth": "2022-06", "notesEn": "Notes", "notesVi": "Ghi chú", "omittedLocales": []})),
        )
        .await;

    for (seg, item) in [
        ("social-profiles", &social),
        ("skill-groups", &group),
        ("projects", &project),
        ("experiences", &experience),
        ("education", &education),
    ] {
        let one = format!("/owner/{seg}");
        let list_t = format!("/owner/{seg}");
        let item_t = format!("/owner/{seg}/{{id}}");
        let order_t = format!("/owner/{seg}/order");
        w.call("get", &list_t, &one, None).await;
        let got = w
            .call("get", &item_t, &format!("{one}/{}", id(item)), None)
            .await;
        // Save what was read back (as a client would), with only the input fields.
        let input_schema =
            w.doc.operation("put", &item_t)["requestBody"]["content"]["application/json"]["schema"]
                .clone();
        let input = w.doc.resolve(&input_schema).clone();
        let mut props = serde_json::Map::new();
        w.doc.shape(&input, &mut props, &mut Vec::new());
        let mut body = serde_json::Map::new();
        for k in props.keys() {
            let v = match (k.as_str(), &got[k]) {
                ("skills", s) => json!(s.as_array().unwrap().iter().map(|x| json!({"id": x["id"], "name": x["name"]})).collect::<Vec<_>>()),
                ("links", l) => json!(l.as_array().unwrap().iter().map(|x| json!({"url": x["url"], "labelEn": x["labelEn"], "labelVi": x["labelVi"], "verified": x["verified"], "checkedOn": x["checkedOn"]})).collect::<Vec<_>>()),
                ("startMonth" | "endMonth", Value::Null) => continue,
                (_, v) => v.clone(),
            };
            body.insert(k.clone(), v);
        }
        let saved = w
            .call(
                "put",
                &item_t,
                &format!("{one}/{}", id(item)),
                Some(Value::Object(body)),
            )
            .await;
        w.call(
            "put",
            &order_t,
            &format!("{one}/order"),
            Some(json!({"ids": [id(item)]})),
        )
        .await;
        w.call(
            "post",
            "/owner/{type}/{id}/publish",
            &format!("{one}/{}/publish", id(item)),
            Some(json!({"version": saved["version"], "visibility": "public"})),
        )
        .await;
    }

    // Résumé (publishing it also publishes its PDF).
    let cv = w
        .call(
            "put",
            "/owner/resumes/{locale}",
            "/owner/resumes/en",
            Some(json!({
        "version": 0, "mediaId": doc_id, "filename": "CV.pdf", "updatedOn": "2026-12-01"})),
        )
        .await;
    w.call("get", "/owner/resumes", "/owner/resumes", None)
        .await;
    w.call(
        "post",
        "/owner/{type}/{id}/publish",
        &format!("/owner/resumes/{}/publish", id(&cv)),
        Some(json!({"version": 1, "visibility": "public"})),
    )
    .await;

    // The owner preview has the public project shape.
    w.call(
        "get",
        "/owner/projects/{id}/preview",
        &format!("/owner/projects/{}/preview?locale=en", id(&project)),
        None,
    )
    .await;

    // The home preview has the public portfolio shape.
    w.call(
        "get",
        "/owner/profile/preview",
        "/owner/profile/preview?locale=vi",
        None,
    )
    .await;

    // Public reads, while everything is published.
    w.call(
        "get",
        "/public/portfolio",
        "/public/portfolio?locale=en",
        None,
    )
    .await;
    w.call(
        "get",
        "/public/projects/{slug}",
        "/public/projects/atlas?locale=vi",
        None,
    )
    .await;
    w.call("get", "/public/sitemap", "/public/sitemap", None)
        .await;

    // The remaining transitions on the experience, and the overview with a schedule pending.
    let e = format!("/owner/experiences/{}", id(&experience));
    let st = w
        .call(
            "post",
            "/owner/{type}/{id}/unpublish",
            &format!("{e}/unpublish"),
            Some(json!({"version": 3})),
        )
        .await;
    let at = (time::OffsetDateTime::now_utc() + time::Duration::hours(2))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let st = w
        .call(
            "post",
            "/owner/{type}/{id}/schedule",
            &format!("{e}/schedule"),
            Some(json!({"version": st["version"], "at": at})),
        )
        .await;
    sqlx::query("UPDATE education SET attention = '[{\"field\":\"institution\",\"locale\":\"vi\",\"code\":\"missing-locale\",\"message\":\"x\"}]'")
        .execute(&admin).await.unwrap();
    let overview = w
        .call("get", "/owner/portfolio", "/owner/portfolio", None)
        .await;
    assert!(
        overview["nextScheduled"].is_object() && overview["attention"][0].is_object(),
        "{overview}"
    );
    let st = w
        .call(
            "post",
            "/owner/{type}/{id}/cancel-schedule",
            &format!("{e}/cancel-schedule"),
            Some(json!({"version": st["version"]})),
        )
        .await;
    let st = w
        .call(
            "post",
            "/owner/{type}/{id}/archive",
            &format!("{e}/archive"),
            Some(json!({"version": st["version"]})),
        )
        .await;
    let st = w
        .call(
            "post",
            "/owner/{type}/{id}/restore",
            &format!("{e}/restore"),
            Some(json!({"version": st["version"]})),
        )
        .await;
    w.call(
        "put",
        "/owner/{type}/{id}/visibility",
        &format!("{e}/visibility"),
        Some(json!({"version": st["version"], "visibility": "private"})),
    )
    .await;
    w.call(
        "post",
        "/owner/{type}/unpublish",
        "/owner/contact/unpublish",
        Some(json!({"version": 2})),
    )
    .await;

    // The content activity page (T040): typed `details` and `subject` on the events written above.
    let events = w
        .call(
            "get",
            "/owner/security-events",
            "/owner/security-events?group=content&limit=50",
            None,
        )
        .await;
    assert!(
        events["items"].as_array().is_some_and(|i| !i.is_empty()
            && i.iter()
                .all(|e| e["subject"].is_object() || e["type"] == "content_imported")),
        "{events}"
    );

    // Every JSON operation of the 005 tags was exercised.
    let mut missing = Vec::new();
    for (path, ops) in w.doc.0["paths"].as_object().unwrap() {
        for (method, op) in ops.as_object().unwrap() {
            let tagged = op["tags"]
                .as_array()
                .is_some_and(|t| t.iter().any(|x| TAGS.contains(&x.as_str().unwrap_or(""))));
            let json_io = op["requestBody"]["content"]
                .get("application/json")
                .is_some()
                || op["responses"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .any(|(code, r)| {
                        code.starts_with('2') && r["content"].get("application/json").is_some()
                    });
            if tagged && json_io && !w.covered.contains(&(method.clone(), path.clone())) {
                missing.push(format!("{method} {path}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(missing.is_empty(), "operations not exercised: {missing:#?}");
    assert!(
        w.errs.is_empty(),
        "{} contract mismatches:\n{}",
        w.errs.len(),
        w.errs.join("\n")
    );
}

/// The validator itself rejects the defects this gate exists for.
#[test]
fn the_validator_catches_casing_missing_and_extra_keys() {
    let doc = Doc(serde_json::from_str(&api::openapi::json()).unwrap());
    let input = json!({"$ref": "#/components/schemas/ProjectInput"});
    let mut errs = Vec::new();
    doc.check(
        &input,
        &json!({"title_en": "x", "slug": "a"}),
        "snake",
        &mut errs,
    );
    assert!(
        errs.iter()
            .any(|e| e.contains("`title_en` is not in the schema")),
        "{errs:?}"
    );
    assert!(
        errs.iter()
            .any(|e| e.contains("required `startMonth` missing")),
        "{errs:?}"
    );
    let mut errs = Vec::new();
    doc.check(
        &input,
        &json!({"slug": "a", "startMonth": 5, "version": 0}),
        "type",
        &mut errs,
    );
    assert!(errs.iter().any(|e| e.contains("startMonth")), "{errs:?}");
    let mut errs = Vec::new();
    snake_keys(&json!({"a": [{"b_c": 1}]}), "x", &mut errs);
    assert_eq!(errs.len(), 1);
}
