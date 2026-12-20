use adw::Application;
use gtk::subclass::prelude::*;
use gtk::{gio, glib};

use crate::playback_controls::PlaybackControls;

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl Window {
    pub fn new(app: &Application) -> Self {
        glib::Object::builder().property("application", app).build()
    }

    pub fn playback_controls(&self) -> &TemplateChild<PlaybackControls> {
        &self.imp().playback_controls
    }

    pub fn playlist(&self) -> &TemplateChild<gtk::ListView> {
        &self.imp().playlist
    }

    pub fn playlist_search(&self) -> &TemplateChild<gtk::SearchEntry> {
        &self.imp().playlist_search
    }
}

mod imp {
    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib::subclass::InitializingObject;
    use gtk::{CompositeTemplate, glib};

    use crate::playback_controls::PlaybackControls;

    #[derive(CompositeTemplate, Default)]
    #[template(resource = "/net/koteya/mpv-gui/window.ui")]
    pub struct Window {
        #[template_child]
        pub playback_controls: TemplateChild<PlaybackControls>,

        #[template_child]
        pub playlist: TemplateChild<gtk::ListView>,

        #[template_child]
        pub playlist_search: TemplateChild<gtk::SearchEntry>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Window {
        const NAME: &'static str = "MpvGuiWindow";
        type Type = super::Window;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            // touch dependencies to ensure proper execution order
            crate::playback_controls::PlaybackControls::static_type();

            klass.bind_template();
        }

        fn instance_init(obj: &InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for Window {
        fn constructed(&self) {
            self.parent_constructed();
        }
    }

    impl WidgetImpl for Window {}
    impl WindowImpl for Window {}
    impl ApplicationWindowImpl for Window {}
    impl AdwApplicationWindowImpl for Window {}
}
