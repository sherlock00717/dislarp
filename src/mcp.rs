//! A small Model Context Protocol (MCP) server over stdio.
//!
//! It lets an MCP client (Claude Desktop, Freebuff, ...) read and edit files in
//! one project folder, so changes can be made and reviewed while developing.
//! Run it with `dislarp mcp [ROOT]`; ROOT defaults to the current directory.
//! Every path a tool receives is resolved inside ROOT and rejected if it
//! escapes it.

use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::{Value, json};

/// Run the MCP server until stdin closes. Returns a process exit code.
pub fn run(arguments: &[String]) -> i32 {
    let root = arguments
        .first()
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("DISLARP_MCP_ROOT").map(PathBuf::from))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let root = match root.canonicalize() {
        Ok(path) if path.is_dir() => path,
        Ok(_) => {
            eprintln!("mcp: root is not a directory: {}", root.display());
            return 2;
        }
        Err(error) => {
            eprintln!("mcp: cannot open root {}: {}", root.display(), error);
            return 2;
        }
    };

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                eprintln!("mcp: read error: {}", error);
                break;
            }
        };
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(value) => value,
            Err(error) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("parse error: {}", error) }
                });
                let _ = writeln!(out, "{}", response);
                let _ = out.flush();
                continue;
            }
        };

        // Notifications carry no id and expect no response.
        let id = request.get("id").cloned();
        if id.is_none() {
            // Acknowledge known notifications silently.
            continue;
        }
        let id = id.unwrap_or(Value::Null);
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let params = request.get("params").cloned().unwrap_or(Value::Null);

        let response = match handle(&root, &method, &params) {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(error) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32603, "message": error.to_string() }
            }),
        };
        if writeln!(out, "{}", response).is_err() {
            break;
        }
        if out.flush().is_err() {
            break;
        }
    }
    0
}

fn handle(root: &Path, method: &str, params: &Value) -> Result<Value> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "dislarp", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call_tool(root, params),
        _ => anyhow::bail!("method not found: {}", method),
    }
}

fn tools() -> Value {
    json!([
        {
            "name": "read_file",
            "description": "Read a text file inside the project root.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string", "description": "Path relative to the project root." } },
                "required": ["path"]
            }
        },
        {
            "name": "write_file",
            "description": "Write a text file inside the project root, creating parent folders.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "content": { "type": "string" }
                },
                "required": ["path", "content"]
            }
        },
        {
            "name": "list_directory",
            "description": "List the entries of a directory inside the project root.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": { "type": "string", "description": "Directory relative to the root; empty for the root." } }
            }
        },
        {
            "name": "search_files",
            "description": "Search file contents for a substring inside the project root.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "pattern": { "type": "string" },
                    "path": { "type": "string", "description": "Subdirectory to search; empty for the whole root." }
                },
                "required": ["pattern"]
            }
        }
    ])
}

fn call_tool(root: &Path, params: &Value) -> Result<Value> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("missing tool name"))?;
    let arguments = params.get("arguments").cloned().unwrap_or(Value::Null);
    let text = match name {
        "read_file" => {
            let path = resolve(root, required_str(&arguments, "path")?)?;
            std::fs::read_to_string(&path)
                .map_err(|error| anyhow::anyhow!("read {}: {}", path.display(), error))?
        }
        "write_file" => {
            let path = resolve(root, required_str(&arguments, "path")?)?;
            let content = required_str(&arguments, "content")?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| anyhow::anyhow!("mkdir {}: {}", parent.display(), error))?;
            }
            std::fs::write(&path, content)
                .map_err(|error| anyhow::anyhow!("write {}: {}", path.display(), error))?;
            format!("wrote {}", path.display())
        }
        "list_directory" => {
            let relative = arguments.get("path").and_then(Value::as_str).unwrap_or("");
            let path = resolve(root, relative)?;
            let mut entries: Vec<String> = Vec::new();
            for entry in std::fs::read_dir(&path)
                .map_err(|error| anyhow::anyhow!("read_dir {}: {}", path.display(), error))?
            {
                let entry = entry.map_err(|error| anyhow::anyhow!("{}", error))?;
                let kind = if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    "dir"
                } else {
                    "file"
                };
                entries.push(format!(
                    "{} ({})",
                    entry.file_name().to_string_lossy(),
                    kind
                ));
            }
            entries.sort();
            entries.join("\n")
        }
        "search_files" => {
            let pattern = required_str(&arguments, "pattern")?;
            let relative = arguments.get("path").and_then(Value::as_str).unwrap_or("");
            let base = resolve(root, relative)?;
            let mut matches = Vec::new();
            walk(&base, root, pattern, &mut matches);
            if matches.is_empty() {
                "no matches".to_string()
            } else {
                matches.join("\n")
            }
        }
        _ => anyhow::bail!("unknown tool: {}", name),
    };
    Ok(json!({
        "content": [ { "type": "text", "text": text } ]
    }))
}

fn required_str<'a>(arguments: &'a Value, key: &str) -> Result<&'a str> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("missing string argument: {}", key))
}

/// Resolve a (possibly empty) relative path inside root, rejecting escapes.
fn resolve(root: &Path, relative: &str) -> Result<PathBuf> {
    let relative = relative.trim_start_matches('/');
    let candidate = if relative.is_empty() {
        root.to_path_buf()
    } else {
        root.join(relative)
    };
    // Canonicalize if it exists; otherwise canonicalize the parent and rejoin.
    let canonical = if candidate.exists() {
        candidate.canonicalize()?
    } else {
        let parent = candidate
            .parent()
            .ok_or_else(|| anyhow::anyhow!("invalid path"))?;
        let name = candidate
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("invalid path"))?;
        let parent_canonical = if parent.exists() {
            parent.canonicalize()?
        } else {
            // Walk up to the nearest existing ancestor.
            let mut current = parent.to_path_buf();
            let mut tail = Vec::new();
            while !current.exists() {
                if let Some(name) = current.file_name() {
                    tail.push(name.to_os_string());
                }
                match current.parent() {
                    Some(p) => current = p.to_path_buf(),
                    None => anyhow::bail!("path has no existing ancestor"),
                }
            }
            let mut resolved = current.canonicalize()?;
            for component in tail.into_iter().rev() {
                resolved.push(component);
            }
            resolved
        };
        parent_canonical.join(name)
    };
    if !canonical.starts_with(root) {
        anyhow::bail!("path escapes the project root: {}", relative);
    }
    Ok(canonical)
}

fn walk(base: &Path, root: &Path, pattern: &str, matches: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            // Skip hidden and target/vendor to keep search small.
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "target" || name == "vendor" {
                continue;
            }
            walk(&path, root, pattern, matches);
        } else if file_type.is_file()
            && let Ok(content) = std::fs::read_to_string(&path)
        {
            for (index, line) in content.lines().enumerate() {
                if line.contains(pattern) {
                    let relative = path.strip_prefix(root).unwrap_or(&path);
                    matches.push(format!(
                        "{}:{}: {}",
                        relative.display(),
                        index + 1,
                        line.trim()
                    ));
                    if matches.len() >= 200 {
                        return;
                    }
                }
            }
        }
    }
}
