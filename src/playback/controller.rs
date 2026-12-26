use crate::core::errors::{AppError, Result};
use crate::core::state::{MediaTrack, PlaybackStatus, PlayerState};
use crate::playback::backend::Mpv;
use crate::playback::events::{EndFileReason, PlayerEvent, PlayerEvents, PropertyValue};
use crate::playback::render_surface::EmbeddedSurface;
use crate::playback::software_surface::{SoftwareRenderSurface, software_render_size};
use crate::playback::wake::Waker;
use crate::streaming::buffering::derive_playback_status;
use crate::streaming::mpv_protocol::{PROTOCOL_NAME, StreamRegistry};
use gpui::RenderImage;
use raw_window_handle::HasWindowHandle;
use std::path::Path;
use std::sync::Arc;

/// Owns the media backend and derives explicit player state from backend events.
/// Parse libmpv's `track-list` JSON property into audio and subtitle tracks.
pub fn parse_media_tracks(raw: &str) -> (Vec<MediaTrack>, Vec<MediaTrack>) {
    use serde_json::Value;
    let mut audio = Vec::new();
    let mut subtitles = Vec::new();
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return (audio, subtitles);
    };
    for item in items {
        let kind = item.get("type").and_then(Value::as_str).unwrap_or("");
        if kind != "audio" && kind != "sub" {
            continue;
        }
        let Some(id) = item.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let lang = item
            .get("lang")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| lang.clone())
            .unwrap_or_else(|| {
                if kind == "audio" {
                    format!("Audio {id}")
                } else {
                    format!("Subtitle {id}")
                }
            });
        let selected = item
            .get("selected")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let external = item
            .get("external")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let codec = item
            .get("codec")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                item.get("codec-desc")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
            })
            .map(str::to_string);
        let forced = item.get("forced").and_then(Value::as_bool).unwrap_or(false);
        let track = MediaTrack {
            id,
            title,
            lang,
            selected,
            external,
            codec,
            forced,
        };
        if kind == "audio" {
            audio.push(track);
        } else {
            subtitles.push(track);
        }
    }
    (audio, subtitles)
}

pub struct PlayerController {
    software: Option<SoftwareRenderSurface>,
    software_frame: Option<Arc<RenderImage>>,
    stale_frames: Vec<Arc<RenderImage>>,
    software_target_size: Option<(u32, u32)>,
    mpv: Option<Mpv>,
    surface: Option<EmbeddedSurface>,
    state: PlayerState,
    stream_registry: Arc<StreamRegistry>,
    attached_window: bool,
    file_loaded: bool,
    paused_for_cache: bool,
    seeking: bool,
    paused: bool,
    ended: bool,
    failed: bool,
    pending_seek: Option<f64>,
    seek_requested: bool,
    tvs_token: Option<String>,
    /// Foreground wakeup installed by the UI for mpv events and video frames.
    waker: Option<Waker>,
}

impl Default for PlayerController {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerController {
    pub fn new() -> Self {
        Self {
            software: None,
            software_frame: None,
            stale_frames: Vec::new(),
            software_target_size: None,
            mpv: None,
            surface: None,
            state: PlayerState {
                status: PlaybackStatus::Idle,
                volume: 100.0,
                ..Default::default()
            },
            stream_registry: Arc::new(StreamRegistry::new()),
            attached_window: false,
            file_loaded: false,
            paused_for_cache: false,
            seeking: false,
            paused: false,
            ended: false,
            failed: false,
            pending_seek: None,
            seek_requested: false,
            tvs_token: None,
            waker: None,
        }
    }

    pub fn state(&self) -> &PlayerState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut PlayerState {
        &mut self.state
    }

    pub fn stream_registry(&self) -> &Arc<StreamRegistry> {
        &self.stream_registry
    }

    pub fn has_backend(&self) -> bool {
        self.mpv.is_some()
    }

    pub fn is_attached_to_window(&self) -> bool {
        self.attached_window
    }

