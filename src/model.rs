//! The rows the cheatsheet shows: sections, entries, the filter and the app
//! state. Sources (`sources/`) turn a program's shortcuts into `Entry`s.

/// Section order on screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Apps,
    Windows,
    Navigation,
    Zoom,
    Bookmarks,
    Clipboard,
    Scrollback,
    Scrolling,
    Hints,
    Tabs,
    Font,
    Kittens,
    Session,
    Mouse,
    Taps,
    Other,
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Apps => "Apps",
            Group::Windows => "Windows",
            Group::Navigation => "Navigation",
            Group::Zoom => "Zoom",
            Group::Bookmarks => "Bookmarks",
            Group::Clipboard => "Clipboard",
            Group::Scrollback => "Scrollback",
            Group::Scrolling => "Scrolling",
            Group::Hints => "Hints",
            Group::Tabs => "Tabs",
            Group::Font => "Font and look",
            Group::Kittens => "Kittens",
            Group::Session => "Session",
            Group::Mouse => "Mouse",
            Group::Taps => "Modifier taps",
            Group::Other => "Other",
        }
    }
}

/// Where a shortcut comes from: a program's name, as its `sources/` module
/// declares it. Any prefix of the name selects it in the filter (`!k`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Source(&'static str);

impl Source {
    pub const fn new(name: &'static str) -> Self {
        Source(name)
    }

    pub fn name(self) -> &'static str {
        self.0
    }

    /// The source a `!bang` names: any prefix of the name selects it, so `!k`
    /// is kitty.
    fn matches_bang(self, bang: &str) -> bool {
        self.0.starts_with(&bang.to_lowercase())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub source: Source,
    pub group: Group,
    /// The triggers bound to this action, as keycap glyphs (`⌘ ⏎`), one per
    /// line on screen.
    pub keys: Vec<String>,
    /// The same triggers spelled out (`Super + Return`), kept so typing
    /// "super" or "ctrl" in the filter still finds them.
    pub long_keys: Vec<String>,
    pub what: String,
    /// The action as written in the config.
    pub raw: String,
}

impl Entry {
    fn haystack(&self) -> String {
        format!(
            "{} {} {} {} {} {}",
            self.keys.join(" "),
            self.long_keys.join(" "),
            self.what,
            self.raw,
            self.group.title(),
            self.source.name()
        )
        .to_lowercase()
    }
}
/// Fold rows that do the same thing into one, so `Super + Left` and `Super + H`
/// bound to the same action become one row with a key per line. Expects `rows`
/// sorted so such rows are adjacent.
pub(crate) fn merge_same_action(rows: Vec<Entry>) -> Vec<Entry> {
    let mut merged: Vec<Entry> = Vec::new();
    for row in rows {
        match merged.last_mut() {
            Some(last)
                if (last.source, last.group, &last.what, &last.raw)
                    == (row.source, row.group, &row.what, &row.raw) =>
            {
                last.keys.extend(row.keys);
                last.long_keys.extend(row.long_keys);
            }
            _ => merged.push(row),
        }
    }
    merged
}

#[derive(Debug, PartialEq, Eq)]
pub enum Row<'a> {
    Header(Source, Group),
    /// One line of an entry: line 0 carries the wording, later lines are the
    /// further keys bound to the same action.
    Entry(&'a Entry, usize),
}

/// A filter line taken apart: `!bang` words pick sources, every other word is
/// a term that must match.
struct Query {
    sources: Vec<String>,
    terms: Vec<String>,
}

impl Query {
    fn parse(filter: &str) -> Self {
        let mut query = Query {
            sources: Vec::new(),
            terms: Vec::new(),
        };
        for word in filter.split_whitespace() {
            match word.strip_prefix('!') {
                Some(bang) if !bang.is_empty() => query.sources.push(bang.to_owned()),
                _ => query.terms.push(word.to_lowercase()),
            }
        }
        query
    }

