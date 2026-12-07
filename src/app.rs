//! The graphical user interface, built with [iced](https://iced.rs).
//!
//! iced follows the Elm architecture: the app is a piece of state ([`App`]),
//! a list of things that can happen ([`Message`]), an [`App::update`]
//! function that changes the state in response to a message, and an
//! [`App::view`] function that turns the state into widgets. iced only
//! redraws when a message arrives, so the app uses no CPU while idle.
//!
//! Slow work, like searching the disks for WoW, runs in a [`Task`]: iced
//! runs it on a background thread and sends its result back as a message,
//! so the window never freezes.

use iced::widget::{Column, button, column, container, row, scrollable, text};
use iced::{Element, Length, Size, Task};

use crate::addon::{self, Addon};
use crate::flavor::Flavor;
use crate::install::{self, Install};

/// Initial size of the main window, in logical pixels.
pub const WINDOW_SIZE: Size = Size::new(800.0, 600.0);

/// The application state.
#[derive(Debug, Default)]
pub struct App {
    /// The WoW installs found, or `None` while we are still looking.
    installs: Option<Vec<Install>>,
    /// The flavor the user is looking at, as an index into `installs` and
    /// one of that install's flavors.
    selected: Option<(usize, Flavor)>,
    /// The addons of the selected flavor.
    addons: Addons,
}

/// Where we are in reading the selected flavor's addons.
#[derive(Debug, Default)]
enum Addons {
    /// No flavor is selected.
    #[default]
    None,
    /// Reading the `AddOns` folder in the background.
    Loading,
    /// Read, sorted by folder name.
    Loaded(Vec<Addon>),
    /// The folder exists but couldn't be read.
    Failed(String),
}

/// Everything that can happen in the app.
#[derive(Debug, Clone)]
pub enum Message {
    /// The background search for WoW installs finished.
    InstallsFound(Vec<Install>),
    /// The user picked a flavor of the install at this index.
    FlavorSelected(usize, Flavor),
    /// The addons of this install and flavor were read. Errors are turned
    /// into text because messages must be `Clone` and `io::Error` isn't.
    AddonsLoaded(usize, Flavor, Result<Vec<Addon>, String>),
}

impl App {
    /// Creates the app and starts searching for WoW installs. The search
    /// runs in the background; its result arrives as
    /// [`Message::InstallsFound`].
    pub fn new() -> (App, Task<Message>) {
        // `Task::perform` runs the future on iced's thread pool and wraps
        // its output in a message. `find_installs` only touches the disk,
        // so running it off the UI thread keeps the window responsive.
        let search = Task::perform(async { install::find_installs() }, Message::InstallsFound);
        (App::default(), search)
    }

    /// Text shown in the window's title bar.
    pub fn title(&self) -> String {
        format!("Rowowddon {}", env!("CARGO_PKG_VERSION"))
    }

