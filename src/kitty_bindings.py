# Print kitty's effective keyboard shortcuts (defaults merged with the user's
# kitty.conf) as JSON: [{"trigger": "ctrl+shift+c", "action": "copy_to_clipboard"}].
# Run through kitty itself (`kitty +runpy "$(cat kitty_bindings.py)"`): only
# kitty's own interpreter can import its config parser. Everything lives in one
# function because `+runpy` exec()s with split globals/locals, which breaks
# module-level helpers.
def main():
    import json
    import os

    from kitty.config import load_config
    from kitty.key_encoding import functional_key_number_to_name_map

    def spell(single):
        mods = [n for bit, n in ((4, "ctrl"), (1, "shift"), (2, "alt"), (8, "super")) if single.mods & bit]
        name = functional_key_number_to_name_map.get(single.key)
        return "+".join(mods + [name.lower() if name else {32: "space", 43: "plus"}.get(single.key, chr(single.key))])

    explicit = os.path.expanduser("~/.config/kitty/kitty.conf")
    opts = load_config(explicit) if os.path.exists(explicit) else load_config()
    by_trigger = {}  # a later definition of the same keys replaces an earlier one
    for mode in opts.keyboard_modes.values():
        if mode.name:  # only the default keyboard mode; named modes are rare
            continue
        for defs in mode.keymap.values():
            for d in defs:
                if d.definition and d.definition != "no_op":
                    trigger = " > ".join(spell(k) for k in d.full_key_sequence_to_trigger)
                    by_trigger[trigger] = d.definition
    print(json.dumps([{"trigger": t, "action": a} for t, a in by_trigger.items()]))


main()
