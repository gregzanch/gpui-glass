# Saving and restoring

What the user arranges and sets turns into one line of text each. Your app decides where the lines go.

| What | Write | Read | When to save |
| --- | --- | --- | --- |
| Floating panels | `PanelLayout::to_pref` | `from_pref` | `revision()` changed |
| Tiled layout | `LayoutSizes::to_pref` | `from_pref` | `revision()` changed |
| Interface settings | `InterfaceSettings::to_pref` | `from_pref` | In `settings::observe` |
| Variables | `Variables::to_pref` | `from_pref` | In `variables::observe` |
| A plot | `PlotState::to_pref` | `from_pref` | When the entity notifies |
| Recent commands | `CommandRunner::recent` | [`with_recent`](command-runner.md#remember-recent-commands) | On `CommandRunnerEvent::Ran` |
| A gradient | `Gradient::to_pref` | `from_pref` | When you change it |

`recent` is a list of ids, which you join into a line yourself. `from_pref` returns `None` for a line it cannot use, so a damaged or missing one falls back with `unwrap_or_default()`. A `Gradient` has no default. Use one of the presets.

Values and their kept expressions are your own state. Save both, as described in [Keep the expression](expressions.md#keep-the-expression).

## A settings file

Every line is plain text without line breaks, so any format will do. This one is `name=line`, one to a row:

```rust
use std::collections::BTreeMap;
use std::path::Path;

/// The saved lines by name. A file that is missing gives none.
fn load(file: &Path) -> std::io::Result<BTreeMap<String, String>> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e),
    };
    Ok(text
        .lines()
        .filter_map(|row| row.split_once('='))
        .map(|(name, line)| (name.to_string(), line.to_string()))
        .collect())
}

fn store(file: &Path, lines: &BTreeMap<String, String>) -> std::io::Result<()> {
    let text: String = lines.iter().map(|(name, line)| format!("{name}={line}\n")).collect();
    // write beside the file and swap, so a crash never leaves half of it
    let beside = file.with_extension("tmp");
    std::fs::write(&beside, text)?;
    std::fs::rename(&beside, file)
}
#
# let dir = std::env::temp_dir().join(format!("gpui-glass-guide-{}", std::process::id()));
# std::fs::create_dir_all(&dir).unwrap();
# let file = dir.join("settings.txt");
# assert!(load(&file).unwrap().is_empty());
# let lines = BTreeMap::from([("interface".to_string(), "1|scale=1.25 blur=18".to_string())]);
# store(&file, &lines).unwrap();
# assert_eq!(load(&file).unwrap(), lines);
# std::fs::remove_dir_all(&dir).unwrap();
```

A slider dragged in the settings panel reports a change on every frame. Save when things settle, or when the app quits, instead of writing the file each time. A slider of your own says when a drag is over: see [When a drag ends](numbers.md#when-a-drag-ends).

## When your app changes

- **A pane added or removed**: a layout line has to hold every fixed pane once. Bring old lines up to date in [`Pane::migrate`](floating-panels.md#saving-the-arrangement).
- **A section renamed**: its dragged size is forgotten.
- **A trace renamed**: the style the user gave it no longer applies, since styles are kept by name.

A new version of the library reads the lines of older ones. A release that cannot says so in the changelog and raises the middle version number.
