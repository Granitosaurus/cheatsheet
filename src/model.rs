//! Bindings as `driftwm msg --json bindings` reports them, turned into the
//! grouped, human-worded rows the cheatsheet shows.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct BindingsReply {
    #[serde(rename = "Bindings")]
    bindings: Bindings,
}

#[derive(Debug, Deserialize)]
pub struct Bindings {
    pub keys: Vec<Binding>,
    pub taps: Vec<Binding>,
    pub mouse: Vec<Binding>,
}

#[derive(Debug, Deserialize)]
pub struct Binding {
    pub trigger: String,
    #[serde(default)]
    pub context: Option<String>,
    pub action: String,
}

/// Parse the `--json` reply, surfacing the compositor's own error text.
pub fn parse_reply(json: &str) -> Result<Bindings, String> {
    let reply: Result<BindingsReply, String> =
        serde_json::from_str(json).map_err(|e| format!("unexpected reply from driftwm: {e}"))?;
    reply.map(|r| r.bindings)
}

/// Section order on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Apps,
    Windows,
    Navigation,
    Zoom,
    Bookmarks,
    Clipboard,
    Scrollback,
    Scrolling,
    Hints,
    Tabs,
    Font,
    Kittens,
    Session,
    Mouse,
    Taps,
    Other,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Apps => "Apps",
            Group::Windows => "Windows",
            Group::Navigation => "Navigation",
            Group::Zoom => "Zoom",
            Group::Bookmarks => "Bookmarks",
            Group::Clipboard => "Clipboard",
            Group::Scrollback => "Scrollback",
            Group::Scrolling => "Scrolling",
            Group::Hints => "Hints",
            Group::Tabs => "Tabs",
            Group::Font => "Font and look",
            Group::Kittens => "Kittens",
            Group::Session => "Session",
            Group::Mouse => "Mouse",
            Group::Taps => "Modifier taps",
            Group::Other => "Other",
        }
    }
}

/// Where a shortcut comes from. Adding a program means adding a variant here, a
/// loader that turns its output into `Entry`s, and a line in `main::load`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Driftwm,
    Kitty,
    Tridactyl,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::Driftwm, Source::Kitty, Source::Tridactyl];

    pub fn name(self) -> &'static str {
        match self {
            Source::Driftwm => "driftwm",
            Source::Kitty => "kitty",
            Source::Tridactyl => "tridactyl",
        }
    }

    /// The source a `!bang` (or a command-line word) names: any prefix of a
    /// source's name selects it, so `!k` is kitty.
    fn matches_bang(self, bang: &str) -> bool {
        self.name().starts_with(&bang.to_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub source: Source,
    pub group: Group,
    /// The triggers bound to this action, as keycap glyphs (`⌘ ⏎`), one per
    /// line on screen.
    pub keys: Vec<String>,
    /// The same triggers spelled out (`Super + Return`), kept so typing
    /// "super" or "ctrl" in the filter still finds them.
    pub long_keys: Vec<String>,
    pub what: String,
    /// The action as written in the config.
    pub raw: String,
}

impl Entry {
    fn haystack(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            self.keys.join(" "),
            self.long_keys.join(" "),
            self.what,
            self.raw,
            self.group.title(),
            self.source.name()
        )
        .to_lowercase()
    }
}

/// Every binding as a sorted row list, keys first, then mouse, then taps.
pub fn entries(bindings: &Bindings) -> Vec<Entry> {
    let mut out = Vec::new();
    for b in &bindings.keys {
        let (group, what) = describe(&b.action);
        out.push(Entry {
            source: Source::Driftwm,
            group,
            keys: vec![glyph_trigger(&b.trigger, false)],
            long_keys: vec![pretty_trigger(&b.trigger, pretty_key_part)],
            what,
            raw: b.action.clone(),
        });
    }
    for b in &bindings.mouse {
        let (_, what) = describe(&b.action);
        let what = match b.context.as_deref() {
            Some("on-window") => format!("{what} (on a window)"),
            Some("on-canvas") => format!("{what} (on empty canvas)"),
            _ => what,
        };
        out.push(Entry {
            source: Source::Driftwm,
            group: Group::Mouse,
            keys: vec![glyph_trigger(&b.trigger, true)],
            long_keys: vec![pretty_trigger(&b.trigger, pretty_mouse_part)],
            what,
            raw: b.action.clone(),
        });
    }
    for b in &bindings.taps {
        let (_, what) = describe(&b.action);
        out.push(Entry {
            source: Source::Driftwm,
            group: Group::Taps,
            keys: vec![format!("{} tap", glyph_trigger(&b.trigger, false))],
            long_keys: vec![format!(
                "{} (tap)",
                pretty_trigger(&b.trigger, pretty_key_part)
            )],
            what,
            raw: b.action.clone(),
        });
    }
    out.sort_by(|a, b| {
        (a.source, a.group, &a.what, &a.keys).cmp(&(b.source, b.group, &b.what, &b.keys))
    });
    merge_same_action(out)
}

