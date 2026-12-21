mod mpv;
mod playback_controls;
mod playlist_item;
mod window;
mod library;

use std::collections::HashMap;
use std::path::{Path};

use crate::mpv::{MpvCmd, MpvMsg};
use crate::playlist_item::PlaylistItem;
use adw::prelude::*;
use adw::{Application, glib};
use async_channel::Receiver;
use gtk::gdk::Display;
use gtk::{CssProvider, gio};

use crate::playback_controls::{PlaybackControlCommand, PlaybackState};
use crate::window::Window;

const APP_ID: &str = "net.koteya.mpv-gui";
const VERSION: &str = env!("CARGO_PKG_VERSION");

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

    setup_playlist_view(window.playlist(), window.playlist_search(), mpv_cmd_tx);
    setup_search_shortcut(&window, window.playlist_search());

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

struct SearchState {
    query: String,
    sort_scoring: HashMap<usize, usize>
}

impl SearchState {
    fn new() -> SearchState {
        SearchState {
            query: String::new(),
            sort_scoring: HashMap::new(),
        }
    }

    fn rebuild_ranks(&mut self, store: &gtk::gio::ListStore) {
        let query = self.query.to_lowercase();

        if query.is_empty() {
            self.sort_scoring = HashMap::with_capacity(store.n_items() as usize);
            return;
        }

        for i in 0..store.n_items() {
            let Some(obj) = store.item(i) else { continue; };
            let Some(item) = obj.downcast_ref::<PlaylistItem>() else { continue; };

            let title = item.title().to_lowercase();
            let distance = textdistance::str::lcsseq(&title, &query);

            // @todo this rank is weirdly calculated :P
            let rank = if title.contains(&query) {
                0
            } else {
                9999
            } + distance;

            self.sort_scoring.insert(item.id(), rank);
        }
    }

    fn compare_ranks(&self, id1: usize, id2: usize) -> std::cmp::Ordering {
        let rank1 = self.sort_scoring.get(&id1).copied().unwrap_or(usize::MAX);
        let rank2 = self.sort_scoring.get(&id2).copied().unwrap_or(usize::MAX);
         rank1.cmp(&rank2)
    }
}

fn setup_search_shortcut(window: &Window, search_entry: &gtk::SearchEntry) {
    let trigger = gtk::ShortcutTrigger::parse_string("<Control>f").expect("valid shortcut trigger");

    let search_for_focus = search_entry.clone();
    let action = gtk::CallbackAction::new(move |_, _| {
        search_for_focus.grab_focus();
        search_for_focus.select_region(0, -1); // optional: highlight existing text to replace it
        glib::Propagation::Stop
    });

    let shortcut = gtk::Shortcut::new(Some(trigger), Some(action));

    let controller = gtk::ShortcutController::new();
    controller.set_scope(gtk::ShortcutScope::Managed);
    controller.add_shortcut(shortcut);

    window.add_controller(controller);
}

// @todo clean unwrap
fn setup_playlist_view(
    playlist: &gtk::ListView,
    playlist_search: &gtk::SearchEntry,
    mpv_cmd_tx: &async_channel::Sender<MpvCmd>
) {
    use std::cell::RefCell;
    use std::rc::Rc;

    let mpv_cmd_tx = mpv_cmd_tx.clone();
    let file_paths = library::collect_media(Path::new("/home/mortimer/Music")).unwrap();

    // Load first file so that play button immediately works
    if let Some(first_file) = file_paths.first() {
        mpv_cmd_tx.send_blocking(MpvCmd::LoadFile(first_file.clone())).expect("Cannot load first file");
    }

    let store = gio::ListStore::new::<PlaylistItem>();
    let store_for_search = store.clone();
    let items: Vec<PlaylistItem> = file_paths
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            let item = PlaylistItem::new(path.file_name().unwrap().to_str().unwrap(), "03:24");
            item.set_id(idx);
            item.set_path(path.clone());
            item
        })
        .collect();
    store.splice(0, 0, &items);

    let search_state = Rc::new(RefCell::new(SearchState::new()));

    let search_state_sort = search_state.clone();
    let sorter = gtk::CustomSorter::new(move |item1, item2| {
        let (Some(item1), Some(item2)) = (
            item1.downcast_ref::<PlaylistItem>(),
            item2.downcast_ref::<PlaylistItem>(),
        ) else {
            return gtk::Ordering::Equal;
        };

        search_state_sort.borrow().compare_ranks(item1.id(), item2.id()).into()
    });
    let sort_model = gtk::SortListModel::new(Some(store), Some(sorter.clone()));

    let selection = gtk::SingleSelection::new(Some(sort_model));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);
    playlist.set_model(Some(&selection));

    let playlist_for_search = playlist.clone();
    let selection_for_search = selection.clone();
    playlist_search.connect_search_changed(move |entry| {
        let mut search_state = search_state.borrow_mut();
        search_state.query = entry.text().trim().to_lowercase();
        search_state.rebuild_ranks(&store_for_search);
        drop(search_state); // need to drop, because sorter.changed triggers synchronous update while search_state is still alive in the closure

        sorter.changed(gtk::SorterChange::Different);
        playlist_for_search.scroll_to(0, gtk::ListScrollFlags::NONE, None);

        let count = selection_for_search.n_items();
        if count > 0 {
            selection_for_search.set_selected(0);
            playlist_for_search.scroll_to(0, gtk::ListScrollFlags::FOCUS, None);
        } else {
            selection_for_search.set_selected(gtk::INVALID_LIST_POSITION);
        }
    });

    playlist.connect_activate(move |list_view, position| {
        let Some(item) = list_view
            .model()
            .and_then(|model| model.item(position))
            .and_then(|item| item.downcast::<PlaylistItem>().ok())
        else {
            return;
        };

        item.with_path(|path| {
            mpv_cmd_tx.send_blocking(MpvCmd::LoadFile(path.to_path_buf())).unwrap();
            mpv_cmd_tx.send_blocking(MpvCmd::Play).unwrap();
        });
    });
}
