//! Playback-aware download priority and bandwidth management.
//!
//! librqbit has one session-wide limiter and no per-torrent bandwidth control,
//! so "highest priority" here means exactly three honest things: the playing
//! torrent gets queue priority 9, the session cap is lifted while a video plays,
//! and unrelated downloads are paused so they cannot compete. Nothing in this
//! module pretends priority changes a running torrent's bandwidth.

use super::*;

/// What playback mode changed, so leaving it can undo exactly that and nothing
/// the user chose themselves.
#[derive(Default)]
pub(crate) struct PlaybackDownloads {
    /// Torrent and file the player is showing.
    playing: Option<(String, usize)>,
    /// Torrents paused because of playback: they were downloading when it
    /// started and the user had not paused them.
    paused: Vec<String>,
    /// Priorities we overwrote: torrent id, the user's value and the value we
    /// set. Only restored when the torrent still carries our value.
    priorities: Vec<(String, i64, i64)>,
    /// The immediately following episode we allowed to download in the
    /// background.
    prefetch: Option<(String, usize)>,
}

impl AppCoordinator {
    /// True while playback mode holds the session: a video is playing and the
    /// automatic management is enabled.
    pub(crate) fn playback_downloads_active(&self) -> bool {
        self.state.settings.auto_download_management && self.playback_downloads.playing.is_some()
    }

    #[cfg(test)]
    pub(crate) fn set_prefetch_for_test(&mut self, torrent_id: &str, file_index: usize) {
        self.playback_downloads.prefetch = Some((torrent_id.to_string(), file_index));
    }

    /// The torrents automatic management keeps downloading while playing.
    pub(crate) fn playback_download_targets(&self) -> Vec<String> {
        let mut targets = Vec::new();
        if let Some((torrent_id, _)) = &self.playback_downloads.playing {
            targets.push(torrent_id.clone());
        }
        if let Some((torrent_id, _)) = &self.playback_downloads.prefetch
            && !targets.contains(torrent_id)
        {
            targets.push(torrent_id.clone());
        }
        targets
    }

    /// The session-wide download cap this state calls for, in bytes per second.
    fn session_download_cap(&self) -> Option<u64> {
        let settings = &self.state.settings;
        let kbps = if !settings.auto_download_management {
            // Feature off: the user's own limit, unchanged from before.
            settings.download_speed_limit_kbps
        } else if self.playback_downloads.playing.is_some() {
            // Watching: no cap, the stream gets whatever the swarm gives.
            None
        } else {
            settings.low_priority_download_limit_kbps
        };
        kbps.map(|value| u64::from(value) * 1024)
    }

    /// Push the current cap to the torrent session. Safe to call any time.
    pub(crate) fn apply_download_cap(&mut self) {
        let cap = self.session_download_cap();
        self.manager.set_download_limit_bps(cap);
        log(
            "torrent",
            match cap {
                Some(bps) => format!("session download cap = {} B/s", bps),
                None => "session download cap = none".to_string(),
            },
        );
    }

    /// Enter playback mode for the video about to play.
    pub(crate) fn playback_downloads_started(&mut self, torrent_id: &str, file_index: usize) {
        if !self.state.settings.auto_download_management {
            self.apply_download_cap();
            return;
        }
        let target = (torrent_id.to_string(), file_index);
        if self.playback_downloads.playing.as_ref() == Some(&target) {
            // Same video: nothing to undo or redo.
            self.apply_download_cap();
            return;
        }
        if self.playback_downloads.playing.is_some() {
            // Switching straight from one video to another (an episode, say):
            // drop the previous target's automatic state first.
            self.leave_playback_downloads();
        }
        log(
            "torrent",
            format!("playback downloads start id={torrent_id} file={file_index}"),
        );
        self.playback_downloads.playing = Some(target);
        self.remember_priority(torrent_id, PLAYBACK_PRIORITY);
        self.set_torrent_priority(torrent_id, PLAYBACK_PRIORITY);
        self.prefetch_next_episode(torrent_id, file_index);
        self.pause_unrelated_downloads();
        self.apply_download_cap();
        self.enforce_queue();
    }

    /// Leave playback mode: restore the cap, the priorities and the paused
    /// downloads this mode took over.
    pub(crate) fn playback_downloads_stopped(&mut self) {
        if self.playback_downloads.playing.is_none()
            && self.playback_downloads.prefetch.is_none()
            && self.playback_downloads.paused.is_empty()
            && self.playback_downloads.priorities.is_empty()
        {
            self.apply_download_cap();
            return;
        }
        log("torrent", "playback downloads stop");
        self.leave_playback_downloads();
        self.apply_download_cap();
        self.enforce_queue();
    }