/// Fold rows that do the same thing into one, so `Super + Left` and `Super + H`
/// bound to the same action become one row with a key per line. Expects `rows`
/// sorted so such rows are adjacent.
pub(crate) fn merge_same_action(rows: Vec<Entry>) -> Vec<Entry> {
    let mut merged: Vec<Entry> = Vec::new();
    for row in rows {
        match merged.last_mut() {
            Some(last)
                if (last.source, last.group, &last.what, &last.raw)
                    == (row.source, row.group, &row.what, &row.raw) =>
            {
                last.keys.extend(row.keys);
                last.long_keys.extend(row.long_keys);
            }
            _ => merged.push(row),
        }
    }
    merged
}

/// A command line shortened for reading: absolute paths reduced to their file
/// name, and a leading `bash`/`sh` dropped when it only runs a script.
fn summarize_command(command: &str) -> String {
    let mut tokens: Vec<&str> = command.split_whitespace().collect();
    if matches!(tokens.first(), Some(&("bash" | "sh")))
        && tokens.get(1).is_some_and(|t| !t.starts_with('-'))
    {
        tokens.remove(0);
    }
    tokens
        .iter()
        .map(|t| {
            if t.starts_with('/') {
                t.rsplit('/').next().unwrap_or(t)
            } else {
                t
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Group and plain-English wording for a config action string. Unknown actions
/// fall back to the raw string, so a new compositor action still shows up.
fn describe(action: &str) -> (Group, String) {
    let (name, arg) = action
        .split_once(' ')
        .map_or((action, ""), |(n, a)| (n, a.trim()));
    let with_arg = |verb: &str| {
        if arg.is_empty() {
            verb.to_owned()
        } else {
            format!("{verb} {arg}")
        }
    };
    let (group, what) = match name {
        "exec-terminal" => (Group::Apps, "Open a terminal".to_owned()),
        "exec-launcher" => (Group::Apps, "Open the app launcher".to_owned()),
        "exec" | "spawn" => (Group::Apps, format!("Run {}", summarize_command(arg))),
        "close-window" => (Group::Windows, "Close window".to_owned()),
        "suspend-window" => (
            Group::Windows,
            "Close window, leaving a restorable stand-in".to_owned(),
        ),
        "nudge-window" => (Group::Windows, with_arg("Nudge window")),
        "move-to-snap" => (Group::Windows, with_arg("Move window to next snap stop")),
        "grow-window" => (Group::Windows, format!("Push window's {arg} edge out")),
        "shrink-window" => (Group::Windows, format!("Pull window's {arg} edge in")),
        "resize-to-snap" => (Group::Windows, with_arg("Resize window to snap stop")),
        "toggle-fullscreen" => (Group::Windows, "Toggle fullscreen".to_owned()),
        "fit-window" => (Group::Windows, "Maximize window".to_owned()),
        "fit-window-snapped" => (
            Group::Windows,
            "Maximize window with its snapped neighbours".to_owned(),
        ),
        "fill-window" => (
            Group::Windows,
            "Grow window into the free space around it".to_owned(),
        ),
        "toggle-pin-to-screen" => (Group::Windows, "Pin window to the screen".to_owned()),
        "send-to-output" => (Group::Windows, format!("Send window to the {arg} monitor")),
        "move-window" => (Group::Windows, "Move window".to_owned()),
        "move-snapped-windows" => (
            Group::Windows,
            "Move window with its snapped neighbours".to_owned(),
        ),
        "resize-window" => (Group::Windows, "Resize window".to_owned()),
        "resize-window-snapped" => (
            Group::Windows,
            "Resize window with its snapped neighbours".to_owned(),
        ),
        "pan-viewport" if arg.is_empty() => (Group::Navigation, "Pan the view".to_owned()),
        "pan-viewport" => (Group::Navigation, with_arg("Pan the view")),
        "center-window" => (Group::Navigation, "Center window".to_owned()),
        "center-nearest" => (Group::Navigation, with_arg("Center the nearest window")),
        "focus-nearest" => (Group::Navigation, with_arg("Focus the nearest window")),
        "focus-center" => (
            Group::Navigation,
            "Focus the window under the pointer".to_owned(),
        ),
        "cycle-windows" => (Group::Navigation, with_arg("Cycle windows")),
        "home-toggle" => (Group::Navigation, "Jump to the origin and back".to_owned()),
        "send-cursor-to-output" => (
            Group::Navigation,
            format!("Send cursor to the {arg} monitor"),
        ),
        "zoom" => (Group::Zoom, "Zoom".to_owned()),
        "zoom-in" => (Group::Zoom, "Zoom in".to_owned()),
        "zoom-out" => (Group::Zoom, "Zoom out".to_owned()),
        "zoom-reset" => (Group::Zoom, "Reset zoom".to_owned()),
        "zoom-to-fit" => (Group::Zoom, "Zoom out to show every window".to_owned()),
        "zoom-to-fit-snapped" => (
            Group::Zoom,
            "Zoom to the focused window's snapped group".to_owned(),
        ),
        "go-to-bookmark" => (Group::Bookmarks, with_arg("Go to bookmark")),
        "set-bookmark" => (Group::Bookmarks, with_arg("Save the view as bookmark")),
        "move-to-bookmark" => (Group::Bookmarks, with_arg("Move window to bookmark")),
        "switch-layout" => (Group::Session, with_arg("Switch keyboard layout:")),
        "reload-config" => (Group::Session, "Reload the config".to_owned()),
        "toggle-cursor-pan" => (Group::Session, "Toggle edge panning".to_owned()),
        "set-trackpad" => (Group::Session, with_arg("Trackpad:")),
        "quit" => (Group::Session, "Quit driftwm".to_owned()),
        _ => (Group::Other, action.to_owned()),
    };
    (group, what)
}

fn pretty_trigger(trigger: &str, part: fn(&str) -> String) -> String {
    trigger.split('+').map(part).collect::<Vec<_>>().join(" + ")
}

/// `super+Return` as `⌘ ⏎`: the modifiers as the usual keycap symbols, then
/// the key, spaced apart so each glyph reads on its own.
pub(crate) fn glyph_trigger(trigger: &str, mouse: bool) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut key = None;
    for part in trigger.split('+') {
        match modifier_glyph(part) {
            Some(g) => tokens.push(g.to_owned()),
            None if mouse => key = Some(pretty_mouse_part(part)),
            None => key = Some(key_glyph(part)),
        }
    }
    tokens.extend(key);
    tokens.join(" ")
}

/// kitty's `ctrl+shift+p > f` as `⌃ ⇧ P ‣ F`.
fn glyph_kitty_trigger(trigger: &str) -> String {
    trigger
        .split(" > ")
        .map(|step| glyph_trigger(step, false))
        .collect::<Vec<_>>()
        .join(" ‣ ")
}

/// One tridactyl key press: `j`, `G`, `<C-a>` or `<AS-Escape>`, split into
/// modifier names (`ctrl`, ...) and the key as written. Bare characters keep
/// their case: `G` is not `g`.
fn tridactyl_step(step: &str) -> (Vec<&'static str>, String) {
    let Some(inner) = step.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return (Vec::new(), step.to_owned());
    };
    let (mods, key) = match inner.split_once('-') {
        Some((m, k)) if !k.is_empty() && m.chars().all(|c| "ACMS".contains(c)) => (m, k),
        _ => ("", inner),
    };
    let names = mods
        .chars()
        .map(|c| match c {
            'A' => "alt",
            'C' => "ctrl",
            'M' => "super",
            _ => "shift",
        })
        .collect();
    (names, key.to_owned())
}

/// A tridactyl key press as keycap glyphs: `<C-a>` as `⌃ A`.
pub(crate) fn glyph_step(step: &str) -> String {
    let (mods, key) = tridactyl_step(step);
    let key = match key.strip_prefix("Arrow") {
        Some(dir) => key_glyph(dir),
        None if key.chars().count() == 1 && mods.is_empty() => key,
        None if key.chars().count() == 1 => key.to_uppercase(),
        None => key_glyph(&key),
    };
    mods.iter()
        .filter_map(|m| modifier_glyph(m).map(str::to_owned))
        .chain([key])
        .collect::<Vec<_>>()
        .join(" ")
}

/// A tridactyl key press spelled out: `<C-a>` as `Ctrl + A`.
pub(crate) fn pretty_step(step: &str) -> String {
    let (mods, key) = tridactyl_step(step);
    let key = match key.chars().count() {
        1 if mods.is_empty() => key,
        1 => key.to_uppercase(),
        _ => pretty_key_part(key.strip_prefix("Arrow").unwrap_or(&key)),
    };
    mods.iter()
        .filter_map(|m| pretty_modifier(m).map(str::to_owned))
        .chain([key])
        .collect::<Vec<_>>()
        .join(" + ")
}

fn modifier_glyph(part: &str) -> Option<&'static str> {
    Some(match part {
        "super" => "⌘",
        "ctrl" => "⌃",
        "alt" => "⌥",
        "shift" => "⇧",
        "mod3" => "M3",
        _ => return None,
    })
}

/// A key name (xkb's `Return`, kitty's `page_up`, a bare character) as short as
/// reads well: symbols for the keys that have a common one.
fn key_glyph(name: &str) -> String {
    let short = match name.to_lowercase().replace('_', "").as_str() {
        "return" | "enter" | "kpenter" => "⏎",
        "escape" | "esc" => "⎋",
        "backspace" => "⌫",
        "delete" => "⌦",
        "tab" => "⇥",
        "space" => "␣",
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        "pageup" | "prior" => "PgUp",
        "pagedown" | "next" => "PgDn",
        "insert" => "Ins",
        "equal" => "=",
        "plus" => "+",
        "minus" => "-",
        "comma" => ",",
        "period" => ".",
        "slash" => "/",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "bracketleft" => "[",
        "bracketright" => "]",
        _ => "",
    };
    if !short.is_empty() {
        return short.to_owned();
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c.to_uppercase().collect(),
        _ => pretty_key_part(name),
    }
}

pub(crate) fn pretty_modifier(part: &str) -> Option<&'static str> {
    Some(match part {
        "super" => "Super",
        "ctrl" => "Ctrl",
        "alt" => "Alt",
        "shift" => "Shift",
        "mod3" => "Mod3",
        _ => return None,
    })
}

