//! Finds World of Warcraft installations on this computer and the flavors
//! present in each one.
//!
//! A WoW install is a folder (usually called `World of Warcraft`) that holds
//! one sub-folder per flavor, such as `_retail_` or `_classic_era_`. We look
//! in the places the Battle.net launcher installs to by default on each OS,
//! and keep the ones that contain at least one flavor folder.
//!
//! Path lists are built by plain functions that take the drives or the home
//! folder as arguments, so tests can point them at a temporary folder.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::flavor::Flavor;

/// Default name of the install folder created by the Battle.net launcher.
const WOW_FOLDER: &str = "World of Warcraft";

/// A World of Warcraft install folder and the flavors found inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The install folder, e.g. `C:\Program Files (x86)\World of Warcraft`.
    pub root: PathBuf,
    /// Flavors present in `root`, in `Flavor::ALL` order. Never empty.
    pub flavors: Vec<Flavor>,
}

impl Install {
    /// Reads the install at `path`. `path` may be the install folder itself
    /// or one of its flavor folders (people often pick `_retail_` by hand).
    /// Returns `None` when no flavor folder is found.
    pub fn at(path: &Path) -> Option<Install> {
        // If the user picked a flavor folder, use its parent as the root.
        let is_flavor_dir = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(Flavor::from_folder_name)
            .is_some();
        let root = match path.parent() {
            Some(parent) if is_flavor_dir => parent,
            _ => path,
        };

        let flavors = flavors_in(root);
        if flavors.is_empty() {
            return None;
        }
        Some(Install {
            root: root.to_path_buf(),
            flavors,
        })
    }

    /// Folder of `flavor` inside this install, e.g. `<root>/_retail_`.
    pub fn flavor_dir(&self, flavor: Flavor) -> PathBuf {
        self.root.join(flavor.folder_name())
    }

    /// The `Interface/AddOns` folder of `flavor` inside this install.
    pub fn addons_dir(&self, flavor: Flavor) -> PathBuf {
        self.flavor_dir(flavor).join("Interface").join("AddOns")
    }
}

/// Lists the flavors whose folder exists (as a directory) inside `root`.
pub fn flavors_in(root: &Path) -> Vec<Flavor> {
    Flavor::ALL
        .into_iter()
        .filter(|flavor| root.join(flavor.folder_name()).is_dir())
        .collect()
}

/// Checks every candidate path and returns the installs found, without
/// duplicates (two candidates can point at the same folder).
pub fn find_installs_in<I>(candidates: I) -> Vec<Install>
where
    I: IntoIterator<Item = PathBuf>,
{
    // `installs` keeps the order we found them in (stable for the UI and
    // tests); `seen` answers "did we already find this folder?" quickly.
    let mut installs = Vec::new();
    let mut seen = HashSet::new();
    for candidate in candidates {
        let Some(install) = Install::at(&candidate) else {
            continue;
        };
        // `canonicalize` resolves symlinks and `..`, so equal folders compare
        // equal even when they were spelled differently. If it fails, fall
        // back to the path as given rather than treating all failures alike.
        let key = install
            .root
            .canonicalize()
            .unwrap_or_else(|_| install.root.clone());
        // `insert` returns false when the key was already in the set.
        if seen.insert(key) {
            installs.push(install);
        }
    }
    installs
}

/// Finds WoW installs in the default locations for the current OS.
pub fn find_installs() -> Vec<Install> {
    find_installs_in(default_candidates())
}

/// Default install locations for the current OS.
pub fn default_candidates() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        // Skip A: and B:, which are floppy drives and can be slow to probe.
        let drives: Vec<PathBuf> = ('C'..='Z')
            .map(|letter| PathBuf::from(format!("{letter}:\\")))
            .filter(|drive| drive.exists())
            .collect();
        windows_candidates(&drives)
    }
    #[cfg(target_os = "macos")]
    {
        macos_candidates(std::env::home_dir().as_deref())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        match std::env::home_dir() {
            Some(home) => wine_candidates(&home),
            None => Vec::new(),
        }
    }
}

/// Install locations on each Windows drive. Battle.net uses
/// `Program Files (x86)` by default, but many people install to a game
/// folder on another disk.
pub fn windows_candidates(drives: &[PathBuf]) -> Vec<PathBuf> {
    const PARENTS: [&str; 4] = ["Program Files (x86)", "Program Files", "Games", ""];
    drives
        .iter()
        .flat_map(|drive| {
            PARENTS
                .iter()
                .map(move |parent| drive.join(parent).join(WOW_FOLDER))
        })
        .collect()
}

/// Install locations on macOS: the system and the user `Applications`.
pub fn macos_candidates(home: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = vec![Path::new("/Applications").join(WOW_FOLDER)];
    if let Some(home) = home {
        candidates.push(home.join("Applications").join(WOW_FOLDER));
    }
    candidates
}

/// Install locations on Linux, where WoW runs through Wine. Each Wine
/// "prefix" is a fake Windows drive (`drive_c`). We check the default
/// prefix, every Lutris game folder in `~/Games` and every Bottles bottle.
pub fn wine_candidates(home: &Path) -> Vec<PathBuf> {
    let mut prefixes = vec![home.join(".wine")];
    prefixes.extend(subdirs(&home.join("Games")));
    prefixes.extend(subdirs(
        &home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"),
    ));
    prefixes.extend(subdirs(&home.join(".local/share/bottles/bottles")));

    // Inside a prefix, WoW sits where it would on a Windows `C:` drive.
    let drive_c: Vec<PathBuf> = prefixes
        .iter()
        .map(|prefix| prefix.join("drive_c"))
        .collect();
    windows_candidates(&drive_c)
}

