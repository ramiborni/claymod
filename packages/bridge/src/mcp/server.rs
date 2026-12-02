//! The MCP server agents start with `claymod-bridge mcp`; every tool goes to the extension.

use super::tool_args;
use crate::protocol::AgentResult;
use crate::runners::spawn::BoxFuture;
use crate::shared::SHARED;
use rmcp::ErrorData as McpError;
use rmcp::handler::server::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, InitializeResult,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, Tool, ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use serde_json::{Map, Value};
use std::sync::Arc;

const INTRO: &str = r#"Claymod changes how websites look and work with small "mods" (CSS and/or JavaScript) that the Claymod Chrome extension re-applies on every visit, with no AI calls.

How to use these tools:
1. get_active_page: the page the user has open in Chrome (URL and a DOM outline).
2. Write a mod for what the user asked, following the rules below.
3. preview_mod: the user sees your request in Claymod's side panel and decides. If they haven't opened it, ask them to click the Claymod icon in Chrome's toolbar.
4. save_mod: keeps the mod; the user reviews and approves it again. Pass "replaces" with a mod's id to update an existing mod (it becomes the next version).
Use list_mods and get_mod_status to see existing mods and whether their checks still match the page."#;

struct ToolText {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    read_only: bool,
}

const TOOLS: [ToolText; 5] = [
    ToolText {
        name: "get_active_page",
        title: "Get the active page",
        description: "Returns the URL, title and a DOM outline of the page open in the user's active Chrome tab. Claymod can read a page after the user clicks its toolbar icon on it, or on sites where they kept a mod.",
        read_only: true,
    },
    ToolText {
        name: "list_mods",
        title: "List mods",
        description: "Lists the user's mods (id, name, sites, enabled, health), optionally for one site.",
        read_only: true,
    },
    ToolText {
        name: "get_mod_status",
        title: "Get a mod's status",
        description: "Returns one mod's code, whether it's enabled, and its health: needs-repair means its check selectors stopped matching the site.",
        read_only: true,
    },
    ToolText {
        name: "preview_mod",
        title: "Preview a mod",
        description: "Asks the user to preview a mod on their active tab. Waits for them to accept or decline in Claymod's side panel, then returns their choice. Invalid mods come back with the issues to fix.",
        read_only: false,
    },
    ToolText {
        name: "save_mod",
        title: "Save a mod",
        description: "Asks the user to review and keep a mod (or a new version of an existing one). Waits for their decision in Claymod's side panel and returns it, with the saved mod's id.",
        read_only: false,
    },
];

pub fn server_instructions() -> String {
    let schema = serde_json::to_string(&SHARED.mod_draft_schema).unwrap_or_default();
    format!("{INTRO}\n\n{}\n\nJSON Schema of a mod:\n{schema}", SHARED.mod_rules)
}

fn input_schema(name: &str) -> Option<&'static Map<String, Value>> {
    SHARED.tools.iter().find(|tool| tool.name == name).map(|tool| &tool.input_schema)
}

fn tool_list() -> Vec<Tool> {
    TOOLS
        .iter()
        .filter_map(|text| {
            let schema = input_schema(text.name)?;
            let annotations = ToolAnnotations::from_raw(None, Some(text.read_only), Some(false), None, Some(false));
            Some(
                Tool::new(text.name, text.description, Arc::new(schema.clone()))
                    .with_title(text.title)
                    .with_annotations(annotations),
            )
        })
        .collect()
}

fn text(value: impl Into<String>) -> Vec<ContentBlock> {
    vec![ContentBlock::text(value)]
}

pub fn to_tool_result(tool: &str, result: AgentResult) -> CallToolResult {
    let value = match result {
        AgentResult::Err(error) => return CallToolResult::error(text(error)),
        AgentResult::Ok(value) => value,
    };
    if tool == "get_active_page"
        && let Some(page) = value.get("page").and_then(Value::as_str)
    {
        let field = |key: &str| match value.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => "undefined".into(),
        };
        let header = format!("Tab {}: {}\n{}", field("tabId"), field("title"), field("url"));
        return CallToolResult::success(text(format!("{header}\n\n{page}")));
    }
    CallToolResult::success(text(serde_json::to_string_pretty(&value).unwrap_or_default()))
}

/// Sends one tool call to Claymod: (tool, args, client name).
pub type CallClaymod = Arc<dyn Fn(String, Value, String) -> BoxFuture<AgentResult> + Send + Sync>;

pub struct ClaymodServer {
    pub call: CallClaymod,
    pub version: String,
}

impl ServerHandler for ClaymodServer {
    fn get_info(&self) -> InitializeResult {
        InitializeResult::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("claymod", self.version.clone()))
            .with_instructions(server_instructions())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(tool_list()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.to_string();
        let Some(schema) = input_schema(&name) else {
            return Ok(CallToolResult::error(text(format!("Unknown tool: {name}"))).into());
        };
        let args = Value::Object(request.arguments.unwrap_or_default());
        if let Err(problem) = tool_args::check(schema, &args, "arguments") {
            return Ok(CallToolResult::error(text(format!("Invalid arguments for tool {name}: {problem}"))).into());
        }
        let client = context
            .peer
            .peer_info()
            .map(|info| info.client_info.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "An agent".into());
        let client: String = client.chars().take(100).collect();
        let result = (self.call)(name.clone(), args, client).await;
        Ok(to_tool_result(&name, result).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn first_text(result: &CallToolResult) -> String {
        serde_json::to_value(result).unwrap()["content"][0]["text"].as_str().unwrap().to_string()
    }

    #[test]
    fn lists_every_core_tool_with_its_schema() {
        let names: Vec<String> = tool_list().iter().map(|t| t.name.to_string()).collect();
        let core: Vec<String> = SHARED.tools.iter().map(|t| t.name.clone()).collect();
        assert_eq!(names, core);
    }

    #[test]
    fn formats_the_active_page_as_text() {
        let result = to_tool_result(
            "get_active_page",
            AgentResult::Ok(json!({ "tabId": 4, "title": "Docs", "url": "https://x.test/", "page": "<body>" })),
        );
        assert_eq!(first_text(&result), "Tab 4: Docs\nhttps://x.test/\n\n<body>");
    }

    #[test]
    fn returns_other_values_as_pretty_json_and_errors_as_tool_errors() {
        let result = to_tool_result("list_mods", AgentResult::Ok(json!([{ "id": "a" }])));
        assert_eq!(first_text(&result), "[\n  {\n    \"id\": \"a\"\n  }\n]");
        let error = to_tool_result("list_mods", AgentResult::Err("Nope.".into()));
        assert_eq!(error.is_error, Some(true));
        assert_eq!(first_text(&error), "Nope.");
    }

    #[test]
    fn instructions_include_the_rules_and_the_mod_schema() {
        let instructions = server_instructions();
        assert!(instructions.starts_with("Claymod changes how websites look"));
        assert!(instructions.contains(&SHARED.mod_rules));
        assert!(instructions.contains("JSON Schema of a mod:\n{"));
    }
}