fn pretty_key_part(part: &str) -> String {
    if let Some(m) = pretty_modifier(part) {
        return m.to_owned();
    }
    let mut chars = part.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn pretty_mouse_part(part: &str) -> String {
    match part {
        "left" => "Left button".to_owned(),
        "right" => "Right button".to_owned(),
        "middle" => "Middle button".to_owned(),
        "wheel-scroll" => "Wheel".to_owned(),
        "wheel-up" => "Wheel up".to_owned(),
        "wheel-down" => "Wheel down".to_owned(),
        "trackpad-scroll" => "Two-finger scroll".to_owned(),
        other => pretty_modifier(other).map_or_else(|| other.to_owned(), str::to_owned),
    }
}

/// One shortcut as `kitty_bindings.py` prints it.
#[derive(Debug, Deserialize)]
struct KittyBinding {
    trigger: String,
    action: String,
}

/// Rows for kitty's effective shortcuts, from the JSON `kitty_bindings.py`
/// prints. Same-action rows merge like the compositor's do.
pub fn kitty_entries(json: &str) -> Result<Vec<Entry>, String> {
    let bindings: Vec<KittyBinding> =
        serde_json::from_str(json).map_err(|e| format!("unexpected kitty output: {e}"))?;
    let mut out: Vec<Entry> = bindings
        .into_iter()
        .map(|b| {
            let (group, what) = describe_kitty(&b.action);
            Entry {
                source: Source::Kitty,
                group,
                keys: vec![glyph_kitty_trigger(&b.trigger)],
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

#[derive(Debug, PartialEq, Eq)]
pub enum Row<'a> {
    Header(Source, Group),
    /// One line of an entry: line 0 carries the wording, later lines are the
    /// further keys bound to the same action.
    Entry(&'a Entry, usize),
}

/// A filter line taken apart: `!bang` words pick sources, every other word is
/// a term that must match.
struct Query {
    sources: Vec<String>,
    terms: Vec<String>,
}

impl Query {
    fn parse(filter: &str) -> Self {
        let mut query = Query {
            sources: Vec::new(),
            terms: Vec::new(),
        };
        for word in filter.split_whitespace() {
            match word.strip_prefix('!') {
                Some(bang) if !bang.is_empty() => query.sources.push(bang.to_owned()),
                _ => query.terms.push(word.to_lowercase()),
            }
        }
        query
    }

    /// With no bang every source is in; with several, any of them.
    fn allows(&self, source: Source) -> bool {
        self.sources.is_empty() || self.sources.iter().any(|b| source.matches_bang(b))
    }
}

/// The entries matching the filter: sources picked by `!bang` words (any
/// prefix of a source name, several allowed) and every other word matching
/// keys, wording, raw action, section or source name, case insensitively. Each
/// source's section is preceded by a header.
pub fn visible_rows<'a>(entries: &'a [Entry], filter: &str) -> Vec<Row<'a>> {
    let query = Query::parse(filter);
    let mut rows = Vec::new();
    let mut current = None;
    for entry in entries {
        if !query.allows(entry.source) {
            continue;
        }
        let hay = entry.haystack();
        if !query.terms.iter().all(|t| hay.contains(t.as_str())) {
            continue;
        }
        if current != Some((entry.source, entry.group)) {
            current = Some((entry.source, entry.group));
            rows.push(Row::Header(entry.source, entry.group));
        }
        rows.extend((0..entry.keys.len().max(1)).map(|line| Row::Entry(entry, line)));
    }
    rows
}

/// How triggers are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyStyle {
    /// `⌃ ⇧ T`
    Glyphs,
    /// `Ctrl + Shift + T`
    Names,
}

impl KeyStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "glyphs" => Some(Self::Glyphs),
            "names" => Some(Self::Names),
            _ => None,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Glyphs => Self::Names,
            Self::Names => Self::Glyphs,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Glyphs => "glyphs",
            Self::Names => "names",
        }
    }
}

