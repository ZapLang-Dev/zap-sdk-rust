use std::collections::HashMap;
use zepa_sdk::agent::{grant_covers, Tool, ToolRegistry};
use zepa_sdk::parse_check_json;

#[test]
fn parse_v1_and_legacy() {
    let r = parse_check_json(r#"{"ok":false,"schema":"zepa.check","schema_version":1,"diagnostics":[{"code":"ZEPA-TYPE-001","severity":"error","file":"main.zp","line":1,"column":1,"message":"mismatch"}]}"#).unwrap();
    assert!(!r.ok);
    assert_eq!(r.schema_version, Some(1));
    assert_eq!(r.diagnostics[0].code.as_deref(), Some("ZEPA-TYPE-001"));
    let r =
        parse_check_json(r#"{"ok":false,"code":"ZEPA-TYPE-001","line":2,"message":"mismatch"}"#)
            .unwrap();
    assert_eq!(r.schema_version, None);
    assert_eq!(r.diagnostics[0].line, Some(2));
    assert!(parse_check_json("nope").is_err());
}

#[test]
fn agent_granted_denied_schema() {
    let mut r = ToolRegistry::new(vec!["fs.read:./data".into(), "pure:".into()]);
    r.define(Tool {
        name: "read_note".into(),
        description: String::new(),
        input_schema: vec![("path".into(), "string".into())],
        permission: "fs.read".into(),
        retry: 0,
        handler: Box::new(|i| Ok(i["path"].clone())),
    });
    r.define(Tool {
        name: "write_note".into(),
        description: String::new(),
        input_schema: vec![
            ("path".into(), "string".into()),
            ("content".into(), "string".into()),
        ],
        permission: "fs.write".into(),
        retry: 0,
        handler: Box::new(|_| Ok("written".into())),
    });
    r.define(Tool {
        name: "summarize".into(),
        description: String::new(),
        input_schema: vec![("text".into(), "string".into())],
        permission: "pure".into(),
        retry: 0,
        handler: Box::new(|_| Ok("hi".into())),
    });
    let mut input = HashMap::new();
    input.insert("path".to_string(), "./data/n.txt".to_string());
    assert!(r.call("read_note", &input, "./data/n.txt").ok);
    input.insert("content".to_string(), "x".to_string());
    assert_eq!(
        r.call("write_note", &input, "./data/n.txt")
            .error
            .as_deref(),
        Some("permission_denied")
    );
    let bad = r.call("summarize", &HashMap::new(), "");
    assert_eq!(bad.error.as_deref(), Some("schema_error"));
    assert_eq!(bad.missing.as_deref(), Some("text"));
    assert_eq!(r.audit.len(), 3);
    assert_eq!(r.audit[0].permission, "allowed");
    assert_eq!(r.audit[1].permission, "denied");
    assert_eq!(r.audit[2].permission, "not_checked");
}

#[test]
fn grants() {
    let g = vec!["fs.read:./data".to_string()];
    assert!(grant_covers(&g, "fs.read", "./data/a/b"));
    assert!(!grant_covers(&g, "fs.read", "./database"));
}
