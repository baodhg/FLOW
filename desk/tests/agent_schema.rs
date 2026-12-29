use std::fs;
use std::path::Path;

use flow_desk::agent_launch::AgentSettings;
use schemars::schema_for;

#[test]
fn schema_cài_đặt_agent_khớp_với_kiểu_trong_mã() -> Result<(), Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/schemas/settings.json");
    let expected = format!(
        "{}\n",
        serde_json::to_string_pretty(&schema_for!(AgentSettings))?
    );
    if std::env::var_os("UPDATE_AGENT_SCHEMA").is_some() {
        fs::write(&path, &expected)?;
    }
    assert_eq!(
        fs::read_to_string(path).unwrap_or_default(),
        expected,
        "settings.json schema is stale; run UPDATE_AGENT_SCHEMA=1 cargo test -p flow-desk --test agent_schema"
    );
    Ok(())
}