    /// Create the mpv backend using libmpv's software render API so frames
    /// are painted by GPUI on every backend. This lets player overlays render
    /// above video on X11 as well as Wayland (see ADR 0007).
    pub fn ensure_backend(&mut self, _window: &dyn HasWindowHandle, volume: f64) -> Result<()> {
        if self.mpv.is_some() {
            return Ok(());
        }
        let options: Vec<(&str, &str)> = vec![
            ("hwdec", "no"),
            ("vo", "libmpv"),
            ("force-window", "no"),
            ("video-timing-offset", "0"),
        ];
        let mpv = Mpv::new_with_wid(None, Some(self.stream_registry.clone()), &options)?;
        mpv.set_volume(volume)?;
        let software = SoftwareRenderSurface::new(&mpv)?;
        if let Some(waker) = &self.waker {
            mpv.set_event_waker(waker.clone());
            software.set_waker(waker.clone());
        }
        self.mpv = Some(mpv);
        self.software = Some(software);
        self.surface = None;
        self.attached_window = false;
        self.state.volume = volume;
        Ok(())
    }

    /// Install the wakeup used to notify the UI that mpv has events or a new
    /// frame, instead of polling.
    pub fn set_waker(&mut self, waker: Waker) {
        if let Some(mpv) = &self.mpv {
            mpv.set_event_waker(waker.clone());
        }
        if let Some(software) = &self.software {
            software.set_waker(waker.clone());
        }
        self.waker = Some(waker);
    }

    /// Ask for the current software frame to be re-rendered and wake the UI.
    pub fn request_software_redraw(&mut self) {
        if let Some(software) = &self.software {
            software.request_redraw();
        }
    }

    pub fn has_software_renderer(&self) -> bool {
        self.software.is_some()
    }

    pub fn software_frame(&self) -> Option<Arc<RenderImage>> {
        self.software_frame.clone()
    }

    pub fn set_software_surface_size(&mut self, width: u32, height: u32) {
        let target = software_render_size(width, height);
        if self.software_target_size != Some(target) {
            self.software_target_size = Some(target);
            if let Some(software) = &self.software {
                software.request_redraw();
            }
        }
    }

    /// Render a pending mpv software frame. Returns true when a new frame is
    /// available for painting; superseded frames are queued for atlas cleanup.
    pub fn update_software_frame(&mut self) -> bool {
        let opening = matches!(self.state.status, PlaybackStatus::Opening);
        let Some(software) = self.software.as_mut() else {
            return false;
        };
        let Some((width, height)) = self.software_target_size else {
            return false;
        };
        match software.render(width, height) {
            Ok(Some(frame)) => match frame.into_render_image() {
                Ok(image) => {
                    if opening {
                        // mpv can re-render the previous file's last frame
                        // while the next file is still opening. Never publish
                        // it as the new video's frame.
                        self.clear_software_frame();
                        false
                    } else {
                        if let Some(old) = self.software_frame.replace(image) {
                            self.stale_frames.push(old);
                        }
                        true
                    }
                }
                Err(e) => {
                    tracing::warn!("failed to wrap software video frame: {e}");
                    false
                }
            },
            Ok(None) => false,
            Err(e) => {
                tracing::warn!("software video frame render failed: {e}");
                false
            }
        }
    }

    pub fn take_stale_frame(&mut self) -> Option<Arc<RenderImage>> {
        self.stale_frames.pop()
    }

    fn clear_software_frame(&mut self) {
        if let Some(old) = self.software_frame.take() {
            self.stale_frames.push(old);
        }
    }

    pub fn set_surface_bounds(&mut self, x: i32, y: i32, width: u32, height: u32) {
        if let Some(surface) = &mut self.surface {
            surface.set_bounds(x, y, width, height);
        }
    }

    pub fn set_surface_visible(&mut self, visible: bool) {
        if let Some(surface) = &mut self.surface {
            surface.set_visible(visible);
        }
    }

    /// Poll pointer movement over the native X11 video child, if present.
    /// Returns false on Wayland/headless surfaces so GPUI events drive input.
    pub fn poll_surface_pointer_moved(&mut self) -> bool {
        self.surface
            .as_mut()
            .is_some_and(|surface| surface.poll_pointer_moved())
    }