    /// Applies a message to the state. It may return a [`Task`] for more
    /// background work; `Task::none()` means there is nothing else to do.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::InstallsFound(installs) => {
                // Select the first flavor found, so the user sees something
                // useful right away instead of an empty page.
                let first = installs.first().and_then(|install| install.flavors.first());
                let first = first.copied();
                self.installs = Some(installs);
                if let Some(flavor) = first {
                    return self.select(0, flavor);
                }
            }
            Message::FlavorSelected(index, flavor) => return self.select(index, flavor),
            Message::AddonsLoaded(index, flavor, result) => {
                // The user may have picked another flavor while this one was
                // loading; a late answer for the old one must not replace it.
                if self.selected == Some((index, flavor)) {
                    self.addons = match result {
                        Ok(addons) => Addons::Loaded(addons),
                        Err(error) => Addons::Failed(error),
                    };
                }
            }
        }
        Task::none()
    }

    /// Selects a flavor and starts reading its addons in the background.
    fn select(&mut self, index: usize, flavor: Flavor) -> Task<Message> {
        let Some(install) = self.installs.as_ref().and_then(|all| all.get(index)) else {
            return Task::none();
        };
        let dir = install.addons_dir(flavor);
        self.selected = Some((index, flavor));
        self.addons = Addons::Loading;
        // `async move` takes ownership of `dir`, so the future doesn't
        // borrow `self`, which iced needs back to keep running the app.
        Task::perform(async move { load_addons(&dir, flavor) }, move |result| {
            Message::AddonsLoaded(index, flavor, result)
        })
    }

    /// Builds the widgets shown in the window.
    pub fn view(&self) -> Element<'_, Message> {
        let content: Element<'_, Message> = match &self.installs {
            None => text("Looking for World of Warcraft…").into(),
            Some(installs) if installs.is_empty() => {
                text("No World of Warcraft install found.").into()
            }
            Some(installs) => {
                return row![self.sidebar(installs), self.main_panel()]
                    .spacing(16)
                    .padding(16)
                    .into();
            }
        };
        container(content).center(Length::Fill).padding(16).into()
    }

    /// The list of installs, with one button per flavor.
    fn sidebar<'a>(&self, installs: &'a [Install]) -> Element<'a, Message> {
        // `Column::with_children` takes any iterator of widgets, which
        // suits lists whose length is only known at run time.
        let groups = installs.iter().enumerate().map(|(index, install)| {
            let flavors = install.flavors.iter().map(|&flavor| {
                let style = if self.selected == Some((index, flavor)) {
                    button::primary
                } else {
                    button::text
                };
                button(text(flavor.display_name()))
                    .on_press(Message::FlavorSelected(index, flavor))
                    .style(style)
                    .width(Length::Fill)
                    .into()
            });
            column![
                text(install.root.display().to_string()).size(12),
                Column::with_children(flavors).spacing(2),
            ]
            .spacing(4)
            .into()
        });
        scrollable(Column::with_children(groups).spacing(16).width(220)).into()
    }

    /// The right-hand side: the selected flavor and its addons.
    fn main_panel(&self) -> Element<'_, Message> {
        let heading = match self.selected {
            Some((_, flavor)) => flavor.display_name(),
            None => "Pick a flavor",
        };
        let body: Element<'_, Message> = match &self.addons {
            Addons::None => column![].into(),
            Addons::Loading => text("Loading addons…").into(),
            Addons::Failed(error) => text(format!("Could not read the addons: {error}")).into(),
            Addons::Loaded(addons) if addons.is_empty() => text("No addons installed.").into(),
            Addons::Loaded(addons) => addon_list(addons),
        };
        column![text(heading).size(24), body]
            .spacing(12)
            .width(Length::Fill)
            .into()
    }
}

/// A count, then one row per addon with its title and version.
fn addon_list(addons: &[Addon]) -> Element<'_, Message> {
    let count = match addons.len() {
        1 => "1 addon".to_string(),
        n => format!("{n} addons"),
    };
    let rows = addons.iter().map(|addon| {
        let version = addon.toc.version.as_deref().unwrap_or("");
        row![
            text(addon.title()).width(Length::Fill),
            text(version).width(160),
        ]
        .spacing(8)
        .into()
    });
    column![
        text(count).size(12),
        scrollable(Column::with_children(rows).spacing(6)),
    ]
    .spacing(8)
    .into()
}

/// Reads the addons in `dir` for `flavor`, with the error as text.
fn load_addons(dir: &std::path::Path, flavor: Flavor) -> Result<Vec<Addon>, String> {
    addon::list_addons(dir, flavor).map_err(|error| error.to_string())
}

