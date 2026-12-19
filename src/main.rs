//! Cheatsheet of keyboard shortcuts in one filterable list. Sources: the
//! running driftwm (`driftwm msg --json bindings`) and kitty (its effective
//! config, via `kitty +runpy`). A plain terminal program: bind it to a key with
//! `spawn <terminal> driftwm-cheatsheet`, or give it a scratchpad.

mod model;
mod tridactyl;
mod ui;

use std::io::Read;
use std::process::{Command, ExitCode};

use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use model::{App, Entry, KeyStyle, Source, entries, kitty_entries, parse_reply};
use tridactyl::tridactyl_entries;

/// Prints kitty's effective shortcuts as JSON; run via `kitty +runpy`.
const KITTY_SCRIPT: &str = include_str!("kitty_bindings.py");

const USAGE: &str = "\
Usage: driftwm-cheatsheet [SOURCE...] [--keys glyphs|names] [--driftwm-from <file|->] [--kitty-from <file|->] [--tridactyl-from <file|->]

One list of keyboard shortcuts from several sources: the running driftwm
(`driftwm msg --json bindings`) and kitty (defaults merged with your
kitty.conf, read through `kitty +runpy`) and tridactyl (its default normal-mode
binds with your tridactylrc applied). A source that cannot be read is
skipped with a warning in the footer.

Type to filter: every word must match the keys, wording, action, section or
source. A word starting with ! picks sources instead, by any prefix of the
name (`!k tab` = kitty, filter `tab`); several bangs mean any of them.
SOURCE words on the command line (driftwm, kitty, tridactyl) start with that bang
already typed.

--keys picks how keys are drawn: glyphs (`⌃ ⇧ T`, the default) or names
(`Ctrl + Shift + T`); Tab switches while it is open. Typing either form
filters in both.

--driftwm-from / --kitty-from / --tridactyl-from (--from means --driftwm-from)
read a source's JSON (for tridactyl, a tridactylrc) from a file (or stdin with `-`) instead, to try things outside a session;
when given, only those sources are loaded.

↑/↓ PgUp/PgDn Home/End scroll, Esc clears the filter and then quits.";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("driftwm-cheatsheet: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Where each source reads its data from.
#[derive(Default)]
struct Inputs {
    driftwm: Option<String>,
    kitty: Option<String>,
    tridactyl: Option<String>,
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut inputs = Inputs::default();
    let mut filter = String::new();
    let mut style = KeyStyle::Glyphs;
    while let Some(arg) = args.next() {
        let mut path = |flag: &str| args.next().ok_or_else(|| format!("{flag} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--from" | "--driftwm-from" => inputs.driftwm = Some(path(&arg)?),
            "--kitty-from" => inputs.kitty = Some(path(&arg)?),
            "--tridactyl-from" => inputs.tridactyl = Some(path(&arg)?),
            "--keys" => {
                let value = path(&arg)?;
                style = KeyStyle::parse(&value)
                    .ok_or_else(|| format!("--keys takes glyphs or names, not {value:?}"))?;
            }
            word if Source::ALL.iter().any(|s| s.name() == word) => {
                filter.push_str(&format!("!{word} "));
            }
            _ => return Err(format!("unrecognised argument {arg:?}\n\n{USAGE}")),
        }
    }

    let (entries, warnings) = load(&inputs)?;
    let mut app = App::new(entries, warnings, filter, style);

    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, &mut app);
    ratatui::restore();
    result.map_err(|e| e.to_string())
}

/// Every source's entries, in source order, plus a warning per source that
/// failed. Fails only when nothing loaded.
fn load(inputs: &Inputs) -> Result<(Vec<Entry>, Vec<String>), String> {
    let explicit = inputs.driftwm.is_some() || inputs.kitty.is_some() || inputs.tridactyl.is_some();
    let mut all = Vec::new();
    let mut warnings = Vec::new();
    for source in Source::ALL {
        let from = match source {
            Source::Driftwm => &inputs.driftwm,
            Source::Kitty => &inputs.kitty,
            Source::Tridactyl => &inputs.tridactyl,
        };
        if explicit && from.is_none() {
            continue;
        }
        let loaded = match (source, from) {
            (Source::Driftwm, Some(f)) => read_source(f).and_then(|j| driftwm_entries(&j)),
            (Source::Driftwm, None) => fetch_from_driftwm().and_then(|j| driftwm_entries(&j)),
            (Source::Kitty, Some(f)) => read_source(f).and_then(|j| kitty_entries(&j)),
            (Source::Kitty, None) => fetch_from_kitty().and_then(|j| kitty_entries(&j)),
            (Source::Tridactyl, Some(f)) => read_source(f).and_then(|rc| tridactyl_entries(&rc)),
            (Source::Tridactyl, None) => tridactyl_entries(&read_tridactylrc()),
        };
        match loaded {
            Ok(entries) => all.extend(entries),
            Err(e) => warnings.push(format!("{}: {}", source.name(), first_line(&e))),
        }
    }
    if all.is_empty() {
        return Err(if warnings.is_empty() {
            "no shortcuts found".to_owned()
        } else {
            warnings.join("\n")
        });
    }
    Ok((all, warnings))
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text)
}