    pub fn surface_native_window_id(&self) -> Option<u64> {
        self.surface.as_ref().map(|s| s.native_window_id())
    }

    /// Create a headless backend for tests and background verification.
    pub fn ensure_headless_backend(&mut self, volume: f64) -> Result<()> {
        if self.mpv.is_some() {
            return Ok(());
        }
        let registry = self.stream_registry.clone();
        let mpv = Mpv::new_headless_with_protocol(registry, &[])?;
        mpv.set_volume(volume)?;
        self.mpv = Some(mpv);
        self.state.volume = volume;
        self.attached_window = false;
        Ok(())
    }

    pub fn set_volume_initial(&mut self, volume: f64) {
        self.state.volume = volume.clamp(0.0, 100.0);
        if let Some(mpv) = &self.mpv {
            let _ = mpv.set_volume(self.state.volume);
        }
    }

    pub fn open_local(&mut self, path: &Path) -> Result<()> {
        if self.mpv.is_none() {
            return Err(AppError::Player("player backend not initialized".into()));
        }
        if !path.exists() {
            let err = format!("file not found: {}", path.display());
            self.mark_failed(err.clone());
            return Err(AppError::Player(err));
        }
        self.reset_for_open();
        // Show the file name, not the full path: the path is a technical detail
        // that belongs in the player's Info panel.
        self.state.source_label = Some(
            path.file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string_lossy().to_string()),
        );
        self.state.local_path = Some(path.to_path_buf());
        self.state.torrent_id = None;
        self.state.file_index = None;
        self.state.status = PlaybackStatus::Opening;
        let result = self.mpv.as_ref().unwrap().load_path(path);
        if let Err(e) = result {
            self.mark_failed(e.to_string());
            return Err(e);
        }
        self.apply_subtitle_preferences();
        Ok(())
    }

    /// Open a registered custom-protocol stream (`tvs://token`).
    /// Queue a position to restore once the media has opened and loaded.
    pub fn request_initial_position(&mut self, position: f64) {
        self.pending_seek = Some(position.max(0.0));
    }

    pub fn open_registered_stream(
        &mut self,
        token: &str,
        size: u64,
        label: String,
        torrent_id: Option<String>,
        file_index: Option<usize>,
    ) -> Result<()> {
        if self.mpv.is_none() {
            return Err(AppError::Player("player backend not initialized".into()));
        }
        if size == 0 {
            let err = "cannot play a zero-length source".to_string();
            self.mark_failed(err.clone());
            return Err(AppError::Player(err));
        }
        self.reset_for_open();
        if let Some(old) = self.tvs_token.take() {
            self.stream_registry.unregister(&old);
        }
        self.tvs_token = Some(token.to_string());
        self.state.source_label = Some(label);
        self.state.torrent_id = torrent_id;
        self.state.file_index = file_index;
        self.state.status = PlaybackStatus::Opening;
        let uri = format!("{PROTOCOL_NAME}://{token}");
        let result = self.mpv.as_ref().unwrap().loadfile(&uri);
        if let Err(e) = result {
            self.mark_failed(e.to_string());
            return Err(e);
        }
        self.apply_subtitle_preferences();
        Ok(())
    }

    fn reset_for_open(&mut self) {
        self.clear_software_frame();
        self.state.error = None;
        self.state.position = 0.0;
        self.state.duration = 0.0;
        self.file_loaded = false;
        self.paused_for_cache = false;
        self.seeking = false;
        self.paused = false;
        self.ended = false;
        self.failed = false;
        self.pending_seek = None;
        self.seek_requested = false;
    }

    /// Open a source and schedule a restored position in one step.
    pub fn open_local_at(&mut self, path: &std::path::Path, position: f64) -> Result<()> {
        self.open_local(path)?;
        if position > 0.0 {
            self.request_initial_position(position);
        }
        Ok(())
    }

    fn mark_failed(&mut self, error: String) {
        self.failed = true;
        self.state.status = PlaybackStatus::Failed;
        self.state.error = Some(error);
    }

