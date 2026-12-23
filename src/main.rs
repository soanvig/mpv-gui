mod library;
mod mpv;
mod playback_controls;
mod playlist;
mod playlist_item;
mod playlist_sorter;
mod search;
mod window;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use crate::mpv::{MpvCmd, MpvMsg};
use crate::playlist::Playlist;
use crate::playlist_sorter::PlaylistSorter;
use crate::search::Search;
use adw::prelude::*;
use adw::{Application, glib};
use async_channel::Receiver;
use gtk::gdk::Display;
use gtk::{CssProvider, gio};

use crate::playback_controls::{PlaybackControlCommand, PlaybackState};
use crate::window::Window;

const APP_ID: &str = "net.koteya.mpv-gui";
const _VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> std::io::Result<glib::ExitCode> {
    gio::resources_register_include!("mpv-gui.gresource").expect("Failed to register resources.");

    let socket_path = &Path::new("/tmp/mpv-gui.sock"); // @TODO build random
    let (mpv_thread, mpv_msg_rx, mpv_cmd_tx) = mpv::spawn_mpv(socket_path);

    let app = Application::builder().application_id(APP_ID).build();

    // @todo maybe solve too much cloning with: https://gemini.google.com/app/f9dfb3d7cd10e285?hl=pl (find "msg_rx_slot")
    let app_mpv_msg_rx = mpv_msg_rx.clone();
    let app_mpv_cmd_tx = mpv_cmd_tx.clone();
    app.connect_activate(move |app| build_ui(app, &app_mpv_msg_rx, &app_mpv_cmd_tx));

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
    mpv_msg_rx: &async_channel::Receiver<MpvMsg>,
    mpv_cmd_tx: &async_channel::Sender<MpvCmd>,
) {
    load_css();

    let (playback_control_sender, playback_control_receiver) = async_channel::unbounded();

    let window = Window::new(app);
    window
        .playback_controls()
        .set_playback_control_sender(playback_control_sender.clone());

    connect_playback_controls(
        &window,
        playback_control_receiver.clone(),
        mpv_msg_rx,
        mpv_cmd_tx,
    );

    setup_playlist_view(&window, mpv_cmd_tx);

    window.present();
}

fn connect_playback_controls(
    window_ref: &Window,
    playback_controls_channel: Receiver<PlaybackControlCommand>,
    mpv_msg_rx: &async_channel::Receiver<MpvMsg>,
    mpv_cmd_tx: &async_channel::Sender<MpvCmd>,
) {
    let mpv_msg_rx = mpv_msg_rx.clone();
    let mpv_cmd_tx = mpv_cmd_tx.clone();

    glib::spawn_future_local(async move {
        while let Ok(cmd) = playback_controls_channel.recv().await {
            match cmd {
                PlaybackControlCommand::TogglePlay => {
                    mpv_cmd_tx
                        .send_blocking(MpvCmd::TogglePause)
                        .expect("Failed to send TogglePause command");
                }
            }
        }
    });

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
            }
        }
    });
}

fn setup_playlist_view(window: &Window, mpv_cmd_tx: &async_channel::Sender<MpvCmd>) {
    let file_paths = library::collect_media(Path::new("/home/mortimer/Music")).unwrap();

    let search = Search::new(window);
    let sorter = PlaylistSorter::new();
    let mut playlist = Playlist::new(
        window,
        mpv_cmd_tx.clone(),
        sorter.clone(),
    );

    playlist.load_files(file_paths);

    let playlist_rc = Rc::new(RefCell::new(playlist));
    search.on_search_changed(move |entry| {
        let query = entry.text().trim().to_lowercase();

        if let Ok(mut playlist) = playlist_rc.try_borrow_mut() {
            playlist.search_changed(&query);
        }
    });
}