    /// React to automatic management being enabled or disabled while playing.
    pub(crate) fn refresh_automatic_downloads(&mut self) {
        if self.state.settings.auto_download_management {
            if let Some((torrent_id, file_index)) = self.playback_downloads.playing.clone() {
                let target = (torrent_id.clone(), file_index);
                self.playback_downloads.playing = None;
                self.playback_downloads_started(&target.0, target.1);
            } else {
                self.apply_download_cap();
            }
        } else {
            self.playback_downloads_stopped();
        }
    }

    /// Called with fresh torrent stats: promote the next episode once the video
    /// being watched has downloaded in full.
    pub(crate) fn playback_downloads_tick(&mut self) {
        if !self.playback_downloads_active() {
            return;
        }
        let Some((torrent_id, file_index)) = self.playback_downloads.playing.clone() else {
            return;
        };
        if !self.manager.is_file_complete(&torrent_id, file_index) {
            return;
        }
        let Some((next_torrent, next_file)) = self.playback_downloads.prefetch.clone() else {
            return;
        };
        if self.manager.is_file_complete(&next_torrent, next_file) {
            return;
        }
        log(
            "torrent",
            format!(
                "playback promote id={next_torrent} file={next_file} (id={torrent_id} file={file_index} complete)"
            ),
        );
        self.promote_prefetch();
    }

    /// Give the prefetched episode the highest queue priority: the watched
    /// episode is on disk, so the background one is next in line.
    fn promote_prefetch(&mut self) {
        let Some((next_torrent, _)) = self.playback_downloads.prefetch.clone() else {
            return;
        };
        let playing_same_torrent = self
            .playback_downloads
            .playing
            .as_ref()
            .is_some_and(|(id, _)| id == &next_torrent);
        if playing_same_torrent {
            // Nothing to promote: the season pack is already the top download.
            return;
        }
        self.remember_priority(&next_torrent, PLAYBACK_PRIORITY);
        self.set_torrent_priority(&next_torrent, PLAYBACK_PRIORITY);
    }

    fn leave_playback_downloads(&mut self) {
        self.playback_downloads.playing = None;
        self.playback_downloads.prefetch = None;
        for (torrent_id, original, applied) in
            std::mem::take(&mut self.playback_downloads.priorities)
        {
            // A priority the user changed while playback was running wins over
            // the value from before playback.
            let still_ours = self
                .state
                .torrent(&torrent_id)
                .map(|view| view.priority == applied)
                .unwrap_or(false);
            if still_ours {
                self.set_torrent_priority(&torrent_id, original);
            }
        }
        let paused = std::mem::take(&mut self.playback_downloads.paused);
        for torrent_id in paused {
            // A torrent the user paused meanwhile stays paused, and one they
            // already resumed is left alone.
            let still_paused = self
                .state
                .torrent(&torrent_id)
                .map(|view| view.status == TorrentStatus::Paused)
                .unwrap_or(false);
            if still_paused {
                self.resume_download(&torrent_id);
            }
        }
    }

    /// Remember a torrent's priority before automatic management replaces it.
    fn remember_priority(&mut self, torrent_id: &str, applied: i64) {
        if self
            .playback_downloads
            .priorities
            .iter()
            .any(|(id, _, _)| id == torrent_id)
        {
            return;
        }
        if let Some(view) = self.state.torrent(torrent_id) {
            self.playback_downloads.priorities.push((
                torrent_id.to_string(),
                view.priority,
                applied,
            ));
        }
    }

    /// Pause downloads that neither the player nor the prefetch needs.
    fn pause_unrelated_downloads(&mut self) {
        let targets = self.playback_download_targets();
        let unrelated: Vec<String> = self
            .state
            .torrents
            .iter()
            .filter(|torrent| torrent.status == TorrentStatus::Downloading)
            .map(|torrent| torrent.id.clone())
            .filter(|id| !targets.contains(id))
            .collect();
        for torrent_id in unrelated {
            if self.playback_downloads.paused.contains(&torrent_id) {
                continue;
            }
            log(
                "torrent",
                format!("playback pause unrelated id={torrent_id}"),
            );
            self.playback_downloads.paused.push(torrent_id.clone());
            self.pause_download(&torrent_id);
        }
    }