    pub fn play(&mut self) -> Result<()> {
        let mpv = self
            .mpv
            .as_ref()
            .ok_or_else(|| AppError::Player("player backend not initialized".into()))?;
        mpv.play()?;
        self.paused = false;
        self.ended = false;
        self.refresh_status();
        Ok(())
    }

    pub fn pause(&mut self) -> Result<()> {
        let mpv = self
            .mpv
            .as_ref()
            .ok_or_else(|| AppError::Player("player backend not initialized".into()))?;
        mpv.pause()?;
        self.paused = true;
        self.refresh_status();
        Ok(())
    }

    pub fn toggle(&mut self) -> Result<()> {
        if self.paused {
            self.play()
        } else {
            self.pause()
        }
    }

    pub fn seek_absolute(&mut self, position: f64) -> Result<()> {
        let mpv = self
            .mpv
            .as_ref()
            .ok_or_else(|| AppError::Player("player backend not initialized".into()))?;
        let target = position.max(0.0);
        mpv.seek_absolute(target)?;
        self.seeking = true;
        self.seek_requested = true;
        self.pending_seek = Some(target);
        self.state.status = PlaybackStatus::Seeking;
        self.state.position = target;
        Ok(())
    }

    pub fn seek_relative(&mut self, delta: f64) -> Result<()> {
        let current = self.state.position;
        let duration = self.state.duration;
        let mut target = current + delta;
        if target < 0.0 {
            target = 0.0;
        }
        if duration > 0.0 && target > duration {
            target = (duration - 0.25).max(0.0);
        }
        self.seek_absolute(target)
    }

    pub fn set_volume(&mut self, volume: f64) -> Result<()> {
        let volume = volume.clamp(0.0, 100.0);
        if let Some(mpv) = &self.mpv {
            mpv.set_volume(volume)?;
        }
        self.state.volume = volume;
        Ok(())
    }

    pub fn toggle_mute(&mut self) -> Result<()> {
        if let Some(mpv) = &self.mpv {
            mpv.toggle_mute()?;
        }
        self.state.muted = !self.state.muted;
        Ok(())
    }

    /// Set playback speed (clamped to 0.25x..=4x).
    pub fn set_speed(&mut self, speed: f64) -> Result<()> {
        let speed = speed.clamp(0.25, 4.0);
        if let Some(mpv) = &self.mpv {
            mpv.set_property_double("speed", speed)?;
        }
        self.state.speed = speed;
        Ok(())
    }

    /// Select an audio track by libmpv track id.
    pub fn select_audio_track(&mut self, track_id: i64) -> Result<()> {
        if let Some(mpv) = &self.mpv {
            mpv.set_property_string("aid", &track_id.to_string())?;
        }
        self.refresh_tracks();
        Ok(())
    }

    /// Select a subtitle track, or `None` to disable subtitles.
    pub fn select_subtitle_track(&mut self, track_id: Option<i64>) -> Result<()> {
        if let Some(mpv) = &self.mpv {
            match track_id {
                Some(id) => mpv.set_property_string("sid", &id.to_string())?,
                None => mpv.set_property_string("sid", "no")?,
            }
        }
        self.refresh_tracks();
        Ok(())
    }

    /// Add an external subtitle file (fetched from the torrent or the local
    /// library) to the current playback and select it.
    pub fn add_external_subtitle(&mut self, path: &Path, label: &str) -> Result<()> {
        let mpv = self
            .mpv
            .as_ref()
            .ok_or_else(|| AppError::Player("player backend not initialized".into()))?;
        let path_string = path.to_string_lossy().into_owned();
        mpv.command(&["sub-add", path_string.as_str(), "select", label])?;
        self.refresh_tracks();
        Ok(())
    }

    /// Set the subtitle delay in seconds (mpv `sub-delay`).
    pub fn set_subtitle_delay(&mut self, seconds: f64) -> Result<()> {
        let seconds = seconds.clamp(-600.0, 600.0);
        if let Some(mpv) = &self.mpv {
            mpv.set_property_double("sub-delay", seconds)?;
        }
        self.state.subtitle_delay = seconds;
        Ok(())
    }

