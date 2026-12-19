//! Global session ranking sourced from the real PresentMon session files.
use super::*;

const MIN_SESSION_SECONDS: u64 = 30;

#[derive(Clone, Debug)]
pub(super) struct Ranking {
    pub rank: usize,
    pub total: usize,
    pub top_percent: usize,
    pub score: f64,
    pub top_score: f64,
    pub fps_average: f64,
    pub top_fps_average: f64,
    pub used_fallback: bool,
    pub leader: Session,
    pub top_five: Arc<Vec<Session>>,
}

struct ScoredSession {
    session: Session,
    score: f64,
    used_fallback: bool,
}

fn score(session: &Session) -> Option<(f64, bool)> {
    let average = session
        .metrics
        .fps_average
        .filter(|value| value.is_finite() && *value > 0.0)?;
    let low = session
        .metrics
        .fps_1_percent_low
        .filter(|value| value.is_finite() && *value > 0.0);
    Some(match low {
        Some(low) => (0.6 * average + 0.4 * low, false),
        None => (average, true),
    })
}

fn sessions_from_store(root: &Path, vendor_name: &str) -> Result<Vec<Session>> {
    let mut sessions = Vec::new();
    let vendors = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(sessions),
        Err(error) => return Err(error.into()),
    };

    for vendor_entry in vendors {
        let vendor_path = vendor_entry?.path();
        if vendor_path.file_name().and_then(|v| v.to_str()) != Some(vendor_name) || !vendor_path.is_dir() {
            continue;
        }
        for file_entry in fs::read_dir(&vendor_path)? {
            let file = file_entry?.path();
            if file.extension().and_then(|extension| extension.to_str()) != Some("json") {
                continue;
            }
            sessions.extend(
                storage::load(&file)
                    .with_context(|| format!("Não foi possível ler {}", file.display()))?,
            );
        }
    }
    Ok(sessions)
}

/// Calculates the current session's position only against sessions from the same GPU vendor.
/// Unknown vendors are excluded rather than creating a misleading cross-vendor comparison.
pub(super) fn calculate(root: &Path, current: &Session) -> Result<Option<Ranking>> {
    if current.gpu_vendor == "UNKNOWN" {
        return Ok(None);
    }
    let mut scored = Vec::new();
    for session in sessions_from_store(root, &current.gpu_vendor)? {
        if session.gpu_vendor != current.gpu_vendor || session.duration_seconds < MIN_SESSION_SECONDS {
            continue;
        }
        if let Some((value, used_fallback)) = score(&session) {
            scored.push(ScoredSession {
                session,
                score: value,
                used_fallback,
            });
        }
    }

    scored.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.session.timestamp.cmp(&right.session.timestamp))
            .then_with(|| left.session.session_id.cmp(&right.session.session_id))
    });
    let Some(rank_index) = scored
        .iter()
        .position(|entry| entry.session.session_id == current.session_id)
    else {
        return Ok(None);
    };
    let Some(leader) = scored.first() else {
        return Ok(None);
    };
    let current_entry = &scored[rank_index];
    let total = scored.len();
    let rank = rank_index + 1;

    Ok(Some(Ranking {
        rank,
        total,
        top_percent: rank.saturating_mul(100).div_ceil(total),
        score: current_entry.score,
        top_score: leader.score,
        fps_average: current_entry
            .session
            .metrics
            .fps_average
            .unwrap_or_default(),
        top_fps_average: leader
            .session
            .metrics
            .fps_average
            .unwrap_or_default(),
        used_fallback: current_entry.used_fallback,
        leader: leader.session.clone(),
        top_five: Arc::new(scored.iter().take(5).map(|e| e.session.clone()).collect()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: i64, vendor: &str, average: f64, low: Option<f64>, duration: u64) -> Session {
        Session {
            session_id: id.to_string(),
            timestamp: chrono::DateTime::from_timestamp(id, 0)
                .unwrap_or_else(chrono::Utc::now),
            runnerauto_version: "test".into(),
            project_id: "vodka".into(),
            project_name: "VODKA".into(),
            project_version: "v1".into(),
            gpu_vendor: vendor.into(),
            gpu: Some(format!("{vendor} adapter")),
            driver_version: None,
            profile: serde_json::Value::Null,
            process_id: 1,
            capture_source: "PresentMon 2.3.1 / ETW".into(),
            capture_status: "completed".into(),
            duration_seconds: duration,
            metrics: metrics::Metrics {
                fps_average: Some(average),
                fps_1_percent_low: low,
                ..Default::default()
            },
        }
    }

    #[test]
    fn ranks_only_the_same_vendor_and_uses_fps_fallback() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let root = temp.path();
        let current = session(1, "AMD", 50.0, Some(40.0), 90);
        storage::commit(root, &current, 100).expect("save current session");
        storage::commit(
            root,
            &session(2, "AMD", 60.0, None, 90),
            100,
        )
        .expect("save fallback session");
        storage::commit(
            root,
            &session(3, "NVIDIA", 200.0, Some(180.0), 90),
            100,
        )
        .expect("save other vendor session");
        storage::commit(
            root,
            &session(4, "AMD", 400.0, Some(300.0), 15),
            100,
        )
        .expect("save short session");

        let result = calculate(root, &current)
            .expect("calculate ranking")
            .expect("current session should be ranked");
        assert_eq!(result.rank, 2);
        assert_eq!(result.total, 2);
        assert_eq!(result.top_percent, 100);
        assert!((result.score - 46.0).abs() < f64::EPSILON);
        assert_eq!(result.top_fps_average, 60.0);
        assert!(result.leader.metrics.fps_1_percent_low.is_none());
    }

    #[test]
    fn five_best_are_sorted_and_capped() {
        let tmp = tempfile::tempdir().expect("test directory");
        let mut current = session(1, "AMD", 10.0, None, 60);
        for i in 1..=7 {
            current = session(i, "AMD", i as f64 * 10.0, None, 60);
            storage::commit(tmp.path(), &current, 100).expect("save");
        }
        let r = calculate(tmp.path(), &current).expect("read").expect("rank");
        assert_eq!((r.total, r.rank, r.top_five.len()), (7, 1, 5));
        assert_eq!(r.top_five[4].metrics.fps_average, Some(30.0));
    }

    #[test]
    fn one_session_has_rank_one_and_one_hundred_percent() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let current = session(1, "AMD", 35.0, None, MIN_SESSION_SECONDS);
        storage::commit(temp.path(), &current, 100).expect("save current session");
        let result = calculate(temp.path(), &current)
            .expect("calculate ranking")
            .expect("current session should be ranked");
        assert_eq!((result.rank, result.total, result.top_percent), (1, 1, 100));
        assert!(result.used_fallback);
    }

    #[test]
    fn unknown_gpu_vendor_is_not_ranked() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let current = session(1, "UNKNOWN", 35.0, Some(20.0), 90);
        assert!(calculate(temp.path(), &current)
            .expect("unknown vendor should not fail")
            .is_none());
    }
}
