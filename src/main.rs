mod mpv;
mod playback_controls;
mod playlist_item;
mod window;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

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

// @todo after closing the app with "x" it doesn't close properly: run `cargo run`, close it with "x" and see that the process doesn't finish
fn main() -> std::io::Result<glib::ExitCode> {
    gio::resources_register_include!("mpv-gui.gresource").expect("Failed to register resources.");

    let socket_path = &Path::new("/tmp/mpv-gui.sock"); // @TODO build random
    let (mpv_thread, mpv_msg_rx, mpv_cmd_tx) = crate::mpv::spawn_mpv(socket_path);

    let app = Application::builder().application_id(APP_ID).build();

    // @todo maybe solve too much cloning with: https://gemini.google.com/app/f9dfb3d7cd10e285?hl=pl (find "msg_rx_slot")
    let app_mpv_msg_rx = mpv_msg_rx.clone();
    let app_mpv_cmd_tx = mpv_cmd_tx.clone();
    app.connect_activate(move |app| build_ui(app, &app_mpv_msg_rx, &app_mpv_cmd_tx));

    let exit_code = app.run_with_args::<glib::GString>(&[]);

    let _ = mpv_cmd_tx.send_blocking(MpvCmd::Quit);
    drop(mpv_cmd_tx);
    drop(mpv_msg_rx);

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

// globaset + walkdir is much better. Glob is extremely simplistic and has rough edges
fn collect_media(root: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut builder = globset::GlobSetBuilder::new();
    for pat in ["*.mp3", "*.flac", "*.ogg", "*.m4a", "*.opus"] {
        builder.add(globset::Glob::new(pat)?);
    }
    let set = builder.build()?;

    let mut matches = Vec::new();

    let walker = walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| {
            let is_ignored = matches!(
                entry.file_name().to_str(),
                Some(".git" | "node_modules" | "target" | ".cache")
            );

            return !is_ignored;
        });

    for entry in walker {
        let entry = entry?;
        if entry.file_type().is_file() && set.is_match(entry.path()) {
            matches.push(entry.into_path());
        }
    }

    matches.sort();
    Ok(matches)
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
    pub fn order(&self, item1: &PlaylistItem, item2: &PlaylistItem) -> std::cmp::Ordering {
        use std::cmp::Ordering;

        let query = self.query.to_lowercase();

        if query == "" {
            return Ordering::Equal;
        }

        // @todo extract to reuse
        // 2. Query-Dependent Ranks: Precompute a HashMap<glib::ObjectPath / usize, u8> Before sorter.changed(...)
        // Relevance scores (exact, prefix, substring) depend on the current search query, so they can't live permanently on PlaylistItem. Instead, compute a rank map once when search_changed fires, store it inside SearchState, and let CustomSorter do an O(1) lookup:

        let title1 = item1.title().to_lowercase();
        let title2 = item2.title().to_lowercase();
        let distance1 = textdistance::str::lcsseq(&title1, &query);
        let distance2 = textdistance::str::lcsseq(&title2, &query);
        let exact1 = if title1.contains(&query) {
            Ordering::Greater
        } else {
            Ordering::Equal
        };
        let exact2 = if title2.contains(&query) {
            Ordering::Greater
        } else {
            Ordering::Equal
        };

        match exact2.cmp(&exact1) {
            Ordering::Equal => distance2.cmp(&distance1),
            v => v,
        }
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
    let file_paths = collect_media(Path::new("/home/mortimer/Music")).unwrap();

    let store = gio::ListStore::new::<PlaylistItem>();
    let store_for_search = store.clone();
    let items: Vec<PlaylistItem> = file_paths
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            let item = PlaylistItem::new(path.to_str().unwrap(), "03:24");
            item.set_id(idx);
            item.set_path(path.clone());
            item
        })
        .collect();
    store.splice(0, 0, &items);

    let search_state = Rc::new(RefCell::new(SearchState {
        query: String::new(),
        sort_scoring: HashMap::with_capacity(store.n_items() as usize), // @todo if number of items ever changes, then it might be problematic that capacity is hardcoded here
    }));

    let search_state_sort = search_state.clone();
    let sorter = gtk::CustomSorter::new(move |item1, item2| {
        let (Some(item1), Some(item2)) = (
            item1.downcast_ref::<PlaylistItem>(),
            item2.downcast_ref::<PlaylistItem>(),
        ) else {
            return gtk::Ordering::Equal;
        };

        let search_state = search_state_sort.borrow();

        let rank1 = search_state.sort_scoring.get(&item1.id()).copied().unwrap_or(usize::MAX);
        let rank2 = search_state.sort_scoring.get(&item2.id()).copied().unwrap_or(usize::MAX);
        let ord = rank1.cmp(&rank2);
        return ord.into();
    });
    let sort_model = gtk::SortListModel::new(Some(store), Some(sorter.clone()));

    let selection = gtk::SingleSelection::new(Some(sort_model));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);
    playlist.set_model(Some(&selection));

    let factory = gtk::BuilderListItemFactory::from_resource(
        None::<&gtk::BuilderScope>,
        "/net/koteya/mpv-gui/playlist_item.ui",
    );
    playlist.set_factory(Some(&factory));

    let playlist_for_search = playlist.clone();
    let selection_for_search = selection.clone();
    playlist_search.connect_search_changed(move |entry| {
        let mut search_state = search_state.borrow_mut();
        search_state.query = entry.text().trim().to_lowercase();
        rebuild_ranks(&store_for_search, &mut search_state);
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
        });
    });
}

fn rebuild_ranks(store: &gtk::gio::ListStore, search_state: &mut SearchState) {
    let query = search_state.query.to_lowercase();

    if query.is_empty() {
        search_state.sort_scoring = HashMap::with_capacity(store.n_items() as usize);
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

        search_state.sort_scoring.insert(item.id(), rank);
    }
}
