//! Spelling a key press: `super+Return` as `⌘ ⏎` (glyphs) or `Super + Return`
//! (names). Shared by every source; a source only has to split its own trigger
//! syntax into modifier and key words and call these.

pub(crate) fn pretty_trigger(trigger: &str, part: fn(&str) -> String) -> String {
    trigger.split('+').map(part).collect::<Vec<_>>().join(" + ")
}

/// `super+Return` as `⌘ ⏎`: the modifiers as the usual keycap symbols, then
/// the key, spaced apart so each glyph reads on its own.
pub(crate) fn glyph_trigger(trigger: &str, key: fn(&str) -> String) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut last = None;
    for part in trigger.split('+') {
        match modifier_glyph(part) {
            Some(g) => tokens.push(g.to_owned()),
            None => last = Some(key(part)),
        }
    }
    tokens.extend(last);
    tokens.join(" ")
}

pub(crate) fn modifier_glyph(part: &str) -> Option<&'static str> {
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
pub(crate) fn key_glyph(name: &str) -> String {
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

pub(crate) fn pretty_key_part(part: &str) -> String {
    if let Some(m) = pretty_modifier(part) {
        return m.to_owned();
    }
    let mut chars = part.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