    /// With no bang every source is in; with several, any of them.
    fn allows(&self, source: Source) -> bool {
        self.sources.is_empty() || self.sources.iter().any(|b| source.matches_bang(b))
    }
}

/// The entries matching the filter: sources picked by `!bang` words (any
/// prefix of a source name, several allowed) and every other word matching
/// keys, wording, raw action, section or source name, case insensitively. Each
/// source's section is preceded by a header.
pub fn visible_rows<'a>(entries: &'a [Entry], filter: &str) -> Vec<Row<'a>> {
    let query = Query::parse(filter);
    let mut rows = Vec::new();
    let mut current = None;
    for entry in entries {
        if !query.allows(entry.source) {
            continue;
        }
        let hay = entry.haystack();
        if !query.terms.iter().all(|t| hay.contains(t.as_str())) {
            continue;
        }
        if current != Some((entry.source, entry.group)) {
            current = Some((entry.source, entry.group));
            rows.push(Row::Header(entry.source, entry.group));
        }
        rows.extend((0..entry.keys.len().max(1)).map(|line| Row::Entry(entry, line)));
    }
    rows
}

/// How triggers are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyStyle {
    /// `⌃ ⇧ T`
    Glyphs,
    /// `Ctrl + Shift + T`
    Names,
}

impl KeyStyle {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "glyphs" => Some(Self::Glyphs),
            "names" => Some(Self::Names),
            _ => None,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Glyphs => Self::Names,
            Self::Names => Self::Glyphs,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Glyphs => "glyphs",
            Self::Names => "names",
        }
    }
}

impl Entry {
    /// The triggers in the chosen style, one per line.
    pub fn keys_in(&self, style: KeyStyle) -> &[String] {
        match style {
            KeyStyle::Glyphs => &self.keys,
            KeyStyle::Names => &self.long_keys,
        }
    }
}
#[derive(Debug)]
pub struct App {
    pub style: KeyStyle,
    /// Sources that loaded, in display order.
    pub sources: Vec<Source>,
    /// Sources that failed to load, with the reason; shown in the footer.
    pub warnings: Vec<String>,
    pub entries: Vec<Entry>,
    pub filter: String,
    pub scroll: usize,
    /// Body height from the last frame, for page-wise scrolling.
    pub viewport: usize,
}
impl App {
    pub fn new(
        entries: Vec<Entry>,
        warnings: Vec<String>,
        filter: String,
        style: KeyStyle,
    ) -> Self {
        let mut sources: Vec<Source> = Vec::new();
        for entry in &entries {
            if !sources.contains(&entry.source) {
                sources.push(entry.source);
            }
        }
        Self {
            style,
            sources,
            warnings,
            entries,
            filter,
            scroll: 0,
            viewport: 10,
        }
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        visible_rows(&self.entries, &self.filter)
    }

    pub fn scroll_by(&mut self, delta: isize) {
        self.scroll = self.scroll.saturating_add_signed(delta);
    }

    pub fn edit_filter(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.filter);
        self.scroll = 0;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::sources::{driftwm, kitty};

    fn sample() -> Vec<Entry> {
        driftwm::sample_entries()
    }

    #[test]
    fn rows_are_grouped_in_section_order_with_headers() {
        let e = sample();
        let headers: Vec<_> = visible_rows(&e, "")
            .into_iter()
            .filter_map(|r| match r {
                Row::Header(_, g) => Some(g),
                Row::Entry(..) => None,
            })
            .collect();
        assert_eq!(
            headers,
            [
                Group::Apps,
                Group::Windows,
                Group::Navigation,
                Group::Zoom,
                Group::Mouse,
                Group::Taps,
                Group::Other
            ]
        );
    }

    #[test]
    fn filter_terms_are_anded_and_case_insensitive() {
        let e = sample();
        let hits = |q: &str| {
            visible_rows(&e, q)
                .into_iter()
                .filter(|r| matches!(r, Row::Entry(_, 0)))
                .count()
        };
        assert_eq!(hits("ZOOM"), 2);
        assert_eq!(hits("zoom super"), 2);
        assert_eq!(hits("zoom wheel"), 1);
        assert_eq!(hits("nothing like this"), 0);
        assert!(visible_rows(&e, "nothing like this").is_empty());
    }

