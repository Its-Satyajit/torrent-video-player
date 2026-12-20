use crate::core::state::DownloadStats;
use librqbit::{TorrentStats, TorrentStatsState};

/// Convert librqbit's engine stats into the UI-facing snapshot.
pub fn stats_to_view(stats: &TorrentStats) -> DownloadStats {
    let (engine_state, download_bps, upload_bps, peers, peers_known) = match &stats.state {
        TorrentStatsState::Initializing { paused } => (
            if *paused {
                "initializing (paused)"
            } else {
                "initializing"
            }
            .to_string(),
            0,
            0,
            0,
            0,
        ),
        TorrentStatsState::Paused => ("paused".to_string(), 0, 0, 0, 0),
        TorrentStatsState::Live => {
            if let Some(live) = &stats.live {
                let peers = &live.snapshot.peer_stats;
                (
                    "live".to_string(),
                    live.download_speed.as_bytes(),
                    live.upload_speed.as_bytes(),
                    peers.live,
                    peers.live + peers.queued + peers.connecting,
                )
            } else {
                ("live".to_string(), 0, 0, 0, 0)
            }
        }
        TorrentStatsState::Error => ("error".to_string(), 0, 0, 0, 0),
    };

    DownloadStats {
        progress_bytes: stats.progress_bytes,
        total_bytes: stats.total_bytes,
        download_bps,
        upload_bps,
        peers,
        peers_known,
        finished: stats.finished,
        engine_state,
        error: stats.error.clone(),
    }
}

/// Format a rate in bytes/sec for display.
pub fn format_rate(bytes_per_sec: u64) -> String {
    format!("{}/s", crate::core::state::format_bytes(bytes_per_sec))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rates() {
        assert_eq!(format_rate(0), "0 B/s");
        assert_eq!(format_rate(2048), "2.0 KB/s");
    }
}
