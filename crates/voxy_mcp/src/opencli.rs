//! Deterministic OpenCLI Specification (`1.0.0-alpha.16`) generator from CLI command trees
//! and registered Voxy MCP `ToolDef` JSON Schemas.

use crate::code_mode::infer_tool_domain;
use crate::types::ToolDef;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const OPENCLI_SPEC_VERSION: &str = "1.0.0-alpha.16";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliChoice {
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliArity {
    pub min: usize,
    pub max: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliOption {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub required: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub persistent: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arity: Option<OpenCliArity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted_types: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<OpenCliChoice>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub metadata: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliArgument {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub required: bool,
    pub ordinal: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arity: Option<OpenCliArity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted_types: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<OpenCliChoice>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliCommand {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<OpenCliOption>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<OpenCliArgument>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<OpenCliCommand>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_codes: Option<BTreeMap<String, String>>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interactive: bool,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub metadata: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliInfo {
    pub title: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub binary: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliConventions {
    pub group_options: bool,
    pub option_argument_separator: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpenCliDocument {
    #[serde(rename = "opencli")]
    pub opencli_version: String,
    pub info: OpenCliInfo,
    pub conventions: OpenCliConventions,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<OpenCliOption>,
    pub commands: Vec<OpenCliCommand>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub metadata: Map<String, Value>,
}

#[must_use]
pub fn build_opencli_document(
    binary: &str,
    title: &str,
    version: &str,
    description: &str,
    global_options: Vec<OpenCliOption>,
    mut commands: Vec<OpenCliCommand>,
    tools: &[ToolDef],
) -> OpenCliDocument {
    let domain_group = synthesize_mcp_domain_commands(binary, tools);
    if !domain_group.commands.is_empty() {
        commands.push(domain_group);
    }
    let mut metadata = Map::new();
    metadata.insert("mcpProtocolVersion".to_owned(), json!("2025-11-25"));
    metadata.insert("codeModeSupported".to_owned(), json!(true));
    metadata.insert("totalMcpTools".to_owned(), json!(tools.len()));

    OpenCliDocument {
        opencli_version: OPENCLI_SPEC_VERSION.to_owned(),
        info: OpenCliInfo {
            title: title.to_owned(),
            version: version.to_owned(),
            description: Some(description.to_owned()),
            binary: binary.to_owned(),
        },
        conventions: OpenCliConventions {
            group_options: false,
            option_argument_separator: " ".to_owned(),
        },
        options: global_options,
        commands,
        metadata,
    }
}

fn synthesize_mcp_domain_commands(binary: &str, tools: &[ToolDef]) -> OpenCliCommand {
    let mut grouped: BTreeMap<&'static str, Vec<&ToolDef>> = BTreeMap::new();
    for tool in tools {
        grouped
            .entry(infer_tool_domain(&tool.name))
            .or_default()
            .push(tool);
    }
    let mut domain_cmds = Vec::new();
    for (domain, mut items) in grouped {
        items.sort_by(|a, b| a.name.cmp(&b.name));
        let leaf_cmds = items
            .into_iter()
            .map(|t| tool_def_to_opencli_command(binary, domain, t))
            .collect();
        domain_cmds.push(OpenCliCommand {
            name: domain.to_owned(),
            description: Some(format!("Generated {domain} MCP tool wrappers")),
            commands: leaf_cmds,
            ..OpenCliCommand::default()
        });
    }
    OpenCliCommand {
        name: "rpc".to_owned(),
        description: Some(
            "Schema-typed domain commands generated 1:1 from Voxy MCP ToolDef schemas".to_owned(),
        ),
        commands: domain_cmds,
        ..OpenCliCommand::default()
    }
}

fn tool_def_to_opencli_command(binary: &str, domain: &str, tool: &ToolDef) -> OpenCliCommand {
    let prefix = format!("{domain}_");
    let short = tool
        .name
        .strip_prefix(&prefix)
        .unwrap_or(&tool.name)
        .replace('_', "-");
    let options = schema_to_opencli_options(&tool.input_schema);
    let ro = tool
        .annotations
        .as_ref()
        .and_then(|a| a.read_only_hint)
        .unwrap_or(false);
    let idem = tool
        .annotations
        .as_ref()
        .and_then(|a| a.idempotent_hint)
        .unwrap_or(false);
    let mut metadata = Map::new();
    metadata.insert("mcpTool".to_owned(), json!(tool.name));
    metadata.insert("domain".to_owned(), json!(domain));
    metadata.insert("readOnlyHint".to_owned(), json!(ro));
    metadata.insert("idempotentHint".to_owned(), json!(idem));

    OpenCliCommand {
        name: short,
        aliases: vec![tool.name.clone()],
        description: Some(tool.description.clone()),
        options,
        examples: vec![format!("{binary} call {}", tool.name)],
        metadata,
        ..OpenCliCommand::default()
    }
}

#[must_use]
pub fn schema_to_opencli_options(schema: &Value) -> Vec<OpenCliOption> {
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    let mut out = Vec::with_capacity(props.len());
    for (prop_name, prop_schema) in props {
        let flag = prop_name.replace('_', "-");
        let is_req = required.contains(&prop_name.as_str());
        let accepted_types = extract_accepted_types(prop_schema);
        let is_bool = accepted_types.len() == 1 && accepted_types[0] == "boolean";
        let choices = extract_choices(prop_schema);
        let mut meta = Map::new();
        meta.insert("jsonField".to_owned(), json!(prop_name));
        if let Some(def) = prop_schema.get("default") {
            meta.insert("default".to_owned(), def.clone());
        }
        out.push(OpenCliOption {
            name: flag.clone(),
            aliases: if is_bool {
                vec![format!("no-{flag}")]
            } else {
                Vec::new()
            },
            description: prop_schema
                .get("description")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            required: is_req,
            persistent: false,
            group: None,
            arity: Some(if is_bool {
                OpenCliArity { min: 0, max: 1 }
            } else {
                OpenCliArity { min: 1, max: 1 }
            }),
            accepted_types,
            choices,
            metadata: meta,
        });
    }
    out
}

fn extract_accepted_types(prop_schema: &Value) -> Vec<String> {
    if let Some(s) = prop_schema.get("type").and_then(Value::as_str) {
        return vec![map_json_type(s).to_owned()];
    }
    if let Some(arr) = prop_schema.get("type").and_then(Value::as_array) {
        let mapped: Vec<String> = arr
            .iter()
            .filter_map(Value::as_str)
            .filter(|t| *t != "null")
            .map(|t| map_json_type(t).to_owned())
            .collect();
        if !mapped.is_empty() {
            return mapped;
        }
    }
    vec!["string".to_owned()]
}

fn map_json_type(raw: &str) -> &'static str {
    match raw {
        "integer" => "integer",
        "number" => "number",
        "boolean" => "boolean",
        "array" | "object" => "json",
        _ => "string",
    }
}

fn extract_choices(prop_schema: &Value) -> Vec<OpenCliChoice> {
    let Some(arr) = prop_schema.get("enum").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .map(|v| OpenCliChoice {
            value: match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            },
            description: None,
        })
        .collect()
}
