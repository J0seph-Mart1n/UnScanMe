//! Image -> HTML -> PDF converter.
//!
//! Pipeline: a document image is sent to a local vision model (via Ollama), which
//! transcribes it into an HTML document. The HTML can be reviewed / edited in the
//! app and is finally printed to PDF with headless Chromium.

use dioxus::prelude::*;

use settings::Settings;
use views::{Convert, ConvertState, Navbar, SettingsPage};

mod clipboard;
mod editor;
mod image_ops;
mod ollama;
mod page_setup;
mod pdf;
mod pdf_import;
mod settings;
mod views;

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
enum Route {
    #[layout(Navbar)]
        #[route("/")]
        Convert {},
        #[route("/settings")]
        SettingsPage {},
}

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/styling/main.css");

fn main() {
    use dioxus::desktop::{tao::window::Theme, Config, LogicalSize, WindowBuilder};

    let window = WindowBuilder::new()
        .with_title("UnScanMe")
        .with_inner_size(LogicalSize::new(1300.0, 880.0))
        .with_decorations(false)
        .with_theme(Some(Theme::Dark));

    dioxus::LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_menu(None)
                .with_background_color((5, 7, 6, 255)),
        )
        .launch(App);
}

#[component]
fn App() -> Element {
    // Settings and converter state are shared across routes through the context API.
    use_context_provider(|| Signal::new(Settings::load()));
    use_context_provider(ConvertState::new);

    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        Router::<Route> {}
    }
}
