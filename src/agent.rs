//! AI-agent tool registry: deny-by-default, schema errors as data,
//! audit log schema v1. Hashes are FNV-1a hex in this zero-dep
//! scaffold (stable, not cryptographic); SHA-256 needs a hash crate
//! decision by the owner. Never log secret values.

use std::collections::HashMap;

pub fn hash_hex(value: &str) -> String {
    // FNV-1a 64-bit, repeated with different seeds for 64 hex chars.
    let mut out = String::new();
    for seed in 0..4u64 {
        let mut h: u64 = 0xcbf29ce484222325 ^ seed.wrapping_mul(0x9e3779b97f4a7c15);
        for b in value.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        out.push_str(&format!("{:016x}", h));
    }
    out
}

/// "fs.read:./data" covers "./data" and "./data/x", not "./database".
pub fn grant_covers(grants: &[String], permission: &str, resource: &str) -> bool {
    let wanted = format!("{}:{}", permission, resource);
    grants.iter().any(|g| {
        g == &wanted
            || wanted.starts_with(&format!("{}/", g))
            || (resource.is_empty() && g == &format!("{}:", permission))
    })
}

pub type Input = HashMap<String, String>; // scaffold: string-valued inputs
pub type Handler = Box<dyn Fn(&Input) -> Result<String, String>>;

pub struct Tool {
    pub name: String,
    pub description: String,
    /// field -> type name; all listed fields required. Scaffold
    /// validates presence; typed values need a JSON value type.
    pub input_schema: Vec<(String, String)>,
    pub permission: String,
    pub retry: usize,
    pub handler: Handler,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEvent {
    pub seq: usize,
    pub agent_id: String,
    pub session_id: String,
    pub tool: String,
    pub input_hash: String,
    pub output_hash: Option<String>,
    pub permission: String, // allowed|denied|not_checked
    pub status: String,
    pub error: Option<String>,
    pub attempts: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub ok: bool,
    pub output: Option<String>,
    pub error: Option<String>,
    pub missing: Option<String>,
    pub permission: Option<String>,
}

pub struct ToolRegistry {
    pub grants: Vec<String>,
    pub max_steps: usize,
    pub agent_id: String,
    pub session_id: String,
    tools: HashMap<String, Tool>,
    pub audit: Vec<AuditEvent>,
}

impl ToolRegistry {
    pub fn new(grants: Vec<String>) -> Self {
        ToolRegistry {
            grants,
            max_steps: 50,
            agent_id: "agent".into(),
            session_id: "session".into(),
            tools: HashMap::new(),
            audit: Vec::new(),
        }
    }

    pub fn define(&mut self, tool: Tool) -> &mut Self {
        self.tools.insert(tool.name.clone(), tool);
        self
    }

    pub fn call(&mut self, name: &str, input: &Input, resource: &str) -> ToolResult {
        let seq = self.audit.len() + 1;
        let mut sorted: Vec<_> = input.iter().collect();
        sorted.sort();
        let input_repr = sorted
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join(",");
        let base = AuditEvent {
            seq,
            agent_id: self.agent_id.clone(),
            session_id: self.session_id.clone(),
            tool: name.into(),
            input_hash: hash_hex(&input_repr),
            output_hash: None,
            permission: String::new(),
            status: String::new(),
            error: None,
            attempts: None,
        };

        if seq > self.max_steps {
            self.audit.push(AuditEvent {
                permission: "not_checked".into(),
                status: "budget_exceeded".into(),
                error: Some("max_steps".into()),
                ..base
            });
            return ToolResult {
                ok: false,
                output: None,
                error: Some("budget_exceeded".into()),
                missing: None,
                permission: None,
            };
        }
        let tool = match self.tools.get(name) {
            Some(t) => t,
            None => {
                self.audit.push(AuditEvent {
                    permission: "not_checked".into(),
                    status: "unknown_tool".into(),
                    error: Some(name.into()),
                    ..base
                });
                return ToolResult {
                    ok: false,
                    output: None,
                    error: Some("unknown_tool".into()),
                    missing: None,
                    permission: None,
                };
            }
        };
        for (field, _typ) in &tool.input_schema {
            if !input.contains_key(field) {
                self.audit.push(AuditEvent {
                    permission: "not_checked".into(),
                    status: "schema_error".into(),
                    error: Some(field.clone()),
                    ..base
                });
                return ToolResult {
                    ok: false,
                    output: None,
                    error: Some("schema_error".into()),
                    missing: Some(field.clone()),
                    permission: None,
                };
            }
        }
        if !grant_covers(&self.grants, &tool.permission, resource) {
            let perm = tool.permission.clone();
            self.audit.push(AuditEvent {
                permission: "denied".into(),
                status: "permission_denied".into(),
                error: Some(perm.clone()),
                ..base
            });
            return ToolResult {
                ok: false,
                output: None,
                error: Some("permission_denied".into()),
                missing: None,
                permission: Some(perm),
            };
        }
        let mut last_err = String::new();
        for attempt in 0..=tool.retry {
            match (tool.handler)(input) {
                Ok(output) => {
                    self.audit.push(AuditEvent {
                        permission: "allowed".into(),
                        status: "ok".into(),
                        output_hash: Some(hash_hex(&output)),
                        attempts: Some(attempt + 1),
                        ..base
                    });
                    return ToolResult {
                        ok: true,
                        output: Some(output),
                        error: None,
                        missing: None,
                        permission: None,
                    };
                }
                Err(e) => last_err = e,
            }
        }
        self.audit.push(AuditEvent {
            permission: "allowed".into(),
            status: "tool_error".into(),
            error: Some(last_err),
            ..base
        });
        ToolResult {
            ok: false,
            output: None,
            error: Some("tool_error".into()),
            missing: None,
            permission: None,
        }
    }

    pub fn replay(&self) -> Vec<AuditEvent> {
        self.audit.clone()
    }
}
