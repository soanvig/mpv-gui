mod enums;
mod imp;

pub use enums::{PlaybackControlCommand, PlaybackState};

use async_channel::Sender;
use gtk::{
    glib,
    prelude::{ButtonExt, WidgetExt},
    subclass::prelude::*,
};

glib::wrapper! {
    pub struct PlaybackControls(ObjectSubclass<imp::PlaybackControls>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl PlaybackControls {
    pub fn set_playback_control_sender(&self, sender: Sender<PlaybackControlCommand>) {
        let _ = self.imp().command_tx.set(sender);
    }

    pub fn set_playback_state(&self, state: PlaybackState) {
        let imp = self.imp();
        match state {
            PlaybackState::Playing => {
                imp.button_play
                    .set_icon_name("media-playback-pause-symbolic");
                imp.button_play.set_tooltip_text(Some("Pause"));
            }
            PlaybackState::Paused => {
                imp.button_play
                    .set_icon_name("media-playback-start-symbolic");
                imp.button_play.set_tooltip_text(Some("Play"));
            }
        }
    }
}