    /// Set the subtitle font size (mpv `sub-font-size`).
    pub fn set_subtitle_font_size(&mut self, size: f64) -> Result<()> {
        let size = size.clamp(20.0, 120.0);
        if let Some(mpv) = &self.mpv {
            mpv.set_property_double("sub-font-size", size)?;
        }
        self.state.subtitle_font_size = size;
        Ok(())
    }

    /// Re-apply subtitle appearance/delay preferences to a freshly loaded file.
    fn apply_subtitle_preferences(&self) {
        let Some(mpv) = &self.mpv else { return };
        let _ = mpv.set_property_double("sub-delay", self.state.subtitle_delay);
        let _ = mpv.set_property_double("sub-font-size", self.state.subtitle_font_size);
        // Keep subtitles above the player's bottom overlay chrome.
        let _ = mpv.set_property_double("sub-pos", 88.0);
    }

    /// Refresh audio and subtitle track lists from the media engine.
    pub fn refresh_tracks(&mut self) {
        let Some(mpv) = &self.mpv else {
            return;
        };
        match mpv.get_property_string("track-list") {
            Some(raw) => {
                let (audio, subtitles) = parse_media_tracks(&raw);
                self.state.audio_tracks = audio;
                self.state.subtitle_tracks = subtitles;
            }
            None => {
                self.state.audio_tracks.clear();
                self.state.subtitle_tracks.clear();
            }
        }
    }

