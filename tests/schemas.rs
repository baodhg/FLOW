use std::fs;
use std::path::Path;

use flow_local::output::schemas;

#[test]
fn schema_trong_docs_khớp_với_kiểu_trong_mã() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/schemas");
    let update = std::env::var_os("UPDATE_SCHEMAS").is_some();
    for (name, schema) in schemas() {
        let path = directory.join(format!("{name}.json"));
        let expected = format!("{}\n", serde_json::to_string_pretty(&schema).unwrap());
        if update {
            fs::create_dir_all(&directory).unwrap();
            fs::write(&path, &expected).unwrap();
        }
        let current = fs::read_to_string(&path).unwrap_or_default();
        assert!(
            current == expected,
            "{name}.json is stale; run UPDATE_SCHEMAS=1 cargo test --test schemas"
        );
    }
}

#[test]
fn schema_ask_liệt_kê_mã_loại_ý() {
    let (_, schema) = schemas()
        .into_iter()
        .find(|(name, _)| *name == "ask")
        .unwrap();
    let schema = serde_json::to_value(schema).unwrap();
    let codes =
        &schema["$defs"]["AskReport"]["properties"]["unverified_reasons"]["items"]["items"]["enum"];
    assert!(
        codes
            .as_array()
            .is_some_and(|values| values.iter().any(|v| v == "check_budget")
                && values.iter().any(|v| v == "unsupported_claim"))
    );
}
