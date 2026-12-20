//! driftwm: the bindings the running compositor has loaded
//! (`driftwm msg --json bindings`): built-in defaults merged with the user's
//! config.

use std::process::Command;

use serde::Deserialize;

use super::Provider;
use crate::keys::{glyph_trigger, key_glyph, pretty_key_part, pretty_modifier, pretty_trigger};
use crate::model::{Entry, Group, Source, merge_same_action};

pub const SOURCE: Source = Source::new("driftwm");

pub struct Driftwm;

impl Provider for Driftwm {
    fn source(&self) -> Source {
        SOURCE
    }

    fn about(&self) -> &'static str {
        "the running compositor's bindings (`driftwm msg --json bindings`)"
    }

    fn load(&self, input: Option<&str>) -> Result<Vec<Entry>, String> {
        let json = match input {
            Some(json) => json.to_owned(),
            None => fetch()?,
        };
        Ok(entries(&parse_reply(&json)?))
    }
}

fn fetch() -> Result<String, String> {
    let output = Command::new("driftwm")
        .args(["msg", "--json", "bindings"])
        .output()
        .map_err(|e| format!("cannot run `driftwm`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "`driftwm msg bindings` failed: {} (needs a running driftwm that has the `bindings` request)",
            stderr.trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
struct BindingsReply {
    #[serde(rename = "Bindings")]
    bindings: Bindings,
}

#[derive(Debug, Deserialize)]
struct Bindings {
    pub keys: Vec<Binding>,
    pub taps: Vec<Binding>,
    pub mouse: Vec<Binding>,
}

#[derive(Debug, Deserialize)]
struct Binding {
    pub trigger: String,
    #[serde(default)]
    pub context: Option<String>,
    pub action: String,
}

/// Parse the `--json` reply, surfacing the compositor's own error text.
fn parse_reply(json: &str) -> Result<Bindings, String> {
    let reply: Result<BindingsReply, String> =
        serde_json::from_str(json).map_err(|e| format!("unexpected reply from driftwm: {e}"))?;
    reply.map(|r| r.bindings)
}
/// Every binding as a sorted row list, keys first, then mouse, then taps.
fn entries(bindings: &Bindings) -> Vec<Entry> {
    let mut out = Vec::new();
    for b in &bindings.keys {
        let (group, what) = describe(&b.action);
        out.push(Entry {
            source: SOURCE,
            group,
            keys: vec![glyph_trigger(&b.trigger, key_glyph)],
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
            source: SOURCE,
            group: Group::Mouse,
            keys: vec![glyph_trigger(&b.trigger, pretty_mouse_part)],
            long_keys: vec![pretty_trigger(&b.trigger, pretty_mouse_part)],
            what,
            raw: b.action.clone(),
        });
    }
    for b in &bindings.taps {
        let (_, what) = describe(&b.action);
        out.push(Entry {
            source: SOURCE,
            group: Group::Taps,
            keys: vec![format!("{} tap", glyph_trigger(&b.trigger, key_glyph))],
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

#[cfg(test)]
pub(crate) fn sample_entries() -> Vec<Entry> {
    entries(&parse_reply(tests::SAMPLE).unwrap())
}

#[cfg(test)]
mod tests {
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
}
