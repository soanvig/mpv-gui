use std::{cell::OnceCell, rc::Rc};

use adw::subclass::prelude::*;
use async_channel::Sender;
use gtk::{CompositeTemplate, glib, prelude::*};

use crate::playback_controls::enums::PlaybackControlCommand;

#[derive(CompositeTemplate, Default)]
#[template(resource = "/net/koteya/mpv-gui/playback_controls.ui")]
pub struct PlaybackControls {
    #[template_child]
    pub button_play: TemplateChild<gtk::Button>,
    pub command_tx: Rc<OnceCell<Sender<PlaybackControlCommand>>>,
}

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

impl ObjectImpl for PlaybackControls {
    fn constructed(&self) {
        self.parent_constructed();

        let command_tx = Rc::clone(&self.command_tx);
        self.button_play.connect_clicked(move |_| {
            if let Some(tx) = command_tx.get() {
                let _ = tx.try_send(PlaybackControlCommand::TogglePlay);
            }
        });
    }
}

impl WidgetImpl for PlaybackControls {}

impl BoxImpl for PlaybackControls {}
