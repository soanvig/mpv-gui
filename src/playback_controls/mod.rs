mod enums;
mod imp;

pub use enums::{PlaybackState};

use async_channel::Sender;
use gtk::{
    glib,
    prelude::{ButtonExt, WidgetExt},
    subclass::prelude::*,
};

use crate::mpv::MpvCmd;

glib::wrapper! {
    pub struct PlaybackControls(ObjectSubclass<imp::PlaybackControls>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl PlaybackControls {
    pub fn set_mpv_cmd_sender(&self, mpv_command_tx: Sender<MpvCmd>) {
        let _ = self.imp().mpv_command_tx.set(mpv_command_tx);
    }

    pub fn set_playback_state(&self, state: PlaybackState) {
        let imp = self.imp();
        match state {
            PlaybackState::Playing => {
                imp.play_button
                    .set_icon_name("media-playback-pause-symbolic");
                imp.play_button.set_tooltip_text(Some("Pause"));
            }
            PlaybackState::Paused => {
                imp.play_button
                    .set_icon_name("media-playback-start-symbolic");
                imp.play_button.set_tooltip_text(Some("Play"));
            }
        }
    }

    pub fn set_speed(&self, speed: f64) {
        let imp = self.imp();
        let speed_text = format!("{}%", speed * 100.0).to_string();
        imp.speed_label.set_text(&speed_text);
    }
}
