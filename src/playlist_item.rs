use std::path::{Path, PathBuf};

use glib::Object;
use gtk::glib;
use gtk::subclass::prelude::*;

glib::wrapper! {
    pub struct PlaylistItem(ObjectSubclass<imp::PlaylistItem>);
}

impl PlaylistItem {
    pub fn new(
        title: &str,
        duration: &str
    ) -> Self {
        Object::builder()
            .property("title", title)
            .property("duration", duration)
            .build()
    }

    pub fn set_id(&self, id: usize) {
        self.imp().id.set(id);
    }

    pub fn set_path(&self, path: PathBuf) {
        *self.imp().path.borrow_mut() = path;
    }

    pub fn id(&self) -> usize {
        self.imp().id.get()
    }

    pub fn with_path<R>(&self, f: impl FnOnce(&Path) -> R) -> R {
        let guard = self.imp().path.borrow();
        f(guard.as_path())
    }
}

mod imp {
    use gtk::glib;
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::path::PathBuf;

    #[derive(Default, glib::Properties)]
    #[properties(wrapper_type = super::PlaylistItem)]
    pub struct PlaylistItem {
        pub id: Cell<usize>,
        pub path: RefCell<PathBuf>,

        #[property(get, set)]
        pub title: RefCell<String>,
        #[property(get, set)]
        pub duration: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PlaylistItem {
        const NAME: &'static str = "PlaylistItem";
        type Type = super::PlaylistItem;
    }

    #[glib::derived_properties]
    impl ObjectImpl for PlaylistItem {}
}