impl Entry {
    /// The triggers in the chosen style, one per line.
    pub fn keys_in(&self, style: KeyStyle) -> &[String] {
        match style {
            KeyStyle::Glyphs => &self.keys,
            KeyStyle::Names => &self.long_keys,
        }
    }
}

#[derive(Debug)]
pub struct App {
    pub style: KeyStyle,
    /// Sources that loaded, in display order.
    pub sources: Vec<Source>,
    /// Sources that failed to load, with the reason; shown in the footer.
    pub warnings: Vec<String>,
    pub entries: Vec<Entry>,
    pub filter: String,
    pub scroll: usize,
    /// Body height from the last frame, for page-wise scrolling.
    pub viewport: usize,
}

impl App {
    pub fn new(
        entries: Vec<Entry>,
        warnings: Vec<String>,
        filter: String,
        style: KeyStyle,
    ) -> Self {
        let sources = Source::ALL
            .into_iter()
            .filter(|s| entries.iter().any(|e| e.source == *s))
            .collect();
        Self {
            style,
            sources,
            warnings,
            entries,
            filter,
            scroll: 0,
            viewport: 10,
        }
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        visible_rows(&self.entries, &self.filter)
    }

    pub fn scroll_by(&mut self, delta: isize) {
        self.scroll = self.scroll.saturating_add_signed(delta);
    }

