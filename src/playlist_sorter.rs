use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::playlist_item::PlaylistItem;
use adw::prelude::*;
use gtk::CustomSorter;

#[derive(Clone)]
pub struct PlaylistSorter {
    pub sorter: CustomSorter,
    scoring: Rc<RefCell<HashMap<usize, usize>>>,
}

impl PlaylistSorter {
    pub fn new() -> PlaylistSorter {
        let scoring = Rc::new(RefCell::new(HashMap::new()));
        let scoring_for_sorter = scoring.clone();
        let sorter = CustomSorter::new(move |item1, item2| {
            let (Some(item1), Some(item2), Ok(scoring)) = (
                item1.downcast_ref::<PlaylistItem>(),
                item2.downcast_ref::<PlaylistItem>(),
                scoring_for_sorter.try_borrow()
            ) else {
                return gtk::Ordering::Equal;
            };

            let rank1 = scoring.get(&item1.id()).copied().unwrap_or(usize::MAX);
            let rank2 = scoring.get(&item2.id()).copied().unwrap_or(usize::MAX);
            rank1.cmp(&rank2).into()
        });

        PlaylistSorter {
            sorter,
            scoring,
        }
    }

    pub fn changed(&mut self, store: &gtk::gio::ListStore, query: &str) {
        self.rebuild_ranks(store, query);
        self.sorter.changed(gtk::SorterChange::Different);
    }

    fn rebuild_ranks(&mut self, store: &gtk::gio::ListStore, query: &str) {
        let query = query.trim().to_lowercase();
        let mut next_scoring = HashMap::with_capacity(store.n_items() as usize);

        if !query.is_empty() {
            for i in 0..store.n_items() {
                let Some(obj) = store.item(i) else {
                    continue;
                };
                let Some(item) = obj.downcast_ref::<PlaylistItem>() else {
                    continue;
                };

                let title = item.title().to_lowercase();
                let distance = textdistance::str::lcsseq(&title, &query);
                // @todo this ranking is stupid but works
                let rank = if title.contains(&query) { 0 } else { 9999 } + distance;

                next_scoring.insert(item.id(), rank);
            }
        }

        // Replace the map and drop the borrow guard BEFORE triggering sorter.changed().
        *self.scoring.borrow_mut() = next_scoring;
    }
}
