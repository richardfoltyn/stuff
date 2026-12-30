use crate::{TestServer, WorkspaceTrust};
use lsp_server::ErrorCode;
use lsp_types::Uri;
use serde_json::{Value, json};
use std::fs;

#[test]
fn independent_settings_for_open_files_and_config_reload() {
    let root = tempfile::tempdir().unwrap();
    let nested = root.path().join("sub");
    fs::create_dir(&nested).unwrap();
    fs::write(root.path().join("stuff.toml"), "indent-width=2").unwrap();
    let config = nested.join("stuff.toml");
    fs::write(
        &config,
        "extend='../stuff.toml'\n[format]\nindent-style='tab'",
    )
    .unwrap();

    let mut server = TestServer::new(json!({}), WorkspaceTrust::Trusted);
    let outer = Uri::from_file_path(root.path().join("x.ado")).unwrap();
    let inner = Uri::from_file_path(nested.join("y.do")).unwrap();
    for uri in [&outer, &inner] {
        server.open(uri, "if 1 {\nsu x\n}\n");
    }
    assert_eq!(
        server.format(&inner).response_result.unwrap()[0]["newText"],
        "\tsu x\n"
    );
    assert_eq!(
        server.format(&outer).response_result.unwrap()[0]["newText"],
        "  su x\n"
    );

    fs::write(&config, "indent-width=0").unwrap();
    let error = server.format(&inner).response_result.unwrap_err();
    assert_eq!(error.code, ErrorCode::RequestFailed as i32);
    assert_eq!(
        server.format(&outer).response_result.unwrap()[0]["newText"],
        "  su x\n"
    );
    fs::write(&config, "force-exclude=true\n[format]\nexclude=['y.do']").unwrap();
    assert_eq!(server.format(&inner).response_result.unwrap(), Value::Null);
    fs::write(&config, "indent-width=3\n[format]\nexclude=['y.do']").unwrap();
    assert_eq!(
        server.format(&inner).response_result.unwrap()[0]["newText"],
        "   su x\n"
    );
}
