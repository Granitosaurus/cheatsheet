# driftwm-cheatsheet

One terminal cheatsheet of keyboard shortcuts from several sources, in a single
filterable list. Sources today:

- **driftwm**: the bindings your running compositor has loaded
  (`driftwm msg --json bindings`): built-in defaults merged with your config,
  including anything you unbound. Gesture, touch and hot-corner bindings are
  not listed (the request does not report them yet).
- **kitty**: kitty's defaults merged with your `kitty.conf` (remaps and
  removals included), read through `kitty +runpy` (`src/kitty_bindings.py`),
  since only kitty's bundled interpreter can load its config parser. Multi-key
  shortcuts read `Ctrl + Shift + P, F`. Mouse actions are not listed.

- **tridactyl**: Firefox's tridactyl, normal mode only: the default binds it ships (bundled,
  `src/tridactyl_defaults.json`, from tridactyl 1.25) with the `bind`, `unbind` and `reset` lines of your
  `tridactylrc` applied (`~/.config/tridactyl/tridactylrc`, else `~/.tridactylrc`). Tridactyl's live config
  sits in Firefox's extension storage, which can't be read from outside, so write it out with
  `:mktridactylrc` to see your own binds. Other modes (`--mode=...`) and `bindurl` are skipped. Key
  sequences read `g ‣ t`.

A source that cannot be read (driftwm not running, no kitty on the PATH) is
skipped with a warning in the footer; the rest still show.

Each source is grouped into sections (driftwm: Apps, Windows, Navigation, Zoom,
Bookmarks, Session, Mouse, Modifier taps; kitty: Windows, Clipboard,
Scrollback, Tabs, Font and look, Kittens, Session), described in plain words,
and shown next to the action as written in the config. Keys bound to the same
action share a row.

- **Type** to filter: every word must match the keys, wording, action, section
  or source name.
- **`!bang`** words pick sources, DuckDuckGo style, by any prefix of the name:
  `!k tab` is kitty's tab shortcuts, `!d zoom` driftwm's zoom ones, `!k !d`
  both. The bang can sit anywhere in the line.
- Keys are drawn as keycap glyphs, spaced apart: `⌘` Super, `⌃` Ctrl, `⌥` Alt, `⇧` Shift, then the key
  (`⌃ ⇧ T`), with `⏎ ⎋ ⌫ ␣ ⇥ ←↑↓→` for the keys that have a symbol and `‣` between the steps of a kitty
  chord (`⌃ ⇧ P ‣ F`). Typing the words (`super`, `ctrl`, `return`) still filters.
  **Tab** switches to spelled-out names (`Ctrl + Shift + T`) and back; `--keys glyphs|names` picks the
  starting style. An action bound to
  several keys shows one key per line.
- **Esc** clears the filter, then quits. **↑ ↓ PgUp PgDn Home End** scroll.
- `driftwm-cheatsheet kitty` starts with `!kitty` already typed (same for
  `driftwm`), which suits a key per source.

Adding a source is a variant in `model::Source`, a loader that
turns its output into `Entry`s, and a line in `main::load`.

## Build and run

A standalone crate:

```sh
cargo build --release
target/release/driftwm-cheatsheet
```

`--driftwm-from <file|->`, `--kitty-from <file|->` and `--tridactyl-from <file|->` (a tridactylrc)
read a source's data from a file or stdin instead of asking the program (`--from` means `--driftwm-from`); when
given, only those sources load. Handy to try it outside a session.

## Install

```sh
nix profile install .          # from a checkout; `nix profile remove driftwm-cheatsheet` undoes it
```

or `nix build` and run `result/bin/driftwm-cheatsheet`. The package is `packages.<system>.default`
of this flake, if you would rather pull it in as a flake input (note this repo is private, so
the machine doing the fetching needs a key that can read it).

## Bind it to a key

It is an ordinary terminal program, so any terminal will host it:

```toml
[keybindings]
"mod+slash" = "spawn foot -a cheatsheet driftwm-cheatsheet"
```

Give that `app_id` a window rule to size and place it as a floating overlay.

## Plans

driftwm, kitty and tridactyl are in. Tridactyl's visual, hint, ex and insert-mode binds are not listed yet.
