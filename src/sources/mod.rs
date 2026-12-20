//! Where shortcuts come from. One file per program in this directory; each
//! implements [`Provider`] and is listed in [`ALL`], which is all it takes for
//! the program to show up (and to get `--<name>-from`, a `!bang` and a
//! command-line word). See CONTRIBUTING.md for a walk-through.

pub mod driftwm;
pub mod kitty;
pub mod tridactyl;

use crate::model::{Entry, Source};

/// A program whose shortcuts the cheatsheet can list.
pub trait Provider: Sync {
    /// The name shown on screen, used by `!bang` filters and `--<name>-from`.
    fn source(&self) -> Source;

    /// What it reads, in a few words, for `--help`.
    fn about(&self) -> &'static str;

    /// The program's shortcuts. `input` is `None` to ask the real program or
    /// config, or the text of a file given with `--<name>-from`, for trying
    /// things outside a session and for tests. Return `Err` with a one-line
    /// reason when the program is not there; the other sources still show.
    fn load(&self, input: Option<&str>) -> Result<Vec<Entry>, String>;
}

/// Every source, in the order they are shown.
pub const ALL: &[&dyn Provider] = &[&driftwm::Driftwm, &kitty::Kitty, &tridactyl::Tridactyl];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_names_are_unique_lowercase_words() {
        let names: Vec<&str> = ALL.iter().map(|p| p.source().name()).collect();
        for (i, name) in names.iter().enumerate() {
            assert!(!name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase()));
            assert!(!names[..i].contains(name), "{name} is listed twice");
        }
    }

    #[test]
    fn every_source_loads_something_from_its_sample() {
        // tridactyl needs no input: its defaults are bundled, an empty rc is fine.
        assert!(!tridactyl::Tridactyl.load(Some("")).unwrap().is_empty());
        assert!(!driftwm::sample_entries().is_empty());
        assert!(!kitty::sample_entries().is_empty());
    }
}