    #[test]
    fn filter_matches_the_raw_action_and_section_name() {
        let e = sample();
        assert!(!visible_rows(&e, "focus-nearest").is_empty());
        assert!(!visible_rows(&e, "modifier taps").is_empty());
    }

    fn visible_entries<'a>(e: &'a [Entry], filter: &str) -> Vec<&'a Entry> {
        visible_rows(e, filter)
            .into_iter()
            .filter_map(|r| match r {
                Row::Entry(e, 0) => Some(e),
                Row::Entry(..) => None,
                Row::Header(..) => None,
            })
            .collect()
    }

    fn both_sources() -> Vec<Entry> {
        let mut all = sample();
        all.extend(kitty::sample_entries());
        all
    }

    #[test]
    fn a_bang_scopes_to_a_source_by_any_prefix() {
        let all = both_sources();
        assert!(
            visible_entries(&all, "!k")
                .iter()
                .all(|e| e.source == kitty::SOURCE)
        );
        assert!(visible_entries(&all, "!kitty").len() == visible_entries(&all, "!K").len());
        assert!(
            visible_entries(&all, "!d")
                .iter()
                .all(|e| e.source == driftwm::SOURCE)
        );
        assert!(visible_entries(&all, "!nope").is_empty());
    }

    #[test]
    fn a_bang_combines_with_terms_and_with_other_bangs() {
        let all = both_sources();
        // "page" only matches kitty's scroll row, "close"/"zoom" only driftwm's
        assert_eq!(visible_entries(&all, "!k page").len(), 1);
        assert!(visible_entries(&all, "!d page").is_empty());
        assert_eq!(
            visible_entries(&all, "!k !d").len(),
            visible_entries(&all, "").len()
        );
        // the bang can sit anywhere in the line
        assert_eq!(visible_entries(&all, "page !k").len(), 1);
        // a lone `!` is an ordinary character, not a bang
        assert!(visible_entries(&all, "!").is_empty());
    }

    #[test]
    fn the_source_name_is_searchable_without_a_bang() {
        let all = both_sources();
        // driftwm's `spawn kitty ...` row matches the word too, so a superset
        let by_word = visible_entries(&all, "kitty");
        assert!(
            visible_entries(&all, "!k")
                .iter()
                .all(|e| by_word.contains(e))
        );
    }

    #[test]
    fn each_source_gets_its_own_headers_in_source_order() {
        let all = both_sources();
        let sources: Vec<Source> = visible_rows(&all, "")
            .into_iter()
            .filter_map(|r| match r {
                Row::Header(s, _) => Some(s),
                Row::Entry(..) => None,
            })
            .collect();
        let first_kitty = sources.iter().position(|s| *s == kitty::SOURCE).unwrap();
        assert!(sources[..first_kitty].iter().all(|s| *s == driftwm::SOURCE));
        assert!(sources[first_kitty..].iter().all(|s| *s == kitty::SOURCE));
    }

    #[test]
    fn modifier_words_still_filter_though_the_screen_shows_glyphs() {
        let all = sample();
        assert_eq!(visible_entries(&all, "ctrl").len(), 0);
        assert!(!visible_entries(&all, "super return").is_empty());
        assert!(!visible_entries(&all, "⌘ ⏎").is_empty());
        let kitty = kitty::sample_entries();
        assert_eq!(visible_entries(&kitty, "ctrl shift").len(), kitty.len());
    }

    #[test]
    fn a_row_has_one_line_per_key() {
        let kitty = kitty::sample_entries();
        let lines = visible_rows(&kitty, "bigger")
            .into_iter()
            .filter(|r| matches!(r, Row::Entry(..)))
            .count();
        assert_eq!(lines, 2);
    }
}
