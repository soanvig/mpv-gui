use gtk::{SearchEntry, glib::{WeakRef, object::ObjectExt}};
use gtk::prelude::*;

use crate::window::Window;

pub struct Search {
    view: WeakRef<SearchEntry>,
}

impl Search {
    pub fn new(window: &Window) -> Search {
        let view = window.playlist_search().downgrade();
        let search = Search { view };

        search.setup_search_shortcut(window);

        search
    }

    pub fn on_search_changed<F: Fn(&SearchEntry) + 'static>(&self, f: F) {
        if let Some(view) = self.view.upgrade() {
            view.connect_search_changed(f);
        }
    }

    fn setup_search_shortcut(&self, window: &Window) {
        let trigger = gtk::ShortcutTrigger::parse_string("<Control>f").expect("valid shortcut trigger");

        let view = self.view.clone();
        let action = gtk::CallbackAction::new(move |_, _| {
            if let Some(search) = view.upgrade() {
                search.grab_focus();
                search.select_region(0, -1); // optional: highlight existing text to replace it
            }

            gtk::glib::Propagation::Stop
        });

        let shortcut = gtk::Shortcut::new(Some(trigger), Some(action));

        let controller = gtk::ShortcutController::new();
        controller.set_scope(gtk::ShortcutScope::Managed);
        controller.add_shortcut(shortcut);

        window.add_controller(controller);
    }
}
