# Contributing

The most useful contribution is **a new source**: the shortcuts of another
program (tmux, vim, sway, zellij, a window manager, a shell, ...). Everything
else (bug fixes, nicer wording for an existing source's actions) is welcome
too; open an issue or a pull request.

Code written with an AI assistant is fine, as long as you have run it, the
tests pass, and the PR says which program and version you tried it against.

## Build and test

```sh
cargo test                     # unit tests, no program needs to be installed
cargo clippy --all-targets
cargo fmt
cargo run -- tmux              # open with a source's `!bang` already typed
```

`nix build` does the same inside the flake. Rust 2024 edition.

## What a source is

One file in `src/sources/`, one line in `src/sources/mod.rs`. Nothing else in
the program needs to know about it: its `--<name>-from` flag, its `!bang`
filter, its `--help` line, its title entry and its command-line word all come
from the registry.

A source implements `Provider`:

```rust
pub struct Tmux;

impl Provider for Tmux {
    fn source(&self) -> Source { SOURCE }                  // the name: lowercase letters only
    fn about(&self) -> &'static str { "tmux's key tables (`tmux list-keys`)" }
    fn load(&self, input: Option<&str>) -> Result<Vec<Entry>, String> {
        let text = match input {
            Some(text) => text.to_owned(),                 // --tmux-from <file|->
            None => run_tmux()?,                           // the real program
        };
        Ok(entries(&text)?)
    }
}
```

and registers itself:

```rust
// src/sources/mod.rs
pub mod tmux;
pub const ALL: &[&dyn Provider] = &[&driftwm::Driftwm, &kitty::Kitty, &tridactyl::Tridactyl, &tmux::Tmux];
```

Each shortcut becomes an `Entry` (see `src/model.rs`):

| field | what it holds | example |
|---|---|---|
| `group` | the section it is listed under, a `Group` | `Group::Tabs` |
| `keys` | the trigger(s) as keycap glyphs, one per line on screen | `["⌃ ⇧ T"]` |
| `long_keys` | the same spelled out, so typing "ctrl" still finds it | `["Ctrl + Shift + T"]` |
| `what` | what it does, in plain words | `"New tab"` |
| `raw` | the action as written in the program's config | `"new_tab"` |

How to get there:

- **Read the program's own answer, not its config files**, when it has one
  (`driftwm msg --json bindings`, `tmux list-keys`, `kitty +runpy`). That gets
  defaults, remaps and unbinds right for free. When it has none, parse the
  config over the program's defaults, as `tridactyl.rs` does.
- **Spell keys with `src/keys.rs`**: split your program's trigger syntax into
  modifier words (`ctrl`, `alt`, `shift`, `super`) and a key name, then
  `glyph_trigger` / `pretty_trigger` do the keycaps (`⌘ ⌃ ⌥ ⇧ ⏎ ⎋ ...`) and
  the spelled-out form. Key sequences ("press `g` then `t`") join their steps
  with ` ‣ ` in `keys` and `, ` in `long_keys`.
- **Word the actions** with a `describe(action) -> (Group, String)` function: a
  `match` on the action name, with the known ones in plain words and a final
  `_ => (Group::Other, action.to_owned())` so an action you have not seen
  (a newer version, a user's own command) still shows up as written. Look at
  `describe_kitty` in `kitty.rs` for the shape.
- **Merge keys bound to the same action** into one row: sort your entries by
  `(source, group, what, keys)` and pass them through `merge_same_action`.
- **Add a `Group`** in `src/model.rs` if no section fits (add it to the enum,
  to `Group::title`, and keep the enum in the order sections should appear).
- **Fail with one line.** Return `Err("cannot run `tmux`: ...")` when the
  program is missing or not running; the user sees it in the footer and the
  other sources still load.

## Tests

Put a small realistic sample of the program's output in a `const SAMPLE`
inside your module's `tests`, and check:

- keys are spelled right (`keys` and `long_keys`),
- known actions land in the right `Group` with the right wording,
- an unknown action falls back to the raw string,
- bindings for the same action share a row,
- garbage input is an `Err`, not a panic.

Do not put your own configuration in a sample (paths, hostnames, private
bindings). Invent neutral ones.

Then run the program against the real thing, and against a file:
`cargo run -- --tmux-from sample.txt`.

## Bundled data

`tridactyl` ships tridactyl's default binds in `src/sources/tridactyl_defaults.json`,
since tridactyl keeps its live config where nothing outside Firefox can read it.
Regenerate it from an installed extension with
`node scripts/tridactyl-defaults.mjs path/to/tridactyl.xpi > src/sources/tridactyl_defaults.json`.
If your source needs data like that, keep a script next to it that rebuilds
the file, so the next person can bump it.

## Style

`cargo fmt`, no clippy warnings, comments that say why. Keep the user's data
out of the repo. One commit per logical change, with a message that says what
changed and why.

## License

By contributing you agree your work is released under the project's licence,
GPL-3.0-or-later (see `LICENSE`).
