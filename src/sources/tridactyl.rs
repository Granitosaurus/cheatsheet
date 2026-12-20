//! Tridactyl's normal-mode bindings: the defaults it ships (bundled in
//! `tridactyl_defaults.json`, lifted from `config.ts` of the extension) with
//! the `bind`/`unbind`/`reset` lines of the user's `tridactylrc` applied on top.
//!
//! Tridactyl keeps its live config in Firefox's extension storage, which is not
//! readable from outside, so the rc file (the one `:mktridactylrc` writes) is
//! the source of truth for customisations. Only normal mode is listed; binds
//! for other modes (`--mode=ex|ignore|insert|input|hint|visual|browser`) and
//! per-site ones (`bindurl`) are skipped.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::Provider;
use crate::keys::{key_glyph, modifier_glyph, pretty_key_part, pretty_modifier};
use crate::model::{Entry, Group, Source, merge_same_action};

pub const SOURCE: Source = Source::new("tridactyl");

pub struct Tridactyl;

impl Provider for Tridactyl {
    fn source(&self) -> Source {
        SOURCE
    }

    fn about(&self) -> &'static str {
        "tridactyl's default normal-mode binds with your tridactylrc applied"
    }

    fn load(&self, input: Option<&str>) -> Result<Vec<Entry>, String> {
        match input {
            Some(rc) => tridactyl_entries(rc),
            None => tridactyl_entries(&read_tridactylrc()),
        }
    }
}

