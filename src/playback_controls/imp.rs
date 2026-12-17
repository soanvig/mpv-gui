use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::{CompositeTemplate, glib};

#[derive(CompositeTemplate, Default)]
#[template(resource = "/net/koteya/mpv-gui/playback_controls.ui")]
pub struct PlaybackControls {}

#[glib::object_subclass]
impl ObjectSubclass for PlaybackControls {
    const NAME: &'static str = "PlaybackControls";
    type Type = super::PlaybackControls;
    type ParentType = gtk::Box;

    fn class_init(klass: &mut Self::Class) {
        klass.bind_template();
    }

    fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
        obj.init_template();
    }
}

impl ObjectImpl for PlaybackControls {}
impl WidgetImpl for PlaybackControls {}
impl BoxImpl for PlaybackControls {}
