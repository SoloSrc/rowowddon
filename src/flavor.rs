//! WoW game flavors. Each flavor lives in its own folder inside a WoW
//! install (for example `World of Warcraft/_retail_`) and keeps its own
//! `Interface/AddOns` directory, so addons are managed per flavor.

/// Declares the `Flavor` enum and `Flavor::ALL` from a single list of
/// variant names, so a new flavor can never be missing from `ALL`.
macro_rules! flavors {
    ($($v:ident),* $(,)?) => {
        /// A World of Warcraft game flavor.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Flavor {
            $($v),*
        }

        impl Flavor {
            /// Every flavor, in declaration order.
            pub const ALL: [Flavor; [$(Flavor::$v),*].len()] = [$(Flavor::$v),*];
        }
    };
}

flavors!(
    Retail,
    RetailPtr,
    Beta,
    Classic,
    ClassicPtr,
    ClassicEra,
    ClassicEraPtr,
    Anniversary,
    Forever,
);

impl Flavor {
    /// Folder name of this flavor inside a WoW install directory.
    pub fn folder_name(self) -> &'static str {
        match self {
            Flavor::Retail => "_retail_",
            Flavor::RetailPtr => "_ptr_",
            Flavor::Beta => "_beta_",
            Flavor::Classic => "_classic_",
            Flavor::ClassicPtr => "_classic_ptr_",
            Flavor::ClassicEra => "_classic_era_",
            Flavor::ClassicEraPtr => "_classic_era_ptr_",
            Flavor::Anniversary => "_anniversary_",
            Flavor::Forever => "_forever_",
        }
    }

    /// Human readable name.
    pub fn display_name(self) -> &'static str {
        match self {
            Flavor::Retail => "Retail",
            Flavor::RetailPtr => "Retail PTR",
            Flavor::Beta => "Beta",
            Flavor::Classic => "Classic (progression)",
            Flavor::ClassicPtr => "Classic PTR",
            Flavor::ClassicEra => "Classic Era",
            Flavor::ClassicEraPtr => "Classic Era PTR",
            Flavor::Anniversary => "Classic Anniversary",
            Flavor::Forever => "Forever",
        }
    }

    /// Suffixes of the `.toc` files this flavor's client looks for, best
    /// first: the game type (e.g. `_Vanilla`), then its family (`_Mainline`
    /// or `_Classic`). If none exists, the client loads `<Name>.toc`.
    /// See <https://warcraft.wiki.gg/wiki/TOC_format>.
    pub fn toc_suffixes(self) -> &'static [&'static str] {
        match self {
            Flavor::Retail | Flavor::RetailPtr | Flavor::Beta => &["_Standard", "_Mainline"],
            Flavor::Classic | Flavor::ClassicPtr => &["_Mists", "_Classic"],
            Flavor::ClassicEra | Flavor::ClassicEraPtr => &["_Vanilla", "_Classic"],
            Flavor::Anniversary => &["_TBC", "_Classic"],
            // Forever's internal name is Camelot; the client reads both
            // suffixes and falls back to the Mainline family.
            Flavor::Forever => &["_Forever", "_Camelot", "_Mainline"],
        }
    }

    /// Looks up a flavor by its folder name.
    pub fn from_folder_name(name: &str) -> Option<Flavor> {
        Flavor::ALL.into_iter().find(|f| f.folder_name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_round_trip() {
        for flavor in Flavor::ALL {
            assert_eq!(Flavor::from_folder_name(flavor.folder_name()), Some(flavor));
        }
    }

    #[test]
    fn unknown_folder_is_none() {
        assert_eq!(Flavor::from_folder_name("Interface"), None);
    }

    #[test]
    fn forever_is_a_mainline_flavor() {
        assert_eq!(Flavor::from_folder_name("_forever_"), Some(Flavor::Forever));
        assert_eq!(Flavor::Forever.display_name(), "Forever");
        assert_eq!(Flavor::Forever.toc_suffixes().last(), Some(&"_Mainline"));
    }
}