/// The user's tridactylrc, wherever tridactyl looks for it (`$XDG_CONFIG_HOME`
/// or `~/.config/tridactyl/tridactylrc`, then `~/.tridactylrc`); empty when
/// there is none, so the defaults alone are shown.
fn read_tridactylrc() -> String {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config")));
    let candidates = [
        config.map(|c| c.join("tridactyl/tridactylrc")),
        home.map(|h| h.join(".tridactylrc")),
    ];
    candidates
        .into_iter()
        .flatten()
        .find_map(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
}

const DEFAULTS: &str = include_str!("tridactyl_defaults.json");

#[derive(Debug, Deserialize)]
struct Bind {
    trigger: String,
    action: String,
}

/// The effective normal-mode binds: bundled defaults, then `rc` applied.
/// `rc` is the text of a tridactylrc (empty for none).
fn tridactyl_entries(rc: &str) -> Result<Vec<Entry>, String> {
    let defaults: Vec<Bind> = serde_json::from_str(DEFAULTS)
        .map_err(|e| format!("bad bundled tridactyl defaults: {e}"))?;
    let defaults: BTreeMap<String, String> = defaults
        .into_iter()
        .map(|b| (b.trigger, b.action))
        .collect();
    let mut binds = defaults.clone();
    apply_rc(&mut binds, &defaults, rc);

    let mut out: Vec<Entry> = binds
        .into_iter()
        .map(|(trigger, action)| {
            let steps = split_keys(&trigger);
            let (group, what) = describe(&action);
            Entry {
                source: SOURCE,
                group,
                keys: vec![
                    steps
                        .iter()
                        .map(|s| glyph_step(s))
                        .collect::<Vec<_>>()
                        .join(" ‣ "),
                ],
                long_keys: vec![
                    steps
                        .iter()
                        .map(|s| pretty_step(s))
                        .collect::<Vec<_>>()
                        .join(", "),
                ],
                what,
                raw: action,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        (a.source, a.group, &a.what, &a.keys).cmp(&(b.source, b.group, &b.what, &b.keys))
    });
    Ok(merge_same_action(out))
}

/// Apply `bind`, `unbind` and `reset` lines to the normal-mode map.
fn apply_rc(binds: &mut BTreeMap<String, String>, defaults: &BTreeMap<String, String>, rc: &str) {
    for line in rc.lines() {
        let line = line.trim().trim_start_matches(':').trim_start();
        if line.is_empty() || line.starts_with('"') {
            continue;
        }
        let (command, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if !matches!(command, "bind" | "unbind" | "reset") {
            continue;
        }
        let mut rest = rest.trim_start();
        let mut normal = true;
        while rest.starts_with("--") {
            let (flag, tail) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            if let Some(mode) = flag.strip_prefix("--mode=") {
                normal = mode == "normal";
            } else if flag.starts_with("--url=") {
                normal = false;
            }
            rest = tail.trim_start();
        }
        if !normal {
            continue;
        }
        let (keys, action) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let keys = keys.to_owned();
        match command {
            "bind" if !keys.is_empty() && !action.trim().is_empty() => {
                binds.insert(keys, action.trim().to_owned());
            }
            "unbind" => {
                binds.remove(&keys);
            }
            "reset" => match defaults.get(&keys) {
                Some(a) => {
                    binds.insert(keys, a.clone());
                }
                None => {
                    binds.remove(&keys);
                }
            },
            _ => {}
        }
    }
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
fn glyph_step(step: &str) -> String {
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
fn pretty_step(step: &str) -> String {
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

/// `gx$` as `["g", "x", "$"]`, `<C-a>j` as `["<C-a>", "j"]`: one step per
/// key press.
fn split_keys(keys: &str) -> Vec<String> {
    let mut steps = Vec::new();
    let mut rest = keys;
    while let Some(c) = rest.chars().next() {
        let len = match (c, rest.find('>')) {
            ('<', Some(end)) if end > 1 => end + 1,
            _ => c.len_utf8(),
        };
        steps.push(rest[..len].to_owned());
        rest = &rest[len..];
    }
    steps
}

/// Group and wording for a tridactyl command. Unknown ones fall back to the
/// raw command, so user-defined binds still show up.
fn describe(action: &str) -> (Group, String) {
    let (name, arg) = action
        .split_once(' ')
        .map_or((action, ""), |(n, a)| (n, a.trim()));
    let s = |g: Group, w: &str| (g, w.to_owned());
    match name {
        "current_url" => match arg {
            "open" => s(Group::Navigation, "Edit this URL"),
            "tabopen" => s(Group::Tabs, "Edit this URL in a new tab"),
            "winopen" => s(Group::Tabs, "Edit this URL in a new window"),
            "bmark" => s(Group::Bookmarks, "Bookmark this page, after editing"),
            _ => (Group::Other, action.to_owned()),
        },
        "fillcmdline" | "fillcmdline_notrail" => match arg {
            "open" => s(Group::Navigation, "Open a URL"),
            "tabopen" => s(Group::Tabs, "Open a URL in a new tab"),
            "winopen" => s(Group::Tabs, "Open a URL in a new window"),
            "open search" => s(Group::Navigation, "Search"),
            "tabopen search" => s(Group::Tabs, "Search in a new tab"),
            "tab" => s(Group::Tabs, "Switch to a tab by name"),
            "taball" => s(Group::Tabs, "Switch to a tab in any window"),
            "" if name == "fillcmdline_notrail" => s(Group::Session, "Open the command line"),
            _ => (Group::Other, action.to_owned()),
        },
        "scrollline" => s(
            Group::Scrolling,
            if arg.starts_with('-') {
                "Scroll up"
            } else {
                "Scroll down"
            },
        ),
        "scrollpx" => s(
            Group::Scrolling,
            if arg.starts_with('-') {
                "Scroll left"
            } else {
                "Scroll right"
            },
        ),
        "scrollpage" => match arg {
            "-0.5" => s(Group::Scrolling, "Scroll up half a page"),
            "0.5" => s(Group::Scrolling, "Scroll down half a page"),
            "-1" => s(Group::Scrolling, "Scroll up a page"),
            "1" => s(Group::Scrolling, "Scroll down a page"),
            _ => (Group::Other, action.to_owned()),
        },
        "scrollto" => match arg {
            "0" => s(Group::Scrolling, "Scroll to the top"),
            "100" => s(Group::Scrolling, "Scroll to the bottom"),
            "0 x" => s(Group::Scrolling, "Scroll to the left edge"),
            "100 x" => s(Group::Scrolling, "Scroll to the right edge"),
            _ => (Group::Other, action.to_owned()),
        },
        "hint" => describe_hint(arg),
        "back" => s(Group::Navigation, "Back"),
        "forward" => s(Group::Navigation, "Forward"),
        "home" if arg.is_empty() => s(Group::Navigation, "Go to the home page"),
        "home" => s(Group::Navigation, "Open all home pages"),
        "reload" => s(Group::Navigation, "Reload"),
        "reloadhard" => s(Group::Navigation, "Reload, skipping the cache"),
        "stop" => s(Group::Navigation, "Stop loading"),
        "followpage" if arg == "next" => s(Group::Navigation, "Follow the page's \"next\" link"),
        "followpage" => s(Group::Navigation, "Follow the page's \"previous\" link"),
        "urlincrement" if arg.starts_with('-') => {
            s(Group::Navigation, "Decrement the number in the URL")
        }
        "urlincrement" => s(Group::Navigation, "Increment the number in the URL"),
        "urlparent" => s(Group::Navigation, "Go up one level in the URL"),
        "urlroot" => s(Group::Navigation, "Go to the site's root"),
        "jumpprev" => s(Group::Navigation, "Jump back in the jump list"),
        "jumpnext" => s(Group::Navigation, "Jump forward in the jump list"),
        "changelistjump" => s(Group::Navigation, "Focus the last text field you used"),
        "reader" => s(Group::Navigation, "Reader view"),
        "viewsource" => s(Group::Navigation, "View the page source"),
        "focusinput" => s(Group::Navigation, "Focus a text field"),
        "hintinput" => s(Group::Navigation, "Pick a text field with hints"),
        "repeat" => s(Group::Session, "Repeat the last command"),
        "clipboard" => match arg {
            "yank" => s(Group::Clipboard, "Copy the URL"),
            "yankshort" => s(Group::Clipboard, "Copy the short URL"),
            "yankcanon" => s(Group::Clipboard, "Copy the canonical URL"),
            "yankmd" => s(Group::Clipboard, "Copy the page as a Markdown link"),
            "yankorg" => s(Group::Clipboard, "Copy the page as an Org link"),
            "yanktitle" => s(Group::Clipboard, "Copy the page title"),
            "open" => s(Group::Clipboard, "Open the URL in the clipboard"),
            "tabopen" => s(
                Group::Clipboard,
                "Open the URL in the clipboard in a new tab",
            ),
            _ => (Group::Other, action.to_owned()),
        },
        "text2qr" => s(Group::Clipboard, "Show the URL as a QR code"),
        "tabclose" => s(Group::Tabs, "Close the tab"),
        "tabclosealltoleft" => s(Group::Tabs, "Close all tabs to the left"),
        "tabclosealltoright" => s(Group::Tabs, "Close all tabs to the right"),
        "tabmove" if arg.starts_with('-') => s(Group::Tabs, "Move the tab left"),
        "tabmove" => s(Group::Tabs, "Move the tab right"),
        "tabprev" => s(Group::Tabs, "Previous tab"),
        "tabnext" | "tabnext_gt" => s(Group::Tabs, "Next tab"),
        "tabfirst" => s(Group::Tabs, "First tab"),
        "tablast" => s(Group::Tabs, "Last tab"),
        "tabaudio" => s(Group::Tabs, "Go to the tab playing audio"),
        "undo" if arg.is_empty() => s(Group::Tabs, "Reopen the closed tab"),
        "undo" => s(Group::Tabs, "Reopen the closed window"),
        "pin" => s(Group::Tabs, "Pin or unpin the tab"),
        "mute" => s(Group::Tabs, "Mute or unmute the tab"),
        "splitnext" => s(Group::Tabs, "Next split"),
        "qall" => s(Group::Session, "Quit Firefox"),
        "help" => s(Group::Session, "Help"),
        "bmark" => s(Group::Bookmarks, "Bookmark this page"),
        "gobble" => match arg {
            "1 markadd" => s(Group::Bookmarks, "Set a mark"),
            "1 markjump" => s(Group::Bookmarks, "Jump to a mark"),
            "1 quickmark" => s(Group::Bookmarks, "Open a quickmark"),
            _ => (Group::Other, action.to_owned()),
        },
        "zoom" => match arg {
            "0" => s(Group::Zoom, "Reset zoom"),
            "0.1 true" => s(Group::Zoom, "Zoom in"),
            "-0.1 true" => s(Group::Zoom, "Zoom out"),
            "0.5 true" => s(Group::Zoom, "Zoom in a lot"),
            "-0.5 true" => s(Group::Zoom, "Zoom out a lot"),
            "3" => s(Group::Zoom, "Zoom to 300%"),
            "0.3" => s(Group::Zoom, "Zoom to 30%"),
            _ => (Group::Zoom, format!("Zoom {arg}")),
        },
        "mode" if arg == "ignore" => s(Group::Session, "Ignore mode: pass keys to the page"),
        "mode" => s(Group::Session, &format!("Mode: {arg}")),
        "nmode" => s(Group::Session, "Pass the next key to the page"),
        "composite" if arg.starts_with("mode normal") => s(Group::Session, "Back to normal mode"),
        "rot13" => s(Group::Other, "Rot13 the page text"),
        "jumble" => s(Group::Other, "Jumble the middle letters of every word"),
        _ if action.starts_with("js tri.excmds.composite('tabprev;', 'tabclose #')") => {
            s(Group::Tabs, "Close the tab and go to the previous one")
        }
        _ => (Group::Other, action.to_owned()),
    }
}

/// `hint -b` and friends: what picking a link with those flags does. Flags
/// as in tridactyl's `:hint` documentation; `-q` keeps hinting after each pick.
fn describe_hint(arg: &str) -> (Group, String) {
    let (quick, flags) = match arg.strip_prefix("-q") {
        Some(rest) if !rest.is_empty() => (true, format!("-{rest}")),
        Some(_) => (true, String::new()),
        None => (false, arg.to_owned()),
    };
    let base = match flags.as_str() {
        "" => "Follow a link".to_owned(),
        "-t" => "Open a link in a new tab".to_owned(),
        "-b" => "Open a link in a background tab".to_owned(),
        "-w" => "Open a link in a new window".to_owned(),
        "-y" => "Copy a link's URL".to_owned(),
        "-p" => "Copy an element's text".to_owned(),
        "-P" => "Copy an element's title or alt text".to_owned(),
        "-#" => "Copy an element's anchor URL".to_owned(),
        "-h" => "Select an element, like click-and-drag".to_owned(),
        "-r" => "Read an element aloud".to_owned(),
        "-i" => "View an image".to_owned(),
        "-I" => "View an image in a new tab".to_owned(),
        "-k" => "Delete an element from the page".to_owned(),
        "-K" => "Hide an element".to_owned(),
        "-s" => "Download a link's target".to_owned(),
        "-S" => "Download an image".to_owned(),
        "-a" => "Download a link's target, choosing where".to_owned(),
        "-A" => "Download an image, choosing where".to_owned(),
        "-z" => "Scroll an element to the top".to_owned(),
        "-V" => "Hint invisible elements too".to_owned(),
        "-W mpvsafe" => "Play a link with mpv".to_owned(),
        "-W tabopen" => "Open a link in a new tab".to_owned(),
        "-W tabopen --discard" => "Open a link in a new tab, without loading it".to_owned(),
        "-W fillcmdline_notrail open" => "Edit a link's URL, then open it".to_owned(),
        "-W fillcmdline_notrail tabopen" => {
            "Edit a link's URL, then open it in a new tab".to_owned()
        }
        "-W fillcmdline_notrail winopen" => {
            "Edit a link's URL, then open it in a new window".to_owned()
        }
        f if f.starts_with("-;") => "Focus an element, to scroll it".to_owned(),
        f if f.contains("yankimage") => "Copy an image".to_owned(),
        f if f.contains("lens.google.com") && f.contains("tabopen") => {
            "Search an image with Google Lens, in a new tab".to_owned()
        }
        f if f.contains("lens.google.com") => "Search an image with Google Lens".to_owned(),
        f => return (Group::Hints, format!("Hint: {f}")),
    };
    let what = if quick {
        format!("{base} (and keep hinting)")
    } else {
        base
    };
    (Group::Hints, what)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(e: &'a [Entry], raw: &str) -> &'a Entry {
        e.iter().find(|e| e.raw.trim() == raw).unwrap()
    }

    #[test]
    fn defaults_load_grouped_and_worded() {
        let e = tridactyl_entries("").unwrap();
        let down = find(&e, "scrollline 10");
        assert_eq!(down.group, Group::Scrolling);
        assert_eq!(down.what, "Scroll down");
        // `j` and `<C-e>` do the same, so they share a row.
        assert_eq!(down.keys, ["j", "⌃ E"]);
        assert_eq!(find(&e, "hint").keys.len(), 2);
        assert_eq!(find(&e, "tabclose").keys, ["d"]);
    }

    #[test]
    fn key_sequences_are_one_step_per_press() {
        let e = tridactyl_entries("").unwrap();
        let top = find(&e, "scrollto 0");
        assert_eq!(top.keys, ["g ‣ g"]);
        assert_eq!(top.long_keys, ["g, g"]);
        assert_eq!(
            split_keys("<C-a>j<AS-Escape>"),
            ["<C-a>", "j", "<AS-Escape>"]
        );
    }

    #[test]
    fn rc_binds_unbinds_and_resets_over_the_defaults() {
        let rc = "\" a comment\n\
                  bind J scrollline 10\n\
                  unbind d\n\
                  bind --mode=ex <C-j> ex.accept_line\n\
                  bindurl ^https://x.com j scrollline 1\n\
                  :bind ,r source\n\
                  bind K tabnext\n\
                  reset K\n";
        let e = tridactyl_entries(rc).unwrap();
        assert!(find(&e, "scrollline 10").keys.contains(&"J".to_owned()));
        assert!(e.iter().all(|e| e.raw != "tabclose"));
        assert!(e.iter().all(|e| e.raw != "ex.accept_line"));
        assert_eq!(find(&e, "source").keys, [", ‣ r"]);
        assert_eq!(find(&e, "tabnext").keys, ["K"]);
    }

    #[test]
    fn hint_flags_are_worded_and_quick_ones_say_so() {
        let e = tridactyl_entries("").unwrap();
        assert_eq!(find(&e, "hint -y").what, "Copy a link's URL");
        assert_eq!(
            find(&e, "hint -P").what,
            "Copy an element's title or alt text"
        );
        assert_eq!(
            find(&e, "hint -qA").what,
            "Download an image, choosing where (and keep hinting)"
        );
        assert_eq!(
            find(&e, "hint -W fillcmdline_notrail open").what,
            "Edit a link's URL, then open it"
        );
        assert!(
            e.iter()
                .filter(|e| e.group == Group::Hints)
                .all(|e| !e.what.starts_with("Hint:")),
            "every default hint flag has wording"
        );
    }

    #[test]
    fn every_default_bind_has_a_section_and_wording() {
        let e = tridactyl_entries("").unwrap();
        let unworded: Vec<_> = e
            .iter()
            .filter(|e| e.what == e.raw)
            .map(|e| &e.raw)
            .collect();
        assert!(unworded.is_empty(), "no wording for {unworded:?}");
    }

    #[test]
    fn unknown_commands_show_raw() {
        let e = tridactyl_entries("bind ,x js alert(1)").unwrap();
        let x = find(&e, "js alert(1)");
        assert_eq!((x.group, x.what.as_str()), (Group::Other, "js alert(1)"));
    }
}
