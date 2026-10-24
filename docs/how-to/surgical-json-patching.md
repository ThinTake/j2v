# How-To: Surgical JSON Patching (RFC 6902) for AI Agents

This guide explains how to surgically modify J2V video projects using the `j2v patch` CLI command with RFC 6902 JSON Patch operations. This approach is ideal for automated AI agents, CI/CD pipelines, and dynamic content personalization.

---

## 1. Why Surgical JSON Patching?

In automated video workflows, full file rewrites have significant drawbacks:
- LLMs often hallucinate or drop large sections of valid scenes when re-emitting 2,000-line JSON documents.
- Full file replacements consume unnecessary tokens and network bandwidth.
- Concurrency conflicts arise when two agents edit different scenes simultaneously.

J2V supports standard **RFC 6902 JSON Patches**: an atomic array of operations (`replace`, `add`, `remove`, `move`, `copy`, `test`) targeting exact JSON Pointer paths (e.g. `/scenes/0/nodes/1/attrs/text`).

---

## 2. Command Overview

The `j2v patch` command applies patches from a file, an inline string, or standard input:

```bash
# Apply a patch file in-place
j2v patch project.json my-patch.json

# Apply inline patch string
j2v patch project.json -p '[{"op":"replace","path":"/meta/title","value":"New Title"}]'

# Pipe patch via stdin
cat patch.json | j2v patch project.json

# Test patch application without modifying the file
j2v patch project.json my-patch.json --dry-run

# Output to a new file instead of modifying in-place
j2v patch project.json my-patch.json -o updated-project.json

# Output structured machine-readable JSON for agents
j2v patch project.json my-patch.json --json
```

---

## 3. Supported RFC 6902 Operations

### A. `replace` (Update existing value)
Change a script line, adjust font size, or modify background color:

```json
[
  {
    "op": "replace",
    "path": "/scenes/0/nodes/0/attrs/text",
    "value": "Updated speech script synthesized via J2V."
  },
  {
    "op": "replace",
    "path": "/scenes/0/background",
    "value": "#020617"
  }
]
```

### B. `add` (Insert new node or property)
Append a new child node to a container:

```json
[
  {
    "op": "add",
    "path": "/scenes/0/nodes/1/children/-",
    "value": {
      "tag": "text",
      "content": "Special Promotion: 50% Off",
      "style": { "color": "#f59e0b", "fontSize": "20px" }
    }
  }
]
```
*(Note: `/children/-` appends an element to the end of the array).*

### C. `remove` (Delete element)
Remove a temporary badge or old scene:

```json
[
  {
    "op": "remove",
    "path": "/scenes/0/nodes/3"
  }
]
```

### D. `test` (Guard against stale state)
Ensure the file has not drifted before applying subsequent edits. If the test fails, the entire patch transaction is aborted:

```json
[
  {
    "op": "test",
    "path": "/meta/fps",
    "value": 30
  },
  {
    "op": "replace",
    "path": "/meta/fps",
    "value": 60
  }
]
```

---

## 4. Automatic Post-Patch Validation

Every invocation of `j2v patch` immediately feeds the patched document into J2V's structural and semantic validator (`j2v_types::validate_project_value`).

If a patch produces an invalid state (e.g. invalid tag name, malformed timing syntax, missing required attribute), the command rejects the modification and exits with code `1`:

```bash
j2v patch project.json -p '[{"op":"replace","path":"/scenes/0/duration","value":"invalid_time"}]'
```
Output:
```text
✕ Patch applied, but resulting project failed validation:
  • /scenes/0/duration: Invalid time value format: 'invalid_time'
```

---

## 5. Practical Agent Workflow Recipe

Here is a typical automated agent loop in PowerShell or Bash:

```bash
# 1. Inspect existing project
j2v inspect project.json --json > timeline.json

# 2. Agent generates patch to change narration pace and script
cat <<EOF > update.patch.json
[
  {
    "op": "replace",
    "path": "/scenes/0/nodes/0/attrs/text",
    "value": "Welcome to our accelerated platform demo."
  },
  {
    "op": "replace",
    "path": "/scenes/0/nodes/0/attrs/pace",
    "value": 1.25
  }
]
EOF

# 3. Dry-run test
j2v patch project.json update.patch.json --dry-run --json

# 4. Apply patch and verify keyframe
j2v patch project.json update.patch.json
j2v frame project.json -t 1.0s -o preview.png
```

---

## 6. Model Context Protocol (MCP) Integration

When using AI coding assistants via MCP (`j2v mcp`), the agent can invoke the built-in `j2v_apply_patch` tool:

```json
{
  "project_path": "project.json",
  "patch": [
    { "op": "replace", "path": "/scenes/0/nodes/0/attrs/text", "value": "Agent generated voiceover" }
  ],
  "dry_run": false
}
```
The MCP server returns structured validation diagnostics and operation counts directly to the agent's context.