    /// Save the current video frame for use as a cached thumbnail.
    pub fn capture_frame(&self, output: &Path) -> Result<()> {
        let Some(mpv) = &self.mpv else {
            return Err(AppError::Player("player backend not initialized".into()));
        };
        if let Some(parent) = output.parent() {
            std::fs::create_dir_all(parent).map_err(AppError::from)?;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = output.with_file_name(format!(".last-frame-{}-{nanos}.png", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let tmp_string = tmp.to_string_lossy().to_string();
        mpv.command(&["screenshot-to-file", &tmp_string, "video"])?;
        if tmp.is_file() {
            std::fs::rename(&tmp, output).map_err(AppError::from)?;
            Ok(())
        } else {
            let _ = std::fs::remove_file(&tmp);
            Err(AppError::Player(
                "player did not produce a frame screenshot".into(),
            ))
        }
    }

    pub fn stop(&mut self) -> Result<()> {
        if let Some(mpv) = &self.mpv {
            let _ = mpv.stop();
        }
        if let Some(token) = self.tvs_token.take() {
            self.stream_registry.unregister(&token);
        }
        self.clear_software_frame();
        self.file_loaded = false;
        self.seeking = false;
        self.paused_for_cache = false;
        self.paused = false;
        self.ended = false;
        self.failed = false;
        self.state.status = PlaybackStatus::Idle;
        self.state.position = 0.0;
        self.state.duration = 0.0;
        self.state.error = None;
        self.state.source_label = None;
        self.state.torrent_id = None;
        self.state.file_index = None;
        self.state.local_path = None;
        self.state.audio_tracks.clear();
        self.state.subtitle_tracks.clear();
        self.state.speed = 1.0;
        Ok(())
    }

    /// Drain backend events and update explicit playback state. Reports
    /// whether anything changed and whether only the position did, so the
    /// caller can skip a redraw when the next video frame will paint it anyway.
    pub fn process_events(&mut self) -> PlayerEvents {
        let events = match &self.mpv {
            Some(mpv) => mpv.poll_events(),
            None => return PlayerEvents::default(),
        };
        if events.is_empty() {
            return PlayerEvents::default();
        }
        let mut position_only = true;
        for event in events {
            match &event {
                PlayerEvent::PropertyChanged { name, .. } if name == "time-pos" => {}
                PlayerEvent::Log { .. } => {}
                _ => position_only = false,
            }
            self.apply_event(event);
        }
        let status_before = self.state.status;
        let duration_before = self.state.duration;
        if self.file_loaded
            && !self.failed
            && !self.ended
            && let Some(mpv) = &self.mpv
        {
            if let Some(pos) = mpv.time_pos() {
                self.state.position = pos;
            }
            if let Some(dur) = mpv.duration()
                && dur > 0.0
            {
                self.state.duration = dur;
            }
        }
        self.refresh_status();
        if self.state.status != status_before || self.state.duration != duration_before {
            position_only = false;
        }
        PlayerEvents {
            changed: true,
            position_only,
        }
    }

    fn apply_event(&mut self, event: PlayerEvent) {
        match event {
            PlayerEvent::StartFile => {
                if !self.failed && !self.ended {
                    self.state.status = PlaybackStatus::Opening;
                }
            }
            PlayerEvent::FileLoaded => {
                self.file_loaded = true;
                self.refresh_tracks();
                if let Some(mpv) = &self.mpv {
                    if let Some(dur) = mpv.duration()
                        && dur > 0.0
                    {
                        self.state.duration = dur;
                    }
                    if let Some(pos) = mpv.time_pos() {
                        self.state.position = pos;
                    }
                    // Only seek to a restored/pending position after the media
                    // has actually opened successfully.
                    if let Some(target) = self.pending_seek.take()
                        && target > 0.5
                    {
                        let _ = mpv.seek_absolute(target);
                        self.seeking = true;
                        self.seek_requested = true;
                    }
                }
            }
            PlayerEvent::PlaybackRestart => {
                self.seeking = false;
                self.seek_requested = false;
                if let Some(mpv) = &self.mpv {
                    if let Some(pos) = mpv.time_pos() {
                        self.state.position = pos;
                    }
                    self.paused = mpv.is_paused();
                }
            }
            PlayerEvent::EndFile { reason, error } => match reason {
                EndFileReason::Eof => {
                    self.ended = true;
                }
                EndFileReason::Error => {
                    self.mark_failed(error.unwrap_or_else(|| "playback failed".into()));
                }
                EndFileReason::Stop | EndFileReason::Quit => {
                    if !self.ended {
                        self.file_loaded = false;
                    }
                }
                EndFileReason::Redirect | EndFileReason::Other(_) => {}
            },
            PlayerEvent::PropertyChanged { name, value } => match (name.as_str(), value) {
                ("pause", PropertyValue::Flag(v)) => self.paused = v,
                ("seeking", PropertyValue::Flag(v)) => self.seeking = v,
                ("paused-for-cache", PropertyValue::Flag(v)) => self.paused_for_cache = v,
                ("time-pos", PropertyValue::Double(v)) => {
                    if v.is_finite() && v >= 0.0 {
                        self.state.position = v;
                    }
                }
                ("duration", PropertyValue::Double(v)) => {
                    if v.is_finite() && v > 0.0 {
                        self.state.duration = v;
                    }
                }
                ("volume", PropertyValue::Double(v)) => {
                    if v.is_finite() {
                        self.state.volume = v;
                    }
                }
                ("mute", PropertyValue::Flag(v)) => self.state.muted = v,
                ("eof-reached", PropertyValue::Flag(true)) => self.ended = true,
                ("core-idle", PropertyValue::Flag(true))
                    if !self.file_loaded
                        && !self.failed
                        && !self.ended
                        && self.state.source_label.is_some() =>
                {
                    self.state.status = PlaybackStatus::Opening;
                }
                _ => {}
            },
            PlayerEvent::Log { .. } => {
                // mpv emits error-level logs for non-fatal conditions too
                // (for example an unavailable audio device while video keeps
                // playing). Playback failures are recorded from end-file/open
                // errors instead so state.error only reflects actual failure.
            }
        }
    }

    fn refresh_status(&mut self) {
        self.state.status = derive_playback_status(
            self.state.status,
            self.file_loaded,
            self.paused_for_cache,
            self.seeking,
            self.paused,
            self.ended,
            self.failed,
        );
        if self.state.status == PlaybackStatus::Failed {
            self.state
                .error
                .get_or_insert_with(|| "playback failed".into());
        }
    }

    pub fn shutdown(&mut self) {
        let _ = self.stop();
        // The render context must be freed before the mpv core is destroyed.
        self.software = None;
        self.software_frame = None;
        self.stale_frames.clear();
        self.mpv = None;
        self.surface = None;
    }
}