    /// Let only the immediately following episode download in the background.
    ///
    /// Same torrent (a season pack): select its file so the engine fetches it.
    /// Another torrent: select the file and queue it. Never more than one, and
    /// never one that is already complete.
    fn prefetch_next_episode(&mut self, torrent_id: &str, file_index: usize) {
        let Some((next_torrent, next_file)) = self.next_episode(torrent_id, file_index) else {
            log(
                "torrent",
                format!(
                    "playback prefetch: no next episode after id={torrent_id} file={file_index}"
                ),
            );
            return;
        };
        if self.manager.is_file_complete(&next_torrent, next_file) {
            log(
                "torrent",
                format!("playback prefetch skip id={next_torrent} file={next_file} (complete)"),
            );
            return;
        }
        let Some(view) = self.state.torrent(&next_torrent).cloned() else {
            return;
        };
        let mut selection = view.selected_file_indices();
        if !selection.contains(&next_file) {
            selection.push(next_file);
            selection.sort_unstable();
            self.apply_file_selection(
                &next_torrent,
                selection,
                view.selected_file.or(Some(next_file)),
            );
        }
        log(
            "torrent",
            format!("playback prefetch id={next_torrent} file={next_file}"),
        );
        self.playback_downloads.prefetch = Some((next_torrent.clone(), next_file));
        if next_torrent == torrent_id {
            // Same torrent (a season pack): selecting the file is all it takes,
            // and the torrent keeps the priority of the episode being watched.
            return;
        }
        self.remember_priority(&next_torrent, PREFETCH_PRIORITY);
        self.set_torrent_priority(&next_torrent, PREFETCH_PRIORITY);
        let status = self.state.torrent(&next_torrent).map(|view| view.status);
        match status {
            Some(TorrentStatus::Paused) | Some(TorrentStatus::Queued) => {
                if self.state.settings.resume_downloads_on_start {
                    self.resume_download(&next_torrent);
                }
            }
            Some(TorrentStatus::AwaitingSelection) => self.resume_download(&next_torrent),
            _ => {}
        }
    }

    /// The episode after `(torrent_id, file_index)`, from the series playlist
    /// when the library knows the series, otherwise the next video file of the
    /// same torrent.
    fn next_episode(&self, torrent_id: &str, file_index: usize) -> Option<(String, usize)> {
        let items = &self.state.media_items;
        let current = items.iter().find(|item| {
            item.torrent_id == torrent_id && item.video.torrent_file_index == file_index
        });
        if let Some(current) = current {
            let playlist = crate::media::model::series_playlist(items, current);
            if let Some(index) = playlist.iter().position(|item| item.id == current.id)
                && let Some(next) = playlist.get(index + 1)
            {
                return Some((next.torrent_id.clone(), next.video.torrent_file_index));
            }
        }
        let view = self.state.torrent(torrent_id)?;
        let mut videos: Vec<usize> = view
            .files
            .iter()
            .filter(|file| file.is_video)
            .map(|file| file.file_index)
            .collect();
        videos.sort_unstable();
        let position = videos.iter().position(|index| *index == file_index)?;
        videos
            .get(position + 1)
            .map(|next| (torrent_id.to_string(), *next))
    }
}

