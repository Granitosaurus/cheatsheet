# cheatsheet-tui

One terminal cheatsheet for the keyboard shortcuts of all the programs you use,
in a single filterable list.

![The list, with driftwm, kitty and tridactyl in one place](docs/overview.png)

Type to filter. `!bang` words pick sources, DuckDuckGo style: `!k tab` is
kitty's tab shortcuts.

![A filter scoped to one source](docs/kitty-tabs.png)

Shortcuts come straight from each program's own idea of its bindings (defaults
merged with your config, remaps and unbinds included), so the list is what is
actually bound on your machine. Bind it to a key and it is a popup you can
open from anywhere.

## Sources

| source | where the shortcuts come from | notes |
|---|---|---|
| **driftwm** | the running compositor, `driftwm msg --json bindings` | defaults merged with your config. Gesture, touch and hot-corner bindings are not listed (the request does not report them yet). |
| **kitty** | `kitty +runpy` loading kitty's config parser (`src/sources/kitty_bindings.py`) | defaults merged with your `kitty.conf`. Multi-key shortcuts read `⌃ ⇧ P ‣ F`. Mouse actions are not listed. |
| **tridactyl** | tridactyl's default normal-mode binds (bundled) with the `bind`, `unbind` and `reset` lines of your `tridactylrc` applied | `~/.config/tridactyl/tridactylrc`, else `~/.tridactylrc`. Tridactyl's live config sits in Firefox's extension storage, which can't be read from outside, so write it out with `:mktridactylrc` to see your own binds. Other modes and `bindurl` are skipped. |

A source that cannot be read (driftwm not running, no kitty on the `PATH`) is
skipped with a warning in the footer; the rest still show. **Want your program
in the list?** [Adding a source](CONTRIBUTING.md) is one file and one line.

## Using it

- **Type** to filter: every word must match the keys, wording, action, section
  or source name.
- **`!bang`** words pick sources by any prefix of the name: `!k tab` is kitty's
  tab shortcuts, `!t hint` tridactyl's hint ones, `!k !t copy` both. The bang
  can sit anywhere in the line.
- Keys are drawn as keycap glyphs: `⌘` Super, `⌃` Ctrl, `⌥` Alt, `⇧` Shift,
  then the key (`⌃ ⇧ T`), with `⏎ ⎋ ⌫ ␣ ⇥ ←↑↓→` for the keys that have a
  symbol and `‣` between the steps of a key sequence (`⌃ ⇧ P ‣ F`). Typing the
  words (`super`, `ctrl`, `return`) still filters.
- **Tab** switches to spelled-out names (`Ctrl + Shift + T`, `y, y`) and back;
  `--keys glyphs|names` picks the starting style. An action bound to several
  keys shows one key per line.
- **Esc** clears the filter, then quits. **↑ ↓ PgUp PgDn Home End** scroll.
- `cheatsheet-tui kitty` starts with `!kitty` already typed (same for any
  source name), which suits a key per source.

![Names style, several sources in one filter](docs/names-multi-source.png)

`--<source>-from <file|->` (`--driftwm-from`, `--kitty-from`,
`--tridactyl-from`; `--from` means `--driftwm-from`) reads a source's data from
a file or stdin instead of asking the program (for tridactyl, a tridactylrc).
When given, only those sources load. Handy to try things outside a session.

## Install

From a checkout, with a Rust toolchain:

```sh
cargo install --path .
```

With Nix:

```sh
nix run github:Granitosaurus/cheatsheet-tui
nix profile install github:Granitosaurus/cheatsheet-tui   # `nix profile remove cheatsheet-tui` undoes it
```

or as a flake input: the package is `packages.<system>.default`.

## Bind it to a key

It is an ordinary terminal program, so any terminal will host it. For
driftwm (`config.toml`):

```toml
[keybindings]
"mod+slash" = "spawn kitty --class cheatsheet --override font_size=14 cheatsheet-tui"
```

Give that `app_id` a window rule to size and place it as a floating overlay.
Other compositors and hotkey daemons work the same way: spawn a terminal that
runs `cheatsheet-tui`.

## Contributing

New sources are the most useful contribution; see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

GPL-3.0-or-later; see [LICENSE](LICENSE).
