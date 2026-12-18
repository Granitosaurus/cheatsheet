# driftwm-cheatsheet

A terminal cheatsheet of the keybindings your running driftwm has loaded. It
reads `driftwm msg --json bindings`, so it shows the *effective* bindings —
built-in defaults merged with your config, including anything you unbound —
and follows config reloads each time it is opened.

Bindings are grouped (Apps, Windows, Navigation, Zoom, Bookmarks, Session,
Mouse, Modifier taps), described in plain words, and shown next to the action
as written in the config. Keys bound to the same action share a row.

- **Type** to filter (every word must match the keys, wording, action or
  section); **Esc** clears the filter, then quits.
- **↑ ↓ PgUp PgDn Home End** scroll.

Gesture, touch and hot-corner bindings are not listed (the `bindings` request
does not report them yet).

## kitty shortcuts

`driftwm-cheatsheet kitty` shows kitty's keyboard shortcuts the same way:
kitty's defaults merged with your `kitty.conf` (remaps and removals included),
grouped into Windows, Clipboard, Scrollback, Tabs, Font and look, Kittens and
Session. It asks kitty itself through `kitty +runpy` (`src/kitty_bindings.py`),
since only kitty's bundled interpreter can load its config parser; `--from`
takes that script's JSON, as above. Multi-key shortcuts read `Ctrl + Shift + P, F`.
Mouse actions are not listed.

## Build and run

A standalone crate:

```sh
cargo build --release
target/release/driftwm-cheatsheet
```

`--from <file|->` reads the `bindings` JSON from a file or stdin instead of
asking the compositor, to try it outside a session.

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

Today it shows driftwm's bindings only. The point of keeping it in its own repo is to teach it more
sources, so one key answers "how do I do X?" across the desktop: kitty's and tridactyl's bindings
next, each read from the program's own config or query command, in the same filterable list.
