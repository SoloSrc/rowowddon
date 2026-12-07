//! Lists the addons installed for one flavor of a WoW install.
//!
//! Every folder in `Interface/AddOns` that holds a `.toc` file named after
//! the folder is an addon. A folder can ship one `.toc` per flavor
//! (`Foo_Vanilla.toc`, `Foo_Mainline.toc`, ...); we pick the same file the
//! game client of that flavor would load.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::flavor::Flavor;
use crate::install::Install;
use crate::toc::{self, Toc};

/// An addon folder and the metadata of the `.toc` file the game loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Addon {
    /// The folder name, which is also the addon's id in game, e.g. `DBM-Core`.
    pub name: String,
    /// The `.toc` file that was read.
    pub toc_path: PathBuf,
    /// What that file says.
    pub toc: Toc,
}

impl Addon {
    /// The name to show people: the `.toc` title without color codes or
    /// icons, or the folder name when the title is missing or ends up empty.
    pub fn title(&self) -> String {
        self.toc
            .title
            .as_deref()
            .map(toc::plain_text)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| self.name.clone())
    }
}

impl Install {
    /// The addons installed for `flavor` in this install.
    pub fn addons(&self, flavor: Flavor) -> io::Result<Vec<Addon>> {
        list_addons(&self.addons_dir(flavor), flavor)
    }
}

/// Lists the addons in `addons_dir` (an `Interface/AddOns` folder) as the
/// `flavor` client sees them, sorted by name ignoring case.
///
/// A missing folder means no addons yet, so it is not an error. Folders
/// without a matching `.toc`, and `.toc` files that can't be read, are
/// skipped: one broken addon shouldn't hide all the others.
pub fn list_addons(addons_dir: &Path, flavor: Flavor) -> io::Result<Vec<Addon>> {
    let entries = match fs::read_dir(addons_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };

    let mut addons: Vec<Addon> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            // Folder names that aren't valid UTF-8 can't be WoW addons.
            let name = entry.file_name().into_string().ok()?;
            read_addon(&entry.path(), name, flavor)
        })
        .collect();
    // `sort_by_cached_key` lowercases each name once, not on every compare.
    addons.sort_by_cached_key(|addon| addon.name.to_lowercase());
    Ok(addons)
}

/// Reads the addon in `dir`, or `None` if it has no loadable `.toc`.
fn read_addon(dir: &Path, name: String, flavor: Flavor) -> Option<Addon> {
    let toc_path = toc_file(dir, &name, flavor)?;
    let bytes = fs::read(&toc_path).ok()?;
    // Some old addons aren't saved as UTF-8; replace bad bytes, don't fail.
    let toc = Toc::parse(&String::from_utf8_lossy(&bytes));
    Some(Addon {
        name,
        toc_path,
        toc,
    })
}