/// Opens the main window and runs the event loop until it closes.
pub fn run() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title(App::title)
        .window_size(WINDOW_SIZE)
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::TempDir;
    use crate::toc::Toc;
    use iced_test::simulator;
    use std::path::PathBuf;

    fn addon(name: &str, title: Option<&str>, version: Option<&str>) -> Addon {
        Addon {
            name: name.into(),
            toc_path: PathBuf::new(),
            toc: Toc {
                title: title.map(String::from),
                version: version.map(String::from),
                ..Toc::default()
            },
        }
    }

    /// An app that has finished looking and found these installs.
    fn app_with(installs: Vec<Install>) -> App {
        let mut app = App::default();
        let _ = app.update(Message::InstallsFound(installs));
        app
    }

    fn install(root: &str, flavors: &[Flavor]) -> Install {
        Install {
            root: PathBuf::from(root),
            flavors: flavors.to_vec(),
        }
    }

    #[test]
    fn title_has_name_and_version() {
        let title = App::default().title();
        assert!(title.starts_with("Rowowddon "));
        assert!(title.ends_with(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn shows_searching_until_installs_arrive() {
        let app = App::default();
        let mut ui = simulator(app.view());
        assert!(ui.find("Looking for World of Warcraft…").is_ok());
        assert!(ui.find("Retail").is_err());
    }

    #[test]
    fn says_so_when_no_install_is_found() {
        let app = app_with(Vec::new());
        let mut ui = simulator(app.view());
        assert!(ui.find("No World of Warcraft install found.").is_ok());
        assert_eq!(app.selected, None);
    }

    #[test]
    fn lists_every_install_and_flavor() {
        let app = app_with(vec![
            install("wow-a", &[Flavor::Retail, Flavor::ClassicEra]),
            install("wow-b", &[Flavor::Anniversary]),
        ]);
        let mut ui = simulator(app.view());
        for label in ["wow-a", "wow-b", "Classic Era", "Classic Anniversary"] {
            assert!(ui.find(label).is_ok(), "missing {label}");
        }
        // The panel heading also says "Retail", so it appears twice.
        assert!(ui.find("Retail").is_ok());
    }

    #[test]
    fn selects_the_first_flavor_found() {
        let app = app_with(vec![install("wow", &[Flavor::ClassicEra, Flavor::Beta])]);
        assert_eq!(app.selected, Some((0, Flavor::ClassicEra)));
    }

    #[test]
    fn clicking_a_flavor_selects_it() {
        let mut app = app_with(vec![
            install("wow-a", &[Flavor::Retail]),
            install("wow-b", &[Flavor::ClassicEra]),
        ]);
        let mut ui = simulator(app.view());
        assert!(ui.click("Classic Era").is_ok());

        // The simulator only records messages; feed them back to `update`
        // the way the iced runtime would.
        for message in ui.into_messages() {
            let _ = app.update(message);
        }
        assert_eq!(app.selected, Some((1, Flavor::ClassicEra)));
    }

    #[test]
    fn selecting_a_flavor_shows_loading() {
        let app = app_with(vec![install("wow", &[Flavor::Retail])]);
        assert!(matches!(app.addons, Addons::Loading));
        let mut ui = simulator(app.view());
        assert!(ui.find("Loading addons…").is_ok());
    }

    #[test]
    fn shows_titles_without_colors_and_versions() {
        let mut app = app_with(vec![install("wow", &[Flavor::Retail])]);
        let addons = vec![
            addon(
                "DBM-Core",
                Some("|cffff7d0aDeadly Boss Mods|r"),
                Some("11.2.5"),
            ),
            addon("NoTitle", None, None),
        ];
        let _ = app.update(Message::AddonsLoaded(0, Flavor::Retail, Ok(addons)));

        let mut ui = simulator(app.view());
        for label in ["2 addons", "Deadly Boss Mods", "11.2.5", "NoTitle"] {
            assert!(ui.find(label).is_ok(), "missing {label}");
        }
        assert!(ui.find("|cffff7d0aDeadly Boss Mods|r").is_err());
    }

    #[test]
    fn empty_and_failed_loads_say_so() {
        let mut app = app_with(vec![install("wow", &[Flavor::Retail])]);
        let _ = app.update(Message::AddonsLoaded(0, Flavor::Retail, Ok(Vec::new())));
        assert!(simulator(app.view()).find("No addons installed.").is_ok());

        let _ = app.update(Message::FlavorSelected(0, Flavor::Retail));
        let _ = app.update(Message::AddonsLoaded(
            0,
            Flavor::Retail,
            Err("denied".into()),
        ));
        let mut ui = simulator(app.view());
        assert!(ui.find("Could not read the addons: denied").is_ok());
    }

    #[test]
    fn ignores_addons_of_a_flavor_no_longer_selected() {
        let mut app = app_with(vec![install("wow", &[Flavor::Retail, Flavor::ClassicEra])]);
        let _ = app.update(Message::FlavorSelected(0, Flavor::ClassicEra));
        let late = vec![addon("Old", None, None)];
        let _ = app.update(Message::AddonsLoaded(0, Flavor::Retail, Ok(late)));
        assert!(matches!(app.addons, Addons::Loading));
    }

    #[test]
    fn selecting_an_unknown_install_does_nothing() {
        let mut app = app_with(vec![install("wow", &[Flavor::Retail])]);
        let _ = app.update(Message::FlavorSelected(5, Flavor::Retail));
        assert_eq!(app.selected, Some((0, Flavor::Retail)));
    }

    #[test]
    fn load_addons_reads_the_folder() {
        let tmp = TempDir::new("app-load");
        std::fs::create_dir_all(tmp.0.join("Foo")).unwrap();
        std::fs::write(tmp.0.join("Foo/Foo.toc"), "## Title: Foo\n").unwrap();
        let addons = load_addons(&tmp.0, Flavor::Retail).unwrap();
        assert_eq!(addons[0].title(), "Foo");

        std::fs::write(tmp.0.join("file"), "").unwrap();
        assert!(load_addons(&tmp.0.join("file"), Flavor::Retail).is_err());
    }

    #[test]
    fn view_does_not_emit_messages_on_its_own() {
        let app = app_with(vec![install("wow", &[Flavor::Retail])]);
        let ui = simulator(app.view());
        assert_eq!(ui.into_messages().count(), 0);
    }
}
