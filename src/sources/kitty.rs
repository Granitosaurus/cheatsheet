//! kitty: its defaults merged with the user's `kitty.conf` (remaps and removals
//! included). Only kitty's own interpreter can load its config parser, so the
//! shortcuts are printed by `kitty_bindings.py` run through `kitty +runpy`.

use std::process::Command;

use serde::Deserialize;

use super::Provider;
use crate::keys::{glyph_trigger, key_glyph, pretty_key_part, pretty_modifier, pretty_trigger};
use crate::model::{Entry, Group, Source, merge_same_action};

pub const SOURCE: Source = Source::new("kitty");

/// Prints kitty's effective shortcuts as JSON; run via `kitty +runpy`.
const SCRIPT: &str = include_str!("kitty_bindings.py");

pub struct Kitty;

impl Provider for Kitty {
    fn source(&self) -> Source {
        SOURCE
    }

    fn about(&self) -> &'static str {
        "kitty's defaults merged with your kitty.conf (read through `kitty +runpy`)"
    }

    fn load(&self, input: Option<&str>) -> Result<Vec<Entry>, String> {
        let json = match input {
            Some(json) => json.to_owned(),
            None => fetch()?,
        };
        kitty_entries(&json)
    }
}

/// Ask kitty itself for its shortcuts: only its bundled interpreter can load
/// its config parser.
fn fetch() -> Result<String, String> {
    let output = Command::new("kitty")
        .args(["+runpy", SCRIPT])
        .output()
        .map_err(|e| format!("cannot run `kitty`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let last = stderr.lines().last().unwrap_or("").trim();
        return Err(format!("`kitty +runpy` failed: {last}"));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

/// One shortcut as `kitty_bindings.py` prints it.
#[derive(Debug, Deserialize)]
struct KittyBinding {
    trigger: String,
    action: String,
}

/// Rows for kitty's effective shortcuts, from the JSON `kitty_bindings.py`
/// prints. Same-action rows merge like the compositor's do.
fn kitty_entries(json: &str) -> Result<Vec<Entry>, String> {
    let bindings: Vec<KittyBinding> =
        serde_json::from_str(json).map_err(|e| format!("unexpected kitty output: {e}"))?;
    let mut out: Vec<Entry> = bindings
        .into_iter()
        .map(|b| {
            let (group, what) = describe_kitty(&b.action);
            Entry {
                source: SOURCE,
                group,
                keys: vec![kitty_glyph_trigger(&b.trigger)],
                long_keys: vec![pretty_kitty_trigger(&b.trigger)],
                what,
                raw: b.action,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        (a.source, a.group, &a.what, &a.keys).cmp(&(b.source, b.group, &b.what, &b.keys))
    });
    Ok(merge_same_action(out))
}

/// kitty's `ctrl+shift+p > f` as `⌃ ⇧ P ‣ F`.
fn kitty_glyph_trigger(trigger: &str) -> String {
    trigger
        .split(" > ")
        .map(|step| glyph_trigger(step, key_glyph))
        .collect::<Vec<_>>()
        .join(" ‣ ")
}

/// `ctrl+shift+p > f` as `Ctrl + Shift + P, F`.
fn pretty_kitty_trigger(trigger: &str) -> String {
    trigger
        .split(" > ")
        .map(|step| pretty_trigger(step, pretty_kitty_key_part))
        .collect::<Vec<_>>()
        .join(", ")
}

fn pretty_kitty_key_part(part: &str) -> String {
    if pretty_modifier(part).is_some() {
        return pretty_key_part(part);
    }
    let spaced = part.replace('_', " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Group and wording for a kitty action. Unknown actions fall back to the raw
/// string, so a newer kitty's actions still show up.
fn describe_kitty(action: &str) -> (Group, String) {
    let (name, arg) = action
        .split_once(' ')
        .map_or((action, ""), |(n, a)| (n, a.trim()));
    let ordinal = |n: &str| format!("Go to the {n} window");
    let (group, what) = match name {
        "copy_to_clipboard" => (Group::Clipboard, "Copy the selection".to_owned()),
        "paste_from_clipboard" => (Group::Clipboard, "Paste from the clipboard".to_owned()),
        "paste_from_selection" => (Group::Clipboard, "Paste the selection".to_owned()),
        "pass_selection_to_program" => (
            Group::Clipboard,
            "Open the selection with another program".to_owned(),
        ),
        "scroll_line_up" => (Group::Scrollback, "Scroll up a line".to_owned()),
        "scroll_line_down" => (Group::Scrollback, "Scroll down a line".to_owned()),
        "scroll_page_up" => (Group::Scrollback, "Scroll up a page".to_owned()),
        "scroll_page_down" => (Group::Scrollback, "Scroll down a page".to_owned()),
        "scroll_home" => (Group::Scrollback, "Scroll to the top".to_owned()),
        "scroll_end" => (Group::Scrollback, "Scroll to the bottom".to_owned()),
        "scroll_to_prompt" if arg.starts_with('-') => (
            Group::Scrollback,
            "Scroll to the previous prompt".to_owned(),
        ),
        "scroll_to_prompt" => (Group::Scrollback, "Scroll to the next prompt".to_owned()),
        "show_scrollback" => (
            Group::Scrollback,
            "Browse the scrollback in a pager".to_owned(),
        ),
        "show_last_command_output" => (
            Group::Scrollback,
            "Show the last command's output in a pager".to_owned(),
        ),
        "search_scrollback" => (Group::Scrollback, "Search the scrollback".to_owned()),
        "new_window" => (Group::Windows, "New window (split)".to_owned()),
        "new_os_window" => (Group::Windows, "New OS window".to_owned()),
        "close_window" => (Group::Windows, "Close window".to_owned()),
        "next_window" => (Group::Windows, "Focus the next window".to_owned()),
        "previous_window" => (Group::Windows, "Focus the previous window".to_owned()),
        "move_window_forward" => (Group::Windows, "Move window forward".to_owned()),
        "move_window_backward" => (Group::Windows, "Move window backward".to_owned()),
        "move_window_to_top" => (Group::Windows, "Move window to the top".to_owned()),
        "start_resizing_window" => (Group::Windows, "Resize window".to_owned()),
        "focus_visible_window" => (Group::Windows, "Pick a window to focus".to_owned()),
        "swap_with_window" => (Group::Windows, "Pick a window to swap with".to_owned()),
        "first_window" => (Group::Windows, ordinal("first")),
        "second_window" => (Group::Windows, ordinal("second")),
        "third_window" => (Group::Windows, ordinal("third")),
        "fourth_window" => (Group::Windows, ordinal("fourth")),
        "fifth_window" => (Group::Windows, ordinal("fifth")),
        "sixth_window" => (Group::Windows, ordinal("sixth")),
        "seventh_window" => (Group::Windows, ordinal("seventh")),
        "eighth_window" => (Group::Windows, ordinal("eighth")),
        "ninth_window" => (Group::Windows, ordinal("ninth")),
        "tenth_window" => (Group::Windows, ordinal("tenth")),
        "next_layout" => (Group::Windows, "Cycle the window layout".to_owned()),
        "toggle_fullscreen" => (Group::Windows, "Toggle fullscreen".to_owned()),
        "toggle_maximized" => (Group::Windows, "Toggle maximized".to_owned()),
        "next_tab" => (Group::Tabs, "Next tab".to_owned()),
        "previous_tab" => (Group::Tabs, "Previous tab".to_owned()),
        "new_tab" => (Group::Tabs, "New tab".to_owned()),
        "close_tab" => (Group::Tabs, "Close tab".to_owned()),
        "move_tab_forward" => (Group::Tabs, "Move tab right".to_owned()),
        "move_tab_backward" => (Group::Tabs, "Move tab left".to_owned()),
        "set_tab_title" => (Group::Tabs, "Rename tab".to_owned()),
        "change_font_size" if arg.ends_with(" 0") => {
            (Group::Font, "Reset the font size".to_owned())
        }
        "change_font_size" if arg.contains('+') => (Group::Font, "Bigger font".to_owned()),
        "change_font_size" => (Group::Font, "Smaller font".to_owned()),
        "set_background_opacity" => (
            Group::Font,
            match arg {
                "1" => "Opaque background".to_owned(),
                "default" => "Default background opacity".to_owned(),
                a if a.starts_with('+') => "More opaque background".to_owned(),
                _ => "More transparent background".to_owned(),
            },
        ),
        "open_url_with_hints" => (Group::Kittens, "Open a URL by letter hint".to_owned()),
        "unicode_input" => (Group::Kittens, "Unicode character picker".to_owned()),
        "kitten" => (Group::Kittens, describe_kitten(arg)),
        "kitty_shell" => (Group::Session, "kitty's remote-control shell".to_owned()),
        "command_palette" => (Group::Session, "Command palette".to_owned()),
        "show_kitty_doc" => (Group::Session, "Open kitty's documentation".to_owned()),
        "edit_config_file" => (Group::Session, "Edit kitty.conf".to_owned()),
        "load_config_file" => (Group::Session, "Reload kitty.conf".to_owned()),
        "debug_config" => (Group::Session, "Show the effective config".to_owned()),
        "clear_terminal" => (Group::Session, with_args("Clear the terminal", arg)),
        _ => (Group::Other, action.to_owned()),
    };
    (group, what)
}

fn with_args(verb: &str, arg: &str) -> String {
    if arg.is_empty() {
        verb.to_owned()
    } else {
        format!("{verb} ({arg})")
    }
}

fn kitten_target(kind: &str) -> &str {
    match kind {
        "path" => "paths",
        "line" => "lines",
        "word" => "words",
        "hash" => "hashes",
        "linenum" => "file:line references",
        "hyperlink" => "hyperlinks",
        other => other,
    }
}

/// Wording for `kitten <args>` shortcuts, the common ones spelled out.
fn describe_kitten(arg: &str) -> String {
    let tokens: Vec<&str> = arg.split_whitespace().collect();
    match tokens.as_slice() {
        ["hints", "--type", kind] => format!("Open {} by letter hint", kitten_target(kind)),
        ["hints", "--type", kind, "--program", "-"] => {
            format!("Insert {} by letter hint", kitten_target(kind))
        }
        ["choose-files", "--mode=dir"] => "Choose a directory and insert it".to_owned(),
        ["choose-files"] => "Choose files and insert them".to_owned(),
        _ => format!("Run kitten {arg}"),
    }
}

#[cfg(test)]
pub(crate) fn sample_entries() -> Vec<Entry> {
    kitty_entries(tests::SAMPLE).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = r#"[
      {"trigger":"ctrl+shift+c","action":"copy_to_clipboard"},
      {"trigger":"ctrl+shift+equal","action":"change_font_size all +2.0"},
      {"trigger":"ctrl+shift+plus","action":"change_font_size all +2.0"},
      {"trigger":"ctrl+shift+p > shift+f","action":"kitten hints --type path"},
      {"trigger":"ctrl+shift+page_up","action":"scroll_page_up"},
      {"trigger":"ctrl+shift+f12","action":"future_action 1"}]"#;

    #[test]
    fn kitty_shortcuts_are_grouped_worded_and_spelled_like_keycaps() {
        let e = kitty_entries(SAMPLE).unwrap();
        let find = |raw: &str| e.iter().find(|e| e.raw == raw).unwrap();
        let copy = find("copy_to_clipboard");
        assert_eq!(copy.keys, ["⌃ ⇧ C"]);
        assert_eq!(
            (copy.group, copy.what.as_str()),
            (Group::Clipboard, "Copy the selection")
        );
        assert_eq!(find("kitten hints --type path").keys, ["⌃ ⇧ P ‣ ⇧ F"]);
        assert_eq!(
            find("kitten hints --type path").long_keys,
            ["Ctrl + Shift + P, Shift + F"]
        );
        assert_eq!(find("scroll_page_up").keys, ["⌃ ⇧ PgUp"]);
        assert_eq!(find("future_action 1").group, Group::Other);
    }

    #[test]
    fn kitty_keys_for_the_same_action_share_a_row() {
        let e = kitty_entries(SAMPLE).unwrap();
        let bigger: Vec<_> = e.iter().filter(|e| e.what == "Bigger font").collect();
        assert_eq!(bigger.len(), 1);
        assert_eq!(bigger[0].keys, ["⌃ ⇧ +", "⌃ ⇧ ="]);
    }

    #[test]
    fn kitty_garbage_is_an_error() {
        assert!(
            kitty_entries("nope")
                .unwrap_err()
                .contains("unexpected kitty output")
        );
    }
}
