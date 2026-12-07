//! Reads an addon's `.toc` file: the text file that tells WoW the addon's
//! name, version and which game versions it was made for.
//!
//! Metadata lines look like `## Title: My Addon`. Every other line is a
//! comment (`# ...`) or a file to load, which we don't need.
//! See <https://warcraft.wiki.gg/wiki/TOC_format>.

/// The metadata of one `.toc` file that an addon manager cares about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Toc {
    /// `## Title`, as written (it may contain WoW color codes).
    pub title: Option<String>,
    /// `## Version`.
    pub version: Option<String>,
    /// `## Interface`: the game versions the addon targets, e.g. `110207`.
    /// One file can list several, separated by commas.
    pub interfaces: Vec<u32>,
    /// `## Notes`: a one-line description.
    pub notes: Option<String>,
    /// `## Author`.
    pub author: Option<String>,
}

impl Toc {
    /// Parses the text of a `.toc` file. Never fails: unknown or broken
    /// lines are skipped, the way the game itself does.
    pub fn parse(text: &str) -> Toc {
        let mut toc = Toc::default();
        // Many editors on Windows save a byte order mark at the start.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for line in text.lines() {
            let Some((key, value)) = metadata(line) else {
                continue;
            };
            // `slot` borrows the field to fill, so one `if` below serves all
            // the text fields.
            let slot = match key.to_ascii_lowercase().as_str() {
                "title" => &mut toc.title,
                "version" => &mut toc.version,
                "notes" => &mut toc.notes,
                "author" => &mut toc.author,
                "interface" => {
                    toc.interfaces = parse_interfaces(value);
                    continue;
                }
                _ => continue,
            };
            // Keep the first value: later ones are usually localized copies.
            if slot.is_none() && !value.is_empty() {
                *slot = Some(value.to_string());
            }
        }
        toc
    }
}

/// Splits a `## Key: Value` line into its trimmed key and value.
fn metadata(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("##")?;
    let (key, value) = rest.split_once(':')?;
    Some((key.trim(), value.trim()))
}

/// Parses `110207, 50500` into `[110207, 50500]`, skipping bad entries.
fn parse_interfaces(value: &str) -> Vec<u32> {
    value
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_metadata_and_skips_files_and_comments() {
        let toc = Toc::parse(
            "\u{feff}## Interface: 110207\r\n\
             ## Title: Details! Damage Meter\r\n\
             ## Title-deDE: Details! Schadensmesser\r\n\
             ## Notes: Shows damage\r\n\
             ##Author:Tercio\r\n\
             ## Version: #Details.20250101\r\n\
             # Title: just a comment\r\n\
             core.lua\r\n",
        );
        assert_eq!(
            toc,
            Toc {
                title: Some("Details! Damage Meter".into()),
                version: Some("#Details.20250101".into()),
                interfaces: vec![110207],
                notes: Some("Shows damage".into()),
                author: Some("Tercio".into()),
            }
        );
    }

    #[test]
    fn several_interfaces_and_bad_entries() {
        let toc = Toc::parse("## Interface: 110207, 50500,11507 , oops,\n");
        assert_eq!(toc.interfaces, vec![110207, 50500, 11507]);
    }

    #[test]
    fn keys_ignore_case_and_empty_values_are_none() {
        let toc = Toc::parse("## VERSION: 1.2\n## Title:\n## Author\n");
        assert_eq!(toc.version.as_deref(), Some("1.2"));
        assert_eq!(toc.title, None);
        assert_eq!(toc.author, None);
    }

    #[test]
    fn empty_file_has_no_metadata() {
        assert_eq!(Toc::parse(""), Toc::default());
    }
}
