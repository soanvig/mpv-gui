use std::{cell::{Cell, OnceCell}, rc::Rc, time::Instant};

use adw::subclass::prelude::*;
use async_channel::Sender;
use gtk::{CompositeTemplate, glib::{self}, prelude::*};

use crate::mpv::MpvCmd;

const SPEED_INCREMENT: f64 = 0.05;

#[derive(CompositeTemplate, Default)]
#[template(resource = "/net/koteya/mpv-gui/playback_controls.ui")]
pub struct PlaybackControls {
    #[template_child]
    pub play_button: TemplateChild<gtk::Button>,

    #[template_child]
    pub speed_decrease_button: TemplateChild<gtk::Button>,

    #[template_child]
    pub speed_increase_button: TemplateChild<gtk::Button>,

    #[template_child]
    pub speed_label: TemplateChild<gtk::Label>,

    #[template_child]
    pub timeline_elapsed: TemplateChild<gtk::Label>,

    #[template_child]
    pub timeline_duration: TemplateChild<gtk::Label>,

    #[template_child]
    pub timeline_scale: TemplateChild<gtk::Scale>,

    pub mpv_command_tx: Rc<OnceCell<Sender<MpvCmd>>>,
    pub track_duration: Cell<f64>,
    pub is_syncing_timeline: Cell<bool>,
    pub last_seek: Cell<Option<Instant>>,
}

#[glib::object_subclass]
impl ObjectSubclass for PlaybackControls {
    const NAME: &'static str = "PlaybackControls";
    type Type = super::PlaybackControls;
    type ParentType = adw::Bin;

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

        let mpv_command_tx = Rc::clone(&self.mpv_command_tx);
        self.play_button.connect_clicked(move |_| {
            if let Some(tx) = mpv_command_tx.get() {
                let _ = tx.try_send(MpvCmd::TogglePause);
            }
        });

        let mpv_command_tx = Rc::clone(&self.mpv_command_tx);
        self.speed_increase_button.connect_clicked(move |_| {
            if let Some(tx) = mpv_command_tx.get() {
                let _ = tx.try_send(MpvCmd::AddSpeed(SPEED_INCREMENT));
            }
        });

        let mpv_command_tx = Rc::clone(&self.mpv_command_tx);
        self.speed_decrease_button.connect_clicked(move |_| {
            if let Some(tx) = mpv_command_tx.get() {
                let _ = tx.try_send(MpvCmd::AddSpeed(-1.0 * SPEED_INCREMENT));
            }
        });

        let mpv_command_tx = Rc::clone(&self.mpv_command_tx);
        let controls = self.downgrade();
        self.timeline_scale.connect_value_changed(move |scale| {
            let (Some(controls), Some(tx)) = (controls.upgrade(), mpv_command_tx.get()) else {
                return;
            };

            if controls.is_syncing_timeline.get() {
                return;
            }

            controls.last_seek.set(Some(Instant::now()));

            let value = scale.value();
            let _ = tx.try_send(MpvCmd::SeekPercent(value));
        });
    }
}

impl WidgetImpl for PlaybackControls {}
impl BinImpl for PlaybackControls {}