/// Queue priority for the video being watched.
const PLAYBACK_PRIORITY: i64 = 9;
/// Queue priority for the episode downloading in the background.
const PREFETCH_PRIORITY: i64 = 0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::state::{DownloadStats, TorrentFileEntry};

    fn coordinator() -> (AppCoordinator, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let coordinator =
            AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
                .unwrap();
        (coordinator, tmp)
    }

    fn torrent(id: &str, status: TorrentStatus, priority: i64, files: usize) -> TorrentView {
        TorrentView {
            id: id.to_string(),
            info_hash: format!("{id:0>40}"),
            name: format!("Torrent {id}"),
            source_reference: format!("magnet:?xt=urn:btih:{id:0>40}"),
            source_engine: None,
            download_dir: std::env::temp_dir(),
            status,
            priority,
            files: (0..files)
                .map(|index| TorrentFileEntry {
                    file_index: index,
                    relative_path: format!("{id}/episode{index}.mkv"),
                    size: 1024,
                    selected: index == 0,
                    is_video: true,
                })
                .collect(),
            selected_file: Some(0),
            stats: DownloadStats::default(),
            error: None,
            added_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn idle_cap_is_the_low_priority_limit_and_playing_lifts_it() {
        let (mut coordinator, _tmp) = coordinator();
        coordinator.state_mut().settings.auto_download_management = true;
        coordinator
            .state_mut()
            .settings
            .low_priority_download_limit_kbps = Some(500);
        coordinator.apply_download_cap();
        assert_eq!(
            coordinator.manager.download_limit_bps(),
            Some(500 * 1024),
            "idle sessions run at the configured low-priority limit"
        );

        coordinator.state_mut().torrents = vec![
            torrent("a", TorrentStatus::Downloading, 0, 2),
            torrent("b", TorrentStatus::Downloading, 0, 2),
        ];
        coordinator.playback_downloads_started("a", 0);

        assert_eq!(
            coordinator.manager.download_limit_bps(),
            None,
            "playback lifts the session cap"
        );
        let playing = coordinator.state().torrent("a").unwrap();
        assert_eq!(playing.priority, PLAYBACK_PRIORITY);
        assert!(
            coordinator
                .playback_downloads
                .paused
                .contains(&"b".to_string()),
            "unrelated downloads are paused while a video plays"
        );

        coordinator.playback_downloads_stopped();
        assert_eq!(
            coordinator.manager.download_limit_bps(),
            Some(500 * 1024),
            "leaving playback restores the idle cap"
        );
        assert_eq!(
            coordinator.state().torrent("a").unwrap().priority,
            0,
            "the user's priority is restored"
        );
        assert!(
            !coordinator
                .playback_downloads
                .paused
                .contains(&"b".to_string()),
            "the pause bookkeeping is cleared"
        );
    }

    #[test]
    fn automatic_management_off_leaves_the_user_limit_and_downloads_alone() {
        let (mut coordinator, _tmp) = coordinator();
        coordinator.state_mut().settings.auto_download_management = false;
        coordinator.state_mut().settings.download_speed_limit_kbps = Some(100);
        coordinator
            .state_mut()
            .settings
            .low_priority_download_limit_kbps = Some(500);
        coordinator.apply_download_cap();
        coordinator.state_mut().torrents = vec![
            torrent("a", TorrentStatus::Downloading, 4, 2),
            torrent("b", TorrentStatus::Downloading, 0, 2),
        ];

        coordinator.playback_downloads_started("a", 0);

        assert_eq!(
            coordinator.manager.download_limit_bps(),
            Some(100 * 1024),
            "the user's own limit still applies with the feature off"
        );
        assert_eq!(coordinator.state().torrent("a").unwrap().priority, 4);
        assert_eq!(
            coordinator.state().torrent("b").unwrap().status,
            TorrentStatus::Downloading,
            "nothing is paused with the feature off"
        );
        assert!(!coordinator.playback_downloads_active());
    }

    #[test]
    fn only_the_next_episode_is_prefetched_and_then_promoted() {
        let (mut coordinator, _tmp) = coordinator();
        coordinator.state_mut().settings.auto_download_management = true;
        coordinator.state_mut().torrents = vec![torrent("pack", TorrentStatus::Downloading, 0, 4)];

        coordinator.playback_downloads_started("pack", 0);

        assert_eq!(
            coordinator.playback_downloads.prefetch,
            Some(("pack".to_string(), 1)),
            "exactly the following episode is prefetched"
        );
        assert_eq!(coordinator.playback_download_targets().len(), 1);
        assert_eq!(
            coordinator.state().torrent("pack").unwrap().priority,
            PLAYBACK_PRIORITY
        );

        // Completing the watched episode promotes the prefetched one.
        coordinator.promote_prefetch();
        assert_eq!(
            coordinator.state().torrent("pack").unwrap().priority,
            PLAYBACK_PRIORITY
        );
        coordinator.playback_downloads_stopped();
        assert_eq!(
            coordinator.playback_downloads.prefetch, None,
            "leaving playback forgets the prefetch"
        );
    }

    #[test]
    fn a_priority_changed_during_playback_is_kept() {
        let (mut coordinator, _tmp) = coordinator();
        coordinator.state_mut().settings.auto_download_management = true;
        coordinator.state_mut().torrents = vec![torrent("a", TorrentStatus::Downloading, 2, 2)];

        coordinator.playback_downloads_started("a", 0);
        assert_eq!(coordinator.state().torrent("a").unwrap().priority, 9);

        // The user lowers the priority by hand while the video plays.
        coordinator.set_torrent_priority("a", 3);
        coordinator.playback_downloads_stopped();
        assert_eq!(
            coordinator.state().torrent("a").unwrap().priority,
            3,
            "a manual change made during playback is not overwritten on exit"
        );
    }

    #[test]
    fn a_manually_resumed_torrent_is_not_paused_again_on_exit() {
        let (mut coordinator, _tmp) = coordinator();
        coordinator.state_mut().settings.auto_download_management = true;
        coordinator.state_mut().torrents = vec![
            torrent("a", TorrentStatus::Downloading, 0, 2),
            torrent("b", TorrentStatus::Downloading, 0, 2),
        ];
        coordinator.playback_downloads_started("a", 0);
        assert!(
            coordinator
                .playback_downloads
                .paused
                .contains(&"b".to_string())
        );

        // The user resumes the paused torrent by hand mid-playback.
        coordinator.state_mut().torrent_mut("b").unwrap().status = TorrentStatus::Downloading;
        coordinator.playback_downloads_stopped();
        assert_eq!(
            coordinator.state().torrent("b").unwrap().status,
            TorrentStatus::Downloading,
            "a torrent the user resumed is left running"
        );
        assert!(coordinator.playback_downloads.paused.is_empty());
    }
}
