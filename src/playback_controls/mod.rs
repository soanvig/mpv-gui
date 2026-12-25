mod enums;
mod imp;

use std::time::Duration;

pub use enums::{PlaybackState};

use async_channel::Sender;
use gtk::{
    glib,
    prelude::{ButtonExt, WidgetExt},
    subclass::prelude::*,
    prelude::*,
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

    pub fn set_duration(&self, duration: f64) {
        let imp = self.imp();
        imp.track_duration.set(duration);

        let duration_text = self.format_mm_ss(duration);
        imp.timeline_duration.set_text(&duration_text);
    }

    pub fn set_time_pos(&self, time_pos: f64) {
        let controls = self.imp();

        if let Some(last) = controls.last_seek.get() {
            // to prevent frequent repeats when user is clicking through timeline, we put this 350ms lock
            if last.elapsed() < Duration::from_millis(350) {
                return;
            }
        }

        let time_pos_text = self.format_mm_ss(time_pos);
        controls.timeline_elapsed.set_text(&time_pos_text);

        let duration = controls.track_duration.get();
        controls.is_syncing_timeline.set(true);
        controls.timeline_scale.set_value(time_pos / duration * 100.0);
        controls.is_syncing_timeline.set(false);
    }

    fn format_mm_ss(&self, seconds: f64) -> String {
        if !seconds.is_finite() || seconds < 0.0 {
            return "00:00".to_string();
        }

        let total_secs = seconds.floor() as u64;
        let minutes = total_secs / 60;
        let secs = total_secs % 60;
        format!("{minutes:02}:{secs:02}")
    }
}
