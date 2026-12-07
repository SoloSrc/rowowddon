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

/// Removes WoW's UI escape sequences from `text`, leaving what a player
/// reads. Addon titles often use them to add color or icons:
///
/// - `|cAARRGGBB` starts a color and `|r` ends it;
/// - `|cn<NAME>:` starts a named color (e.g. `|cnNORMAL_FONT_COLOR:`);
/// - `|T...|t` is a texture (icon) and `|A...|a` an atlas icon;
/// - `||` is a literal `|`.
///
/// Anything else is kept as written. See
/// <https://warcraft.wiki.gg/wiki/UI_escape_sequences>.
pub fn plain_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    // Copy text up to each `|`, then decide what the escape after it is.
    while let Some(bar) = rest.find('|') {
        out.push_str(&rest[..bar]);
        let escape = &rest[bar + 1..];
        let skip = match escape.as_bytes().first() {
            Some(b'|') => {
                out.push('|');
                1
            }
            Some(b'r') => 1,
            Some(b'c') if escape.starts_with("cn") => escape.find(':').map_or(1, |end| end + 1),
            Some(b'c') if is_hex_color(&escape[1..]) => 9,
            // An icon runs until its closing `|t` or `|a`; drop all of it.
            Some(b'T') => escape.find("|t").map_or(escape.len(), |end| end + 2),
            Some(b'A') => escape.find("|a").map_or(escape.len(), |end| end + 2),
            // Not an escape we know: keep the `|` as plain text.
            _ => {
                out.push('|');
                0
            }
        };
        rest = &escape[skip..];
    }
    out.push_str(rest);
    // Colors often wrap only part of a title, leaving stray spaces.
    out.trim().to_string()
}

/// Whether `text` starts with eight hex digits (`AARRGGBB`).
fn is_hex_color(text: &str) -> bool {
    text.len() >= 8 && text.as_bytes()[..8].iter().all(u8::is_ascii_hexdigit)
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
    fn plain_text_strips_colors() {
        assert_eq!(
            plain_text("|cff33ff99Deadly|r Boss Mods"),
            "Deadly Boss Mods"
        );
        assert_eq!(plain_text("|CFFabcdefX|R"), "|CFFabcdefX|R"); // escapes are lowercase
        assert_eq!(plain_text("|cnNORMAL_FONT_COLOR:Plater|r"), "Plater");
        assert_eq!(plain_text("|cffzz Not hex"), "|cffzz Not hex");
    }

    #[test]
    fn plain_text_strips_icons_and_keeps_pipes() {
        assert_eq!(
            plain_text("|TInterface\\Icons\\Spell:16|t WeakAuras"),
            "WeakAuras"
        );
        assert_eq!(plain_text("|A:raidframe-icon:0:0|a Grid"), "Grid");
        assert_eq!(plain_text("A || B"), "A | B");
        assert_eq!(plain_text("Broken |Tno end"), "Broken");
        assert_eq!(plain_text("Ends with |"), "Ends with |");
        assert_eq!(plain_text("Café ✓"), "Café ✓");
    }

    #[test]
    fn empty_file_has_no_metadata() {
        assert_eq!(Toc::parse(""), Toc::default());
    }
}
