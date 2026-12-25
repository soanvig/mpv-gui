mod library;
mod mpv;
mod playback_controls;
mod playlist;
mod playlist_item;
mod playlist_sorter;
mod search;
mod window;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::mpv::{MpvCmd, MpvMsg};
use crate::playlist::Playlist;
use crate::playlist_sorter::PlaylistSorter;
use crate::search::Search;
use adw::prelude::*;
use adw::{Application, glib};
use gtk::gdk::Display;
use gtk::{CssProvider, gio};

use crate::playback_controls::{PlaybackState};
use crate::window::Window;

const APP_ID: &str = "net.koteya.mpv-gui";
const _VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> std::io::Result<glib::ExitCode> {
    let args: Vec<String> = std::env::args().collect();
    let library_path = args.get(1);

    let Some(library_path) = library_path else {
        eprintln!("No library path given. Usage: mpv-gui <path_to_music_directory>");
        std::process::exit(1);
    };
    let library_path = library_path.clone();

    gio::resources_register_include!("mpv-gui.gresource").expect("Failed to register resources.");

    let socket_path = format!("/tmp/mpv-gui.{}.sock", rand::random_range(1000..9999) as u32);
    let socket_path = &Path::new(&socket_path);
    let (mpv_thread, mpv_msg_rx, mpv_cmd_tx) = mpv::spawn_mpv(socket_path);

    let app = Application::builder().application_id(APP_ID).build();

    let app_mpv_msg_rx = mpv_msg_rx.clone();
    let app_mpv_cmd_tx = mpv_cmd_tx.clone();

    app.connect_activate(move |app| {
        let file_paths = library::collect_media(Path::new(&library_path)).unwrap();
        build_ui(app, &file_paths, &app_mpv_msg_rx, &app_mpv_cmd_tx)
    });

    let exit_code = app.run_with_args::<glib::GString>(&[]);

    let _ = mpv_cmd_tx.send_blocking(MpvCmd::Quit);
    drop(mpv_cmd_tx);
    drop(mpv_msg_rx);
    drop(app);

    match mpv_thread.join() {
        Ok(Ok(())) => {}
        Ok(Err(err)) => eprintln!("mpv worker returned error: {err}"),
        Err(panic_payload) => eprintln!("mpv worker panicked: {panic_payload:?}"),
    }

    Ok(exit_code)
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

fn build_ui(
    app: &Application,
    files: &Vec<PathBuf>,
    mpv_msg_rx: &async_channel::Receiver<MpvMsg>,
    mpv_cmd_tx: &async_channel::Sender<MpvCmd>,
) {
    load_css();

    let window = Window::new(app);
    window
        .playback_controls()
        .set_mpv_cmd_sender(mpv_cmd_tx.clone());

    connect_playback_controls(
        &window,
        mpv_msg_rx,
    );

    setup_playlist_view(files, &window, mpv_cmd_tx);

    window.present();
}

fn connect_playback_controls(
    window_ref: &Window,
    mpv_msg_rx: &async_channel::Receiver<MpvMsg>,
) {
    let mpv_msg_rx = mpv_msg_rx.clone();

    let window = window_ref.clone();
    glib::spawn_future_local(async move {
        while let Ok(msg) = mpv_msg_rx.recv().await {
            match msg {
                MpvMsg::Pause => {
                    window
                        .playback_controls()
                        .set_playback_state(PlaybackState::Paused);
                }
                MpvMsg::Play => {
                    window
                        .playback_controls()
                        .set_playback_state(PlaybackState::Playing);
                }
                MpvMsg::SpeedChanged(speed) => {
                    window
                        .playback_controls()
                        .set_speed(speed);
                },
                MpvMsg::DurationChanged(duration) => {
                    window
                        .playback_controls()
                        .set_duration(duration);
                },
                MpvMsg::TimePosChanged(time_pos) => {
                    window
                        .playback_controls()
                        .set_time_pos(time_pos);
                }
            }
        }
    });
}

fn setup_playlist_view(
    files: &Vec<PathBuf>,
    window: &Window,
    mpv_cmd_tx: &async_channel::Sender<MpvCmd>
) {
    let search = Search::new(window);
    let sorter = PlaylistSorter::new();
    let mut playlist = Playlist::new(
        window,
        mpv_cmd_tx.clone(),
        sorter.clone(),
    );

    playlist.load_files(files.clone());

    let playlist_rc = Rc::new(RefCell::new(playlist));
    search.on_search_changed(move |entry| {
        let query = entry.text().trim().to_lowercase();

        if let Ok(mut playlist) = playlist_rc.try_borrow_mut() {
            playlist.search_changed(&query);
        }
    });
}
