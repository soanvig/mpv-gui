use adw::prelude::*;
use gtk::gio::ListStore;
use gtk::glib::WeakRef;
use gtk::{SingleSelection, gio};
use std::path::PathBuf;

use crate::playlist_sorter::PlaylistSorter;
use crate::window::Window;
use crate::{mpv::MpvCmd, playlist_item::PlaylistItem};

pub struct Playlist {
    mpv_cmd_tx: async_channel::Sender<MpvCmd>,
    playlist_sorter: PlaylistSorter,

    view: WeakRef<gtk::ListView>,
    store: ListStore,
    selection: SingleSelection,
}

impl Playlist {
    pub fn new(
        window: &Window,
        mpv_cmd_tx: async_channel::Sender<MpvCmd>,
        playlist_sorter: PlaylistSorter,
    ) -> Playlist {
        let view = window.playlist().downgrade();
        let store = gio::ListStore::new::<PlaylistItem>();
        let store_for_playlist = store.clone();

        let sort_model = gtk::SortListModel::new(Some(store), Some(playlist_sorter.sorter.clone()));

        let selection = gtk::SingleSelection::new(Some(sort_model));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);

        if let Some(view) = view.upgrade() {
            let mpv_cmd_tx = mpv_cmd_tx.clone();

            view.set_model(Some(&selection));
            view.connect_activate(move |list_view, position| {
                let Some(item) = list_view
                    .model()
                    .and_then(|model| model.item(position))
                    .and_then(|item| item.downcast::<PlaylistItem>().ok())
                else {
                    return;
                };

                item.with_path(|path| {
                    mpv_cmd_tx
                        .send_blocking(MpvCmd::LoadFile(path.to_path_buf()))
                        .unwrap();
                    mpv_cmd_tx.send_blocking(MpvCmd::Play).unwrap();
                });
            });
        }

        Playlist {
            view,
            store: store_for_playlist,
            playlist_sorter,
            mpv_cmd_tx,
            selection,
        }
    }

    pub fn load_files(&mut self, files: Vec<PathBuf>) {
        let items: Vec<PlaylistItem> = files
            .iter()
            .enumerate()
            .map(|(idx, path)| {
                let item = PlaylistItem::new(path.file_name().unwrap().to_str().unwrap(), "03:24");
                item.set_id(idx);
                item.set_path(path.clone());
                item
            })
            .collect();

        self.store.splice(0, self.store.n_items(), &items);

        // Load first file so that play button immediately works
        if let Some(first_file) = files.first() {
            self.mpv_cmd_tx
                .send_blocking(MpvCmd::LoadFile(first_file.clone()))
                .expect("Cannot load first file");
        }
    }

    pub fn search_changed(&mut self, query: &str) {
        self.playlist_sorter.changed(&self.store, query);

        if let Some(view) = self.view.upgrade() {
            let count = self.selection.n_items();
            if count > 0 {
                self.selection.set_selected(0);
                view.scroll_to(0, gtk::ListScrollFlags::FOCUS, None);
            } else {
                self.selection.set_selected(gtk::INVALID_LIST_POSITION);
            }
        }
    }
}