    pub fn edit_filter(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.filter);
        self.scroll = 0;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = r#"{"Ok":{"Bindings":{"mod_key":"super",
      "keys":[
        {"trigger":"super+Return","action":"exec-terminal"},
        {"trigger":"super+q","action":"close-window"},
        {"trigger":"super+Up","action":"focus-nearest up"},
        {"trigger":"super+equal","action":"zoom-in"},
        {"trigger":"super+w","action":"spawn kitty --class dropdown"},
        {"trigger":"super+Foo","action":"brand-new-action 3"}],
      "taps":[{"trigger":"alt+shift","action":"switch-layout next"}],
      "mouse":[
        {"trigger":"alt+left","context":"on-window","action":"move-window"},
        {"trigger":"super+wheel-scroll","action":"zoom"}]}}}"#;

    pub(crate) fn sample() -> Vec<Entry> {
        entries(&parse_reply(SAMPLE).unwrap())
    }

    #[test]
    fn compositor_errors_pass_through() {
        assert_eq!(
            parse_reply(r#"{"Err":"no such thing"}"#).unwrap_err(),
            "no such thing"
        );
    }

    #[test]
    fn garbage_is_reported_not_panicked_on() {
        assert!(
            parse_reply("not json")
                .unwrap_err()
                .contains("unexpected reply")
        );
    }

    #[test]
    fn keys_read_like_keycaps() {
        let e = sample();
        let term = e.iter().find(|e| e.raw == "exec-terminal").unwrap();
        assert_eq!(term.keys, ["⌘ ⏎"]);
        assert_eq!(term.long_keys, ["Super + Return"]);
        assert_eq!(term.what, "Open a terminal");
        let close = e.iter().find(|e| e.raw == "close-window").unwrap();
        assert_eq!(close.keys, ["⌘ Q"]);
    }

    #[test]
    fn taps_and_mouse_get_their_own_sections_and_wording() {
        let e = sample();
        let tap = e.iter().find(|e| e.group == Group::Taps).unwrap();
        assert_eq!(tap.keys, ["⌥ ⇧ tap"]);
        let drag = e.iter().find(|e| e.raw == "move-window").unwrap();
        assert_eq!(drag.group, Group::Mouse);
        assert_eq!(drag.keys, ["⌥ Left button"]);
        assert_eq!(drag.what, "Move window (on a window)");
    }

    #[test]
    fn unknown_actions_fall_back_to_the_raw_string() {
        let e = sample();
        let new = e.iter().find(|e| e.keys == ["⌘ Foo"]).unwrap();
        assert_eq!(
            (new.group, new.what.as_str()),
            (Group::Other, "brand-new-action 3")
        );
    }

    #[test]
    fn rows_are_grouped_in_section_order_with_headers() {
        let e = sample();
        let headers: Vec<_> = visible_rows(&e, "")
            .into_iter()
            .filter_map(|r| match r {
                Row::Header(_, g) => Some(g),
                Row::Entry(..) => None,
            })
            .collect();
        assert_eq!(
            headers,
            [
                Group::Apps,
                Group::Windows,
                Group::Navigation,
                Group::Zoom,
                Group::Mouse,
                Group::Taps,
                Group::Other
            ]
        );
    }

    #[test]
    fn filter_terms_are_anded_and_case_insensitive() {
        let e = sample();
        let hits = |q: &str| {
            visible_rows(&e, q)
                .into_iter()
                .filter(|r| matches!(r, Row::Entry(_, 0)))
                .count()
        };
        assert_eq!(hits("ZOOM"), 2);
        assert_eq!(hits("zoom super"), 2);
        assert_eq!(hits("zoom wheel"), 1);
        assert_eq!(hits("nothing like this"), 0);
        assert!(visible_rows(&e, "nothing like this").is_empty());
    }

    #[test]
    fn commands_lose_their_paths_and_script_interpreter() {
        assert_eq!(
            summarize_command("bash /home/user/.config/driftwm/capture.sh shot-region"),
            "capture.sh shot-region"
        );
        assert_eq!(summarize_command("bash -c 'pkill x'"), "bash -c 'pkill x'");
        assert_eq!(summarize_command("playerctl next"), "playerctl next");
    }

    #[test]
    fn keys_bound_to_the_same_action_share_a_row() {
        let json = r#"{"Ok":{"Bindings":{"mod_key":"super","taps":[],"mouse":[],"keys":[
          {"trigger":"super+Left","action":"focus-nearest left"},
          {"trigger":"super+h","action":"focus-nearest left"},
          {"trigger":"super+Right","action":"focus-nearest right"}]}}}"#;
        let e = entries(&parse_reply(json).unwrap());
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].keys, ["⌘ H", "⌘ ←"]);
        assert_eq!(e[0].long_keys, ["Super + H", "Super + Left"]);
    }

    #[test]
    fn same_wording_in_different_sections_stays_apart() {
        let e = sample();
        assert_eq!(e.iter().filter(|e| e.what.starts_with("Zoom")).count(), 2);
    }

    #[test]
    fn filter_matches_the_raw_action_and_section_name() {
        let e = sample();
        assert!(!visible_rows(&e, "focus-nearest").is_empty());
        assert!(!visible_rows(&e, "modifier taps").is_empty());
    }

    pub(crate) const KITTY_SAMPLE: &str = r#"[
      {"trigger":"ctrl+shift+c","action":"copy_to_clipboard"},
      {"trigger":"ctrl+shift+equal","action":"change_font_size all +2.0"},
      {"trigger":"ctrl+shift+plus","action":"change_font_size all +2.0"},
      {"trigger":"ctrl+shift+p > shift+f","action":"kitten hints --type path"},
      {"trigger":"ctrl+shift+page_up","action":"scroll_page_up"},
      {"trigger":"ctrl+shift+f12","action":"future_action 1"}]"#;

    #[test]
    fn kitty_shortcuts_are_grouped_worded_and_spelled_like_keycaps() {
        let e = kitty_entries(KITTY_SAMPLE).unwrap();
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
        let e = kitty_entries(KITTY_SAMPLE).unwrap();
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

    fn visible_entries<'a>(e: &'a [Entry], filter: &str) -> Vec<&'a Entry> {
        visible_rows(e, filter)
            .into_iter()
            .filter_map(|r| match r {
                Row::Entry(e, 0) => Some(e),
                Row::Entry(..) => None,
                Row::Header(..) => None,
            })
            .collect()
    }

    fn both_sources() -> Vec<Entry> {
        let mut all = sample();
        all.extend(kitty_entries(KITTY_SAMPLE).unwrap());
        all
    }

    #[test]
    fn a_bang_scopes_to_a_source_by_any_prefix() {
        let all = both_sources();
        assert!(
            visible_entries(&all, "!k")
                .iter()
                .all(|e| e.source == Source::Kitty)
        );
        assert!(visible_entries(&all, "!kitty").len() == visible_entries(&all, "!K").len());
        assert!(
            visible_entries(&all, "!d")
                .iter()
                .all(|e| e.source == Source::Driftwm)
        );
        assert!(visible_entries(&all, "!nope").is_empty());
    }

    #[test]
    fn a_bang_combines_with_terms_and_with_other_bangs() {
        let all = both_sources();
        // "page" only matches kitty's scroll row, "close"/"zoom" only driftwm's
        assert_eq!(visible_entries(&all, "!k page").len(), 1);
        assert!(visible_entries(&all, "!d page").is_empty());
        assert_eq!(
            visible_entries(&all, "!k !d").len(),
            visible_entries(&all, "").len()
        );
        // the bang can sit anywhere in the line
        assert_eq!(visible_entries(&all, "page !k").len(), 1);
        // a lone `!` is an ordinary character, not a bang
        assert!(visible_entries(&all, "!").is_empty());
    }

    #[test]
    fn the_source_name_is_searchable_without_a_bang() {
        let all = both_sources();
        // driftwm's `spawn kitty ...` row matches the word too, so a superset
        let by_word = visible_entries(&all, "kitty");
        assert!(
            visible_entries(&all, "!k")
                .iter()
                .all(|e| by_word.contains(e))
        );
    }

    #[test]
    fn each_source_gets_its_own_headers_in_source_order() {
        let all = both_sources();
        let sources: Vec<Source> = visible_rows(&all, "")
            .into_iter()
            .filter_map(|r| match r {
                Row::Header(s, _) => Some(s),
                Row::Entry(..) => None,
            })
            .collect();
        let first_kitty = sources.iter().position(|s| *s == Source::Kitty).unwrap();
        assert!(sources[..first_kitty].iter().all(|s| *s == Source::Driftwm));
        assert!(sources[first_kitty..].iter().all(|s| *s == Source::Kitty));
    }

    #[test]
    fn modifier_words_still_filter_though_the_screen_shows_glyphs() {
        let all = sample();
        assert_eq!(visible_entries(&all, "ctrl").len(), 0);
        assert!(!visible_entries(&all, "super return").is_empty());
        assert!(!visible_entries(&all, "⌘ ⏎").is_empty());
        let kitty = kitty_entries(KITTY_SAMPLE).unwrap();
        assert_eq!(visible_entries(&kitty, "ctrl shift").len(), kitty.len());
    }

    #[test]
    fn a_row_has_one_line_per_key() {
        let kitty = kitty_entries(KITTY_SAMPLE).unwrap();
        let lines = visible_rows(&kitty, "bigger")
            .into_iter()
            .filter(|r| matches!(r, Row::Entry(..)))
            .count();
        assert_eq!(lines, 2);
    }
}