/// The sub-folders of `dir`, or nothing if it can't be read.
fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A fresh, empty temporary folder that is deleted when dropped.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path =
                std::env::temp_dir().join(format!("rowowddon-test-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Creates a fake install at `root` with the given flavor folders.
    fn fake_install(root: &Path, flavors: &[Flavor]) {
        for flavor in flavors {
            fs::create_dir_all(root.join(flavor.folder_name())).unwrap();
        }
    }

    #[test]
    fn finds_flavors_in_declaration_order() {
        let tmp = TempDir::new("order");
        fake_install(&tmp.0, &[Flavor::ClassicEra, Flavor::Retail]);
        fs::create_dir(tmp.0.join("Data")).unwrap();
        assert_eq!(flavors_in(&tmp.0), vec![Flavor::Retail, Flavor::ClassicEra]);
    }

    #[test]
    fn flavor_file_is_not_a_flavor() {
        let tmp = TempDir::new("file");
        fs::write(tmp.0.join("_retail_"), "").unwrap();
        assert!(flavors_in(&tmp.0).is_empty());
        assert_eq!(Install::at(&tmp.0), None);
    }

    #[test]
    fn install_at_root_or_flavor_folder() {
        let tmp = TempDir::new("at");
        fake_install(&tmp.0, &[Flavor::Retail, Flavor::Anniversary]);
        let expected = Install {
            root: tmp.0.clone(),
            flavors: vec![Flavor::Retail, Flavor::Anniversary],
        };
        assert_eq!(Install::at(&tmp.0), Some(expected.clone()));
        assert_eq!(Install::at(&tmp.0.join("_retail_")), Some(expected));
    }

    #[test]
    fn missing_folder_is_not_an_install() {
        let tmp = TempDir::new("missing");
        assert_eq!(Install::at(&tmp.0.join("nope")), None);
    }

    #[test]
    fn addons_dir_is_inside_flavor() {
        let install = Install {
            root: PathBuf::from("wow"),
            flavors: vec![Flavor::Retail],
        };
        assert_eq!(
            install.addons_dir(Flavor::Retail),
            Path::new("wow")
                .join("_retail_")
                .join("Interface")
                .join("AddOns")
        );
    }

    #[test]
    fn find_installs_skips_empty_and_duplicates() {
        let tmp = TempDir::new("find");
        let a = tmp.0.join("a").join(WOW_FOLDER);
        let b = tmp.0.join("b").join(WOW_FOLDER);
        fake_install(&a, &[Flavor::Retail]);
        fake_install(&b, &[Flavor::Classic]);
        fs::create_dir_all(tmp.0.join("empty")).unwrap();

        let installs = find_installs_in([
            a.clone(),
            tmp.0.join("empty"),
            a.join("_retail_"), // same install, picked by its flavor folder
            b.clone(),
        ]);
        let roots: Vec<_> = installs.iter().map(|i| i.root.clone()).collect();
        assert_eq!(roots, vec![a, b]);
    }

    #[test]
    fn windows_candidates_cover_each_drive() {
        let drives = [PathBuf::from("C:"), PathBuf::from("D:")];
        let candidates = windows_candidates(&drives);
        assert_eq!(candidates.len(), 8);
        assert!(candidates.contains(&Path::new("C:").join("Program Files (x86)").join(WOW_FOLDER)));
        assert!(candidates.contains(&Path::new("D:").join("Games").join(WOW_FOLDER)));
        assert!(candidates.contains(&Path::new("D:").join(WOW_FOLDER)));
    }

    #[test]
    fn macos_candidates_include_user_applications() {
        let home = Path::new("/Users/me");
        assert_eq!(
            macos_candidates(Some(home)),
            vec![
                Path::new("/Applications").join(WOW_FOLDER),
                home.join("Applications").join(WOW_FOLDER),
            ]
        );
        assert_eq!(macos_candidates(None).len(), 1);
    }

    #[test]
    fn wine_finds_lutris_and_default_prefixes() {
        let home = TempDir::new("wine");
        let lutris = home
            .0
            .join("Games/battlenet/drive_c/Program Files (x86)")
            .join(WOW_FOLDER);
        let wine = home.0.join(".wine/drive_c/Program Files").join(WOW_FOLDER);
        fake_install(&lutris, &[Flavor::Retail]);
        fake_install(&wine, &[Flavor::ClassicEra]);

        let candidates = wine_candidates(&home.0);
        assert!(candidates.contains(&lutris));
        assert!(candidates.contains(&wine));

        let roots: Vec<_> = find_installs_in(candidates)
            .into_iter()
            .map(|i| i.root)
            .collect();
        assert_eq!(roots.len(), 2);
        assert!(roots.contains(&lutris) && roots.contains(&wine));
    }

    #[test]
    fn wine_with_no_prefixes_finds_nothing() {
        let home = TempDir::new("nowine");
        assert!(find_installs_in(wine_candidates(&home.0)).is_empty());
    }

    #[test]
    fn default_search_does_not_panic() {
        // The CI machines have no WoW; this only checks the OS branch runs.
        let _ = find_installs();
    }
}
