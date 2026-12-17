mod window;
mod playback_controls;

use std::path::PathBuf;

use adw::{prelude::*};
use adw::{Application, glib};
use async_channel::Receiver;
use gtk::gdk::Display;
use gtk::{CssProvider, gio};

use crate::playback_controls::{PlaybackControlCommand, PlaybackState};
use crate::window::Window;

const APP_ID: &str = "net.koteya.mpv-gui";
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> glib::ExitCode {
    gio::resources_register_include!("mpv-gui.gresource")
        .expect("Failed to register resources.");

    spawn_socket_listener(PathBuf::from("/tmp/mpv-gui.sock")); // todo: use random name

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

    let (playback_control_sender, playback_control_receiver) = async_channel::unbounded();

    let window = Window::new(app);
    window.playback_controls().set_playback_control_sender(playback_control_sender.clone());

    connect_playback_controls(&window, playback_control_receiver.clone());

    window.present();
}

fn connect_playback_controls(window: &Window, receiver: Receiver<PlaybackControlCommand>) {
    let window = window.clone();

    window.playback_controls().set_playback_state(PlaybackState::Paused);

    glib::spawn_future_local(async move {
        while let Ok(cmd) = receiver.recv().await {
            match cmd {
                PlaybackControlCommand::TogglePlay => {
                    println!("Playing!");
                    window.playback_controls().set_playback_state(PlaybackState::Playing);
                }
            }
        }
    });
}

fn spawn_socket_listener(socket_path: PathBuf) {
    use std::os::unix::net::UnixStream;
    use std::thread;
    use std::io::BufReader;
    use std::io::BufRead;

    thread::spawn(move || {
        let stream = match UnixStream::connect(&socket_path) {
            Ok(s) => s,
            Err(err) => {
                eprintln!("Could not connect to {}: {err}", socket_path.display());
                return;
            }
        };

        println!("Connected to socket");

        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(msg) = line else {
                break;
            };

            println!("{}", msg.trim());

            // let state = match msg.trim() {
            //     "playing" => Some(PlaybackState::Playing),
            //     "paused" => Some(PlaybackState::Paused),
            //     _ => None,
            // };

            // if let Some(next_state) = state {
            //     // `send_blocking` is meant for synchronous threads sending into `async_channel`.
            //     // If the receiver is dropped (e.g. window/app closed), `Err` means exit cleanly.
            //     if state_tx.send_blocking(next_state).is_err() {
            //         break;
            //     }
            // }
        }
    });
}
