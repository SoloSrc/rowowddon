//! The graphical user interface, built with [iced](https://iced.rs).
//!
//! iced follows the Elm architecture: the app is a piece of state ([`App`]),
//! a list of things that can happen ([`Message`]), an [`App::update`]
//! function that changes the state in response to a message, and an
//! [`App::view`] function that turns the state into widgets. iced only
//! redraws when a message arrives, so the app uses no CPU while idle.

use iced::widget::{column, container, text};
use iced::{Element, Length, Size};

/// Initial size of the main window, in logical pixels.
pub const WINDOW_SIZE: Size = Size::new(800.0, 600.0);

/// The application state. Empty for now: the window only shows a greeting.
#[derive(Debug, Default)]
pub struct App;

/// Everything that can happen in the app. Nothing can happen yet, so the
/// enum has no variants; new interactions will add variants here.
#[derive(Debug, Clone)]
pub enum Message {}

impl App {
    /// Text shown in the window's title bar.
    pub fn title(&self) -> String {
        format!("Rowowddon {}", env!("CARGO_PKG_VERSION"))
    }

    /// Applies a message to the state.
    pub fn update(&mut self, message: Message) {
        // `Message` has no variants, so this match is empty and the
        // compiler proves this function can never be called.
        match message {}
    }

    /// Builds the widgets shown in the window.
    pub fn view(&self) -> Element<'_, Message> {
        let content = column![
            text("Rowowddon").size(32),
            text("A lightweight World of Warcraft addon manager."),
        ]
        .spacing(8);

        container(content).center(Length::Fill).padding(16).into()
    }
}

/// Opens the main window and runs the event loop until it closes.
pub fn run() -> iced::Result {
    iced::application(App::default, App::update, App::view)
        .title(App::title)
        .window_size(WINDOW_SIZE)
        .run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_test::simulator;

    #[test]
    fn title_has_name_and_version() {
        let title = App.title();
        assert!(title.starts_with("Rowowddon "));
        assert!(title.ends_with(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn view_shows_name_and_tagline() {
        let app = App;
        let mut ui = simulator(app.view());

        assert!(ui.find("Rowowddon").is_ok());
        assert!(
            ui.find("A lightweight World of Warcraft addon manager.")
                .is_ok()
        );
    }

    #[test]
    fn view_does_not_show_missing_text() {
        // Guards the test above: `find` must fail for text that isn't there.
        let app = App;
        let mut ui = simulator(app.view());

        assert!(ui.find("Not in the window").is_err());
    }

    #[test]
    fn view_does_not_emit_messages_on_its_own() {
        let app = App;
        let ui = simulator(app.view());

        assert_eq!(ui.into_messages().count(), 0);
    }
}