/// Finds the `.toc` file the `flavor` client loads for the addon `name`
/// in `dir`: `<name><suffix>.toc` for each suffix in order, then
/// `<name>.toc`. Windows ignores case in file names, so we do too.
pub fn toc_file(dir: &Path, name: &str, flavor: Flavor) -> Option<PathBuf> {
    // Read the folder once, instead of probing the disk per candidate.
    let files: Vec<(String, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file_name = entry.file_name().into_string().ok()?;
            Some((file_name.to_lowercase(), entry.path()))
        })
        .collect();

    let candidates = flavor
        .toc_suffixes()
        .iter()
        .map(|suffix| format!("{name}{suffix}.toc"))
        .chain(std::iter::once(format!("{name}.toc")));
    for candidate in candidates {
        let wanted = candidate.to_lowercase();
        if let Some((_, path)) = files.iter().find(|(file, _)| *file == wanted) {
            return Some(path.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempDir;

    /// Writes `contents` to `dir/file`, creating `dir` if needed.
    fn write(dir: &Path, file: &str, contents: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(file), contents).unwrap();
    }

    #[test]
    fn picks_the_toc_each_flavor_loads() {
        let tmp = TempDir::new("toc-pick");
        let dir = tmp.0.join("Foo");
        write(&dir, "Foo.toc", "");
        write(&dir, "Foo_Classic.toc", "");
        write(&dir, "Foo_Vanilla.toc", "");
        write(&dir, "Foo_Mainline.toc", "");

        let pick = |flavor| toc_file(&dir, "Foo", flavor).unwrap();
        assert_eq!(pick(Flavor::ClassicEra), dir.join("Foo_Vanilla.toc"));
        assert_eq!(pick(Flavor::Anniversary), dir.join("Foo_Classic.toc"));
        assert_eq!(pick(Flavor::Classic), dir.join("Foo_Classic.toc"));
        assert_eq!(pick(Flavor::Retail), dir.join("Foo_Mainline.toc"));

        write(&dir, "Foo_Standard.toc", "");
        assert_eq!(pick(Flavor::Beta), dir.join("Foo_Standard.toc"));
    }

    #[test]
    fn forever_prefers_its_own_toc_then_mainline_then_plain() {
        let tmp = TempDir::new("toc-forever");
        let dir = tmp.0.join("Foo");
        write(&dir, "Foo.toc", "");
        let pick = |flavor| toc_file(&dir, "Foo", flavor).unwrap();
        assert_eq!(pick(Flavor::Forever), dir.join("Foo.toc"));

        write(&dir, "Foo_Classic.toc", "");
        write(&dir, "Foo_Standard.toc", "");
        assert_eq!(pick(Flavor::Forever), dir.join("Foo.toc"));

        write(&dir, "Foo_Mainline.toc", "");
        assert_eq!(pick(Flavor::Forever), dir.join("Foo_Mainline.toc"));

        write(&dir, "Foo_Camelot.toc", "");
        assert_eq!(pick(Flavor::Forever), dir.join("Foo_Camelot.toc"));

        write(&dir, "Foo_Forever.toc", "");
        assert_eq!(pick(Flavor::Forever), dir.join("Foo_Forever.toc"));
    }

    #[test]
    fn falls_back_to_plain_toc_ignoring_case() {
        let tmp = TempDir::new("toc-case");
        let dir = tmp.0.join("Foo");
        write(&dir, "foo.TOC", "");
        write(&dir, "Bar.toc", "");
        assert_eq!(
            toc_file(&dir, "Foo", Flavor::Retail),
            Some(dir.join("foo.TOC"))
        );
        assert_eq!(toc_file(&dir, "Baz", Flavor::Retail), None);
        assert_eq!(toc_file(&tmp.0.join("nope"), "Foo", Flavor::Retail), None);
    }

    #[test]
    fn lists_addons_sorted_and_skips_non_addons() {
        let tmp = TempDir::new("list");
        write(
            &tmp.0.join("zed"),
            "zed.toc",
            "## Title: Zed\n## Version: 2\n",
        );
        write(
            &tmp.0.join("Alpha"),
            "Alpha_Vanilla.toc",
            "## Interface: 11507\n",
        );
        write(&tmp.0.join("Alpha"), "Alpha.toc", "## Interface: 110207\n");
        write(&tmp.0.join("NoToc"), "readme.txt", "");
        write(&tmp.0, "Stray.toc", "");

        let addons = list_addons(&tmp.0, Flavor::ClassicEra).unwrap();
        let names: Vec<&str> = addons.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "zed"]);
        assert_eq!(addons[0].toc.interfaces, [11507]);
        assert_eq!(
            addons[0].toc_path,
            tmp.0.join("Alpha").join("Alpha_Vanilla.toc")
        );
        assert_eq!(addons[1].toc.title.as_deref(), Some("Zed"));
        assert_eq!(addons[1].toc.version.as_deref(), Some("2"));
    }

    #[test]
    fn reads_toc_that_is_not_utf8() {
        let tmp = TempDir::new("latin1");
        let dir = tmp.0.join("Old");
        fs::create_dir_all(&dir).unwrap();
        // "Caf\xe9" is "Café" in Latin-1, which is invalid UTF-8.
        fs::write(dir.join("Old.toc"), b"## Title: Caf\xe9\n## Version: 1\n").unwrap();
        let addons = list_addons(&tmp.0, Flavor::Retail).unwrap();
        assert_eq!(addons[0].toc.title.as_deref(), Some("Caf\u{fffd}"));
        assert_eq!(addons[0].toc.version.as_deref(), Some("1"));
    }

    #[test]
    fn missing_addons_folder_is_empty_but_a_file_is_an_error() {
        let tmp = TempDir::new("missing-addons");
        assert!(
            list_addons(&tmp.0.join("nope"), Flavor::Retail)
                .unwrap()
                .is_empty()
        );
        write(&tmp.0, "file", "");
        assert!(list_addons(&tmp.0.join("file"), Flavor::Retail).is_err());
    }

    #[test]
    fn title_is_plain_or_falls_back_to_folder_name() {
        let addon = |title: Option<&str>| Addon {
            name: "DBM-Core".into(),
            toc_path: PathBuf::new(),
            toc: Toc {
                title: title.map(String::from),
                ..Toc::default()
            },
        };
        assert_eq!(addon(Some("|cffff0000DBM|r Core")).title(), "DBM Core");
        assert_eq!(addon(Some("|T icon.tga|t")).title(), "DBM-Core");
        assert_eq!(addon(None).title(), "DBM-Core");
    }

    #[test]
    fn install_lists_addons_per_flavor() {
        let tmp = TempDir::new("install-addons");
        let addons = |flavor: Flavor| tmp.0.join(flavor.folder_name()).join("Interface/AddOns");
        write(&addons(Flavor::Retail).join("A"), "A.toc", "");
        write(&addons(Flavor::ClassicEra).join("B"), "B.toc", "");
        let install = Install::at(&tmp.0).unwrap();

        let names = |flavor| -> Vec<String> {
            install
                .addons(flavor)
                .unwrap()
                .into_iter()
                .map(|a| a.name)
                .collect()
        };
        assert_eq!(names(Flavor::Retail), ["A"]);
        assert_eq!(names(Flavor::ClassicEra), ["B"]);
    }
}
