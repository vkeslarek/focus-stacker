//! The tables of `docs/glossary.md`: the allowed acronyms, short names and library words.

/// One row of a glossary table: the words it allows and what they stand for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlossaryEntry {
    /// The allowed words of the first cell, lowercased (`RAW, CR3` gives `raw` and `cr3`).
    pub words: Vec<String>,
    /// The second cell: the expansion of an acronym or the reason for a short name.
    pub meaning: String,
}

/// The parsed tables of the glossary file.
#[derive(Clone, Debug, Default)]
pub struct Glossary {
    entries: Vec<GlossaryEntry>,
}

impl Glossary {
    /// Parses the markdown tables of `text`. The header row of each table (the row above a
    /// `| --- |` separator) is skipped; rows outside tables are ignored.
    pub fn parse(text: &str) -> Glossary {
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let mut entries = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if !line.starts_with('|') || Self::is_separator(line) {
                continue;
            }
            let next_is_separator = lines
                .get(index + 1)
                .is_some_and(|next| Self::is_separator(next));
            if next_is_separator {
                continue;
            }
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() < 2 {
                continue;
            }
            entries.push(GlossaryEntry {
                words: Self::words_of(cells[0]),
                meaning: cells[1].to_string(),
            });
        }
        Glossary { entries }
    }

    /// Every row of every table.
    pub fn entries(&self) -> &[GlossaryEntry] {
        &self.entries
    }

    /// Every allowed word, lowercased.
    pub fn words(&self) -> Vec<String> {
        self.entries
            .iter()
            .flat_map(|entry| entry.words.clone())
            .collect()
    }

    /// Whether `line` is the `| --- | --- |` row under a table header.
    fn is_separator(line: &str) -> bool {
        line.starts_with('|')
            && line
                .chars()
                .all(|character| matches!(character, '|' | '-' | ':' | ' '))
    }

    /// The words of a first cell: comma separated, backticks removed, lowercased.
    fn words_of(cell: &str) -> Vec<String> {
        cell.split(',')
            .map(|word| word.trim().trim_matches('`').to_lowercase())
            .filter(|word| !word.is_empty())
            .collect()
    }
}
