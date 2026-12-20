#[derive(Debug)]
pub enum PlaybackControlCommand {
    TogglePlay,
}

#[derive(Debug)]
pub enum PlaybackState {
    Playing,
    Paused,
}