fn driftwm_entries(json: &str) -> Result<Vec<Entry>, String> {
    Ok(entries(&parse_reply(json)?))
}

/// Ask kitty itself for its shortcuts: only its bundled interpreter can load
/// its config parser.
fn fetch_from_kitty() -> Result<String, String> {
    let output = Command::new("kitty")
        .args(["+runpy", KITTY_SCRIPT])
        .output()
        .map_err(|e| format!("cannot run `kitty`: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let last = stderr.lines().last().unwrap_or("").trim();
        return Err(format!("`kitty +runpy` failed: {last}"));
    }
    String::from_utf8(output.stdout).map_err(|e| e.to_string())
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

fn fetch_from_driftwm() -> Result<String, String> {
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

fn read_source(source: &str) -> Result<String, String> {
    if source == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("cannot read stdin: {e}"))?;
        Ok(buf)
    } else {
        std::fs::read_to_string(source).map_err(|e| format!("cannot read {source}: {e}"))
    }
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> std::io::Result<()> {
    loop {
        terminal.draw(|frame| ui::render(frame, app))?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Release && handle_key(app, key).is_break() {
            return Ok(());
        }
    }
}

fn handle_key(app: &mut App, key: KeyEvent) -> std::ops::ControlFlow<()> {
    let page = app.viewport.saturating_sub(1).max(1) as isize;
    match (key.code, key.modifiers.contains(KeyModifiers::CONTROL)) {
        (KeyCode::Char('c'), true) => return std::ops::ControlFlow::Break(()),
        (KeyCode::Esc, _) if app.filter.is_empty() => return std::ops::ControlFlow::Break(()),
        (KeyCode::Esc, _) | (KeyCode::Char('u'), true) => app.edit_filter(String::clear),
        (KeyCode::Tab, _) => app.style = app.style.toggled(),
        (KeyCode::Backspace, _) => app.edit_filter(|f| {
            f.pop();
        }),
        (KeyCode::Up, _) => app.scroll_by(-1),
        (KeyCode::Down, _) => app.scroll_by(1),
        (KeyCode::PageUp, _) => app.scroll_by(-page),
        (KeyCode::PageDown, _) => app.scroll_by(page),
        (KeyCode::Home, _) => app.scroll = 0,
        (KeyCode::End, _) => app.scroll = usize::MAX,
        (KeyCode::Char(c), false) => app.edit_filter(|f| f.push(c)),
        _ => {}
    }
    std::ops::ControlFlow::Continue(())
}

#[cfg(test)]
mod tests {
    use std::ops::ControlFlow;

    use super::*;
    use crate::model::tests::SAMPLE;

    fn app() -> App {
        App::new(
            entries(&parse_reply(SAMPLE).unwrap()),
            Vec::new(),
            String::new(),
            KeyStyle::Glyphs,
        )
    }

    fn press(app: &mut App, code: KeyCode) -> ControlFlow<()> {
        handle_key(app, KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn typing_filters_and_escape_clears_before_quitting() {
        let mut app = app();
        for c in "zoom".chars() {
            assert!(press(&mut app, KeyCode::Char(c)).is_continue());
        }
        assert_eq!(app.filter, "zoom");
        assert!(press(&mut app, KeyCode::Esc).is_continue());
        assert_eq!(app.filter, "");
        assert!(press(&mut app, KeyCode::Esc).is_break());
    }

    #[test]
    fn tab_switches_between_glyphs_and_names() {
        let mut app = app();
        assert_eq!(app.style, KeyStyle::Glyphs);
        let _ = press(&mut app, KeyCode::Tab);
        assert_eq!(app.style, KeyStyle::Names);
        let _ = press(&mut app, KeyCode::Tab);
        assert_eq!(app.style, KeyStyle::Glyphs);
        assert_eq!(app.filter, "");
    }

    #[test]
    fn filtering_resets_the_scroll() {
        let mut app = app();
        app.scroll = 7;
        let _ = press(&mut app, KeyCode::Char('z'));
        assert_eq!(app.scroll, 0);
    }

    #[test]
    fn ctrl_c_quits_even_with_a_filter() {
        let mut app = app();
        let _ = press(&mut app, KeyCode::Char('z'));
        let quit = handle_key(
            &mut app,
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        );
        assert!(quit.is_break());
    }
}
