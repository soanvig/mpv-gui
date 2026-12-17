mod window;
mod playback_controls;

use adw::{prelude::*};
use adw::{Application, glib};
use gtk::gdk::Display;
use gtk::{CssProvider, gio};

use crate::window::MpvGuiWindow;

const APP_ID: &str = "net.koteya.mpv-gui";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> glib::ExitCode {
    gio::resources_register_include!("mpv-gui.gresource")
        .expect("Failed to register resources.");

    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run_with_args::<glib::GString>(&[])
}

fn load_css() {
    let provider = CssProvider::new();
    provider.load_from_resource("/net/koteya/mpv-gui/style.css");

    gtk::style_context_add_provider_for_display(
        &Display::default().expect("Cannot connect to display."),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn build_ui(app: &Application) {
    load_css();

    let window = MpvGuiWindow::new(app);
    window.present();
}
