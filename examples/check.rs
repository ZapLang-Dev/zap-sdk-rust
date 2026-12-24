use std::collections::HashMap;
use zepa_sdk::agent::{Tool, ToolRegistry};
use zepa_sdk::Client;

fn main() {
    let zepa = Client::default();
    match zepa.check(".") {
        Ok(r) => println!("ok: {} diagnostics: {}", r.ok, r.diagnostics.len()),
        Err(e) => println!("check error: {}", e),
    }
    let mut tools = ToolRegistry::new(vec!["fs.read:./data".into(), "pure:".into()]);
    tools.define(Tool {
        name: "read_note".into(),
        description: String::new(),
        input_schema: vec![("path".into(), "string".into())],
        permission: "fs.read".into(),
        retry: 0,
        handler: Box::new(|i| Ok(i["path"].clone())),
    });
    let mut input = HashMap::new();
    input.insert("path".to_string(), "./data/n.txt".to_string());
    println!("{:?}", tools.call("read_note", &input, "./data/n.txt"));
    println!("{:?}", tools.audit);
}
