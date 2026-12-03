use std::sync::{mpsc, Mutex};
use std::time::Instant;

pub const WM_APP_MEDIA: u32 = 0x8001;
pub const ART_SIZE: u32 = 44;

#[derive(Clone, Default, Debug)]
pub struct MediaState {
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
    pub has_session: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub updated_at: Option<Instant>,
    pub art: Option<Vec<u8>>,
}

impl MediaState {
    pub fn estimated_position_ms(&self) -> u64 {
        if !self.is_playing {
            return self.position_ms;
        }
        let elapsed = self
            .updated_at
            .map(|t| t.elapsed().as_millis() as u64)
            .unwrap_or(0);
        let pos = self.position_ms.saturating_add(elapsed);
        if self.duration_ms > 0 {
            pos.min(self.duration_ms)
        } else {
            pos
        }
    }
}

pub enum MediaCmd {
    Prev,
    PlayPause,
    Next,
    Seek(u64),
}

static STATE: Mutex<MediaState> = Mutex::new(MediaState {
    title: String::new(),
    artist: String::new(),
    is_playing: false,
    has_session: false,
    position_ms: 0,
    duration_ms: 0,
    updated_at: None,
    art: None,
});

pub fn get_state() -> MediaState {
    STATE.lock().map(|g| g.clone()).unwrap_or_default()
}

#[cfg(windows)]
mod imp {
use super::*;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
    ColorManagementMode, ExifOrientationMode,
};
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionMediaProperties,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus, MediaPropertiesChangedEventArgs,
    PlaybackInfoChangedEventArgs, TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::{Buffer, DataReader};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

fn decode_thumbnail(
    props: &GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> Option<Vec<u8>> {
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let decoder = BitmapDecoder::CreateAsync(&stream).ok()?.get().ok()?;
    let transform = BitmapTransform::new().ok()?;
    let _ = transform.SetScaledWidth(ART_SIZE);
    let _ = transform.SetScaledHeight(ART_SIZE);
    let _ = transform.SetInterpolationMode(BitmapInterpolationMode::Fant);

    let bmp = decoder
        .GetSoftwareBitmapTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &transform,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )
        .ok()?
        .get()
        .ok()?;
    let byte_len = ART_SIZE * ART_SIZE * 4;
    let buf = Buffer::Create(byte_len).ok()?;
    bmp.CopyToBuffer(&buf).ok()?;
    let reader = DataReader::FromBuffer(&buf).ok()?;
    let mut pixels = vec![0u8; byte_len as usize];
    reader.ReadBytes(&mut pixels).ok()?;
    Some(pixels)
}

