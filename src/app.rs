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
}

/// Everything that can happen in the app.
#[derive(Debug, Clone)]
pub enum Message {
    /// The background search for WoW installs finished.
    InstallsFound(Vec<Install>),
    /// The user picked a flavor of the install at this index.
    FlavorSelected(usize, Flavor),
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
                self.selected = installs
                    .first()
                    .and_then(|install| install.flavors.first())
                    .map(|&flavor| (0, flavor));
                self.installs = Some(installs);
            }
            Message::FlavorSelected(index, flavor) => {
                self.selected = Some((index, flavor));
            }
        }
        Task::none()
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

    /// The right-hand side: details of the selected flavor.
    fn main_panel(&self) -> Element<'_, Message> {
        let heading = match self.selected {
            Some((_, flavor)) => flavor.display_name(),
            None => "Pick a flavor",
        };
        container(text(heading).size(24)).width(Length::Fill).into()
    }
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
    use iced_test::simulator;
    use std::path::PathBuf;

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
    fn view_does_not_emit_messages_on_its_own() {
        let app = app_with(vec![install("wow", &[Flavor::Retail])]);
        let ui = simulator(app.view());
        assert_eq!(ui.into_messages().count(), 0);
    }
}
