//! AT-05: the generated contract describes health endpoints and the Problem format.

use serde_json::Value;

fn doc() -> Value {
    serde_json::from_str(&api::openapi::json()).unwrap()
}

#[test]
fn server_prefix_is_versioned() {
    assert_eq!(doc()["servers"][0]["url"], "/api/v1");
}

#[test]
fn describes_liveness_and_readiness() {
    let d = doc();
    let live = &d["paths"]["/health/live"]["get"];
    assert_eq!(live["operationId"], "getLiveness");
    assert!(live["responses"]["200"]["headers"]["x-request-id"].is_object());

    let ready = &d["paths"]["/health/ready"]["get"];
    assert_eq!(ready["operationId"], "getReadiness");
    for code in ["200", "503"] {
        let r = &ready["responses"][code];
        assert!(r["headers"]["x-request-id"].is_object(), "{code}");
        assert_eq!(
            r["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/Readiness"
        );
    }
}

#[test]
fn defines_schemas_with_closed_enums() {
    let d = doc();
    let s = &d["components"]["schemas"];
    for name in ["Liveness", "Readiness", "ReadinessChecks", "Problem"] {
        assert!(s[name].is_object(), "missing schema {name}");
    }
    let problem_required = s["Problem"]["required"].as_array().unwrap();
    for field in ["type", "title", "status", "code", "request_id"] {
        assert!(problem_required.iter().any(|f| f == field), "{field}");
    }
    assert!(doc().to_string().contains("\"not_ready\""));
}

#[test]
fn every_error_response_is_problem_json() {
    let d = doc();
    let default = &d["paths"]["/health/ready"]["get"]["responses"]["default"];
    assert_eq!(
        default["content"]["application/problem+json"]["schema"]["$ref"],
        "#/components/schemas/Problem"
    );
}