pub fn start(hwnd_raw: usize) -> mpsc::Sender<MediaCmd> {
    let (tx, rx) = mpsc::channel::<MediaCmd>();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
            return;
        };
        let Ok(mgr) = op.get() else {
            return;
        };

        let update = move |m: &GlobalSystemMediaTransportControlsSessionManager| {
            let mut next = MediaState::default();
            let (prev_title, prev_artist, prev_art) = STATE
                .lock()
                .map(|g| (g.title.clone(), g.artist.clone(), g.art.clone()))
                .unwrap_or_default();

            if let Ok(sess) = m.GetCurrentSession() {
                next.has_session = true;
                if let Ok(pb) = sess.GetPlaybackInfo() {
                    if let Ok(st) = pb.PlaybackStatus() {
                        next.is_playing =
                            st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                    }
                }
                if let Ok(tl) = sess.GetTimelineProperties() {
                    if let Ok(pos) = tl.Position() {
                        next.position_ms = (pos.Duration.max(0) as u64) / 10_000;
                    }
                    if let Ok(end) = tl.EndTime() {
                        next.duration_ms = (end.Duration.max(0) as u64) / 10_000;
                    }
                    next.updated_at = Some(Instant::now());
                }
                if let Ok(prop_op) = sess.TryGetMediaPropertiesAsync() {
                    if let Ok(props) = prop_op.get() {
                        next.title = props.Title().map(|h| h.to_string()).unwrap_or_default();
                        next.artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
                        if next.title == prev_title
                            && next.artist == prev_artist
                            && prev_art.is_some()
                        {
                            next.art = prev_art;
                        } else if !next.title.is_empty() {
                            next.art = decode_thumbnail(&props);
                        }
                    }
                }
            }
            if let Ok(mut g) = STATE.lock() {
                *g = next;
            }
            let _ = PostMessageW(HWND(hwnd_raw as *mut _), WM_APP_MEDIA, None, None);
        };

        let hook_session = move |m: &GlobalSystemMediaTransportControlsSessionManager| {
            if let Ok(sess) = m.GetCurrentSession() {
                let mgr_c1 = m.clone();
                let _ = sess.MediaPropertiesChanged(&TypedEventHandler::<
                    GlobalSystemMediaTransportControlsSession,
                    MediaPropertiesChangedEventArgs,
                >::new(move |_, _| {
                    update(&mgr_c1);
                    Ok(())
                }));
                let mgr_c2 = m.clone();
                let _ = sess.PlaybackInfoChanged(&TypedEventHandler::<
                    GlobalSystemMediaTransportControlsSession,
                    PlaybackInfoChangedEventArgs,
                >::new(move |_, _| {
                    update(&mgr_c2);
                    Ok(())
                }));
                let mgr_c3 = m.clone();
                let _ = sess.TimelinePropertiesChanged(&TypedEventHandler::<
                    GlobalSystemMediaTransportControlsSession,
                    TimelinePropertiesChangedEventArgs,
                >::new(move |_, _| {
                    update(&mgr_c3);
                    Ok(())
                }));
            }
        };

        update(&mgr);
        hook_session(&mgr);

        let mgr_c = mgr.clone();
        let _ = mgr.CurrentSessionChanged(&TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |sender, _| {
            if let Some(m) = sender.as_ref() {
                hook_session(m);
                update(m);
            } else {
                update(&mgr_c);
            }
            Ok(())
        }));

        while let Ok(cmd) = rx.recv() {
            if let Ok(sess) = mgr.GetCurrentSession() {
                match cmd {
                    MediaCmd::Prev => {
                        let _ = sess.TrySkipPreviousAsync();
                    }
                    MediaCmd::PlayPause => {
                        let _ = sess.TryTogglePlayPauseAsync();
                    }
                    MediaCmd::Next => {
                        let _ = sess.TrySkipNextAsync();
                    }
                    MediaCmd::Seek(ms) => {
                        let _ = sess.TryChangePlaybackPositionAsync((ms * 10_000) as i64);
                    }
                }
            }
        }
    });
    tx
}
}

#[cfg(windows)]
pub use imp::*;

#[cfg(unix)]
pub fn start(hwnd_raw: usize) -> mpsc::Sender<MediaCmd> {
    let (tx, rx) = mpsc::channel::<MediaCmd>();
    std::thread::spawn(move || {
        use std::process::Command;
        use std::time::Duration;

        loop {
            if let Ok(out) = Command::new("playerctl")
                .args([
                    "metadata",
                    "--format",
                    "{{status}}|{{artist}}|{{title}}|{{position}}|{{mpris:length}}",
                ])
                .output()
            {
                if out.status.success() {
                    let s = String::from_utf8_lossy(&out.stdout);
                    let mut p = s.trim().splitn(5, '|');
                    let status = p.next().unwrap_or("");
                    let artist = p.next().unwrap_or("").to_string();
                    let title = p.next().unwrap_or("").to_string();
                    let pos_us = p.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                    let dur_us = p.next().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
                    let playing = status.eq_ignore_ascii_case("Playing");
                    let has = !title.is_empty() || !artist.is_empty();
                    let mut changed = false;
                    if let Ok(mut g) = STATE.lock() {
                        if g.title != title || g.artist != artist || g.is_playing != playing || g.has_session != has {
                            changed = true;
                        }
                        g.title = title;
                        g.artist = artist;
                        g.is_playing = playing;
                        g.has_session = has;
                        g.position_ms = pos_us / 1000;
                        g.duration_ms = dur_us / 1000;
                        g.updated_at = Some(Instant::now());
                    }
                    if changed {
                        crate::sys::notify_ui(hwnd_raw, WM_APP_MEDIA);
                    }
                }
            }

            match rx.recv_timeout(Duration::from_millis(1200)) {
                Ok(cmd) => {
                    match cmd {
                        MediaCmd::Prev => {
                            let _ = Command::new("playerctl").arg("previous").status();
                        }
                        MediaCmd::PlayPause => {
                            let _ = Command::new("playerctl").arg("play-pause").status();
                        }
                        MediaCmd::Next => {
                            let _ = Command::new("playerctl").arg("next").status();
                        }
                        MediaCmd::Seek(ms) => {
                            let secs = (ms as f64) / 1000.0;
                            let _ = Command::new("playerctl")
                                .args(["position", &format!("{:.2}", secs)])
                                .status();
                        }
                    }
                    crate::sys::notify_ui(hwnd_raw, WM_APP_MEDIA);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    tx
}
