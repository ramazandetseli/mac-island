use serde::Serialize;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

pub fn now() -> Option<Song> {
    let session = Manager::RequestAsync().ok()?.get().ok()?.GetCurrentSession().ok()?;
    let about = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = about.Title().ok()?.to_string();
    let playing = session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()? == Status::Playing;
    (!title.is_empty()).then(|| Song { title, artist: about.Artist().map(|artist| artist.to_string()).unwrap_or_default(), playing })
}

pub fn play(what: &str) -> windows::core::Result<()> {
    let session = Manager::RequestAsync()?.get()?.GetCurrentSession()?;
    match what {
        "back" => session.TrySkipPreviousAsync()?.get()?,
        "next" => session.TrySkipNextAsync()?.get()?,
        _ => session.TryTogglePlayPauseAsync()?.get()?,
    };
    Ok(())
}
