# MulderConfig

MulderConfig is a small Windows launcher/configurator driven by a JSON file.
It can:
- apply file tweaks (copy/rename/delete/replace text)
- change game executable and/or add arguments
- provide a simple WinForms UI to pick options and save them per **Title**

## Quick start

1. Put `MulderConfig.json` next to the executable.
2. Run `MulderConfig.exe` for the UI.
3. Optional headless modes (requires existing save)
   - `MulderConfig.exe -apply`
   - `MulderConfig.exe -launch`

The app writes user selections to `MulderConfig.save.json`.

## Steam addons

This is mainly for Steam games that expose "official addons/DLC" through Steam launch options (for example: *Duke Nukem 3D: Megaton Edition*).
In that setup, when you start the game from Steam, Steam shows a launch options dialog and then starts the game with an extra argument like `-addon X` (where `X` is an integer).

With MulderConfig, you can define an `addons` list in `MulderConfig.json` and write different rules depending on which addon is selected.
If no addon matches (or if `-addon` is not provided), MulderConfig falls back to the base game title.

## Why exe replacement exists (Steam / launchers)

If your config contains at least one `actions.launch` rule, MulderConfig will perform an “exe replacement” step.
In practice, it moves the original game executable aside (renaming it to `*_o.exe`) and copies `MulderConfig.exe` in its place.

The goal is to keep launching the game from Steam (or another launcher that expects the original executable) while still applying your configuration.
This help to keep Steam features such as playtime tracking, overlay, and of course Steam achievements.

If your config has no `launch` rules, MulderConfig will not replace the executable with **Apply**.

## Writing MulderConfig.json

Top-level structure:

```json
{
  "game": { "title": "...", "originalExe": "..." },
  "addons": [ { "title": "...", "steamId": 123 } ],
  "optionGroups": [ ... ],
  "actions": {
    "operations": [ ... ],
    "launch": [ ... ]
  }
}
```

Validation rules (important):
- `addons` is optional.
- `actions.operations` and `actions.launch` are optional individually.
- But you must have **at least one action**: `launch` OR `operations` must contain at least one item.

### Minimal example

```json
{
  "game": { "title": "Fallout", "originalExe": "Fallout.exe" },
  "optionGroups": [
    {
      "name": "Renderer",
      "type": "radioGroup",
      "radios": [ { "value": "DX9" }, { "value": "DX11" } ]
    }
  ],
  "actions": {
    "launch": [
      {
        "when": [ { "Renderer": "DX11" } ],
        "exec": { "name": "FalloutDX11.exe", "workDir": ".\\" },
        "args": [ "-novsync" ]
      }
    ]
  }
}
```

## `when` / `disabledWhen`

`when` is used in `actions.launch` and `actions.operations`.
`disabledWhen` is used in `optionGroups` to disable a radio/checkbox.

Logic:
- list of groups = **OR**
- inside a group = **AND**
- missing/empty list = “always apply”

### Operators

The operator is encoded in the key prefix:
- `Key: "Value"` → equals (case-insensitive)
- `!Key: "Value"` → notEquals
- `*Key: "Value"` → contains (substring)
- `!*Key: "Value"` → notContains

`Title` is always available to `when`.

Example:

```json
{ "when": [ { "Renderer": "DX11" }, { "!Title": "Vanilla" } ] }
```

### Checkbox lists

Checkbox groups are stored as a list of strings:
- `Key` / `!Key` behaves like “list contains value” / “list does not contain value”
- `*Key` / `!*Key` behaves like “any item contains substring” / “no item contains substring”

Special case: `Key: ""` matches when the selection is empty (null/empty list).

Missing keys:
- `Key` / `*Key` cannot match
- `!Key` / `!*Key` is treated as true

## actions.operations

Operations run in JSON order (optional `when`). Supported operations:
- `rename` / `move` (requires `source`, `target`)
- `copy` (requires `source`, `target`)
- `delete` (requires `source`)
- `setReadOnly` (requires `files`)
- `removeReadOnly` (requires `files`)
- `replaceLine` (requires `files`, `pattern`, `replacement`)
- `removeLine` (requires `files`, `pattern`)
- `replaceText` — literal match (requires `files` or `optionalFiles`, `search`, `replacement`)
- `replaceText` — regex match (requires `files` or `optionalFiles`, `pattern`, `replacement`)
- `patchBytes` (requires `files` or `optionalFiles`, `patches`)

`files` and `optionalFiles` can be combined. Files listed in `optionalFiles` are silently skipped if they don't exist (useful for user config files that are only created after the game has been launched at least once).

For `replaceText`, use either `search` (literal string) or `pattern` (case-insensitive regex) — not both.

### replaceText examples

```json
{ "operation": "replaceText", "files": ["settings.ini"], "search": "key.\r\nEnabled = false", "replacement": "key.\r\nEnabled = true" }
```

```json
{ "operation": "replaceText", "files": ["settings.cfg"], "pattern": "Width=\"[^\"]*\"", "replacement": "Width=\"1920\"" }
```

### patchBytes

Writes raw bytes in a binary file, either at a fixed offset or by locating a byte-pattern search. Each entry in `patches` must use exactly one of these two forms:

- `offset` + `bytes`: decimal or `0x`-prefixed hex absolute offset. Bytes are written as-is at that offset. `expectedMatches` is not allowed with `offset`.
- `search` + `bytes` + `expectedMatches`: a hex pattern where `??` marks a single contiguous wildcard region to replace. The wildcard region's length must equal `bytes`' length. `expectedMatches` is required and is the exact number of occurrences required in the file; the operation fails without modifying the file if the actual match count differs.

Mixing fields from both forms (e.g. `search` without `expectedMatches`, or `offset` with `expectedMatches`) is rejected at validation time.

`search` patches are resistant to game updates that move code around, since they find their target by matching bytes around the wildcard region instead of relying on a fixed offset. Because the wildcards are the bytes being replaced (not bytes that must match a previous value), a `search` patch keeps working even after a previous patch already changed those bytes to something else.

```json
{
  "when": [ { "FOV": "90" } ],
  "operation": "patchBytes",
  "files": ["redist\\game.exe"],
  "patches": [
    { "offset": "0x82540", "bytes": "94 42" },
    { "search": "48 C7 81 B0 00 00 00 ?? ?? ?? ?? 48 C7", "expectedMatches": 1, "bytes": "94 42 00 00" }
  ]
}
```

Note: always `copy` from a clean source before patching so multiple `patchBytes` operations accumulate correctly on the same file.

## actions.launch

Launch rules are evaluated in JSON order:
- `args` are cumulative (appended)
- `exec` is atomic and last-match-wins (exe + workDir together)

Defaults if no exec matches:
- exe: `game.originalExe`
- workDir: app startup directory

