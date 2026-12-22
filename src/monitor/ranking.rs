//! Global session ranking sourced from the real PresentMon session files.
use super::*;

const MIN_SESSION_SECONDS: u64 = 30;

#[derive(Clone, Debug)]
pub(super) struct Ranking {
    pub rank: usize,
    pub total: usize,

    pub score: f64,
    pub top_score: f64,
    pub fps_average: f64,
    pub top_fps_average: f64,
    pub used_fallback: bool,
    pub leader: Session,

}

#[derive(Clone, Debug)]
pub(super) struct ScoredSession {
    pub session: Session,
    pub score: f64,
    pub used_fallback: bool,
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

#[derive(Default, Clone, Debug)]
pub(super) struct Board {
    pub rows: Vec<ScoredSession>,
    pub best: Vec<usize>,
    pub worst: Vec<usize>,
    pub excluded: Vec<Session>,
}

impl Board {
    pub fn load(root: &Path, vendor: &str) -> Result<Self> {
        let mut board = Self::default();
        // The dashboard also compares machines. The hardware panel still uses one vendor.
        let vendors:&[&str]=if vendor=="ALL"{&["AMD","NVIDIA","INTEL","UNKNOWN"]}else{std::slice::from_ref(&vendor)};
        for &vendor in vendors {
        for session in sessions_from_store(root, vendor)? {
            if session.gpu_vendor != vendor { continue; }
            if let Some((score, used_fallback)) = score(&session).filter(|_| vendor!="UNKNOWN" && session.duration_seconds >= MIN_SESSION_SECONDS) {
                board.rows.push(ScoredSession {session, score, used_fallback});
            } else {
                board.excluded.push(session);
            }
        }
        }
        board.rows.sort_by(|a,b| b.score.total_cmp(&a.score)
            .then_with(|| a.session.timestamp.cmp(&b.session.timestamp))
            .then_with(|| a.session.session_id.cmp(&b.session.session_id))
            .then_with(|| a.session.project_id.cmp(&b.session.project_id)));
        let mut seen = std::collections::HashSet::new();
        for (idx,row) in board.rows.iter().enumerate() {
            if seen.insert(&row.session.project_id) { board.best.push(idx); }
        }
        seen.clear();
        for (idx,row) in board.rows.iter().enumerate().rev() {
            if seen.insert(&row.session.project_id) { board.worst.push(idx); }
        }
        Ok(board)
    }
    pub fn top(&self) -> &[usize] { &self.best[..self.best.len().min(10)] }
}

#[cfg(test)]
pub(super) fn calculate(root: &Path, current: &Session) -> Result<Option<Ranking>> {
    let board = Board::load(root, &current.gpu_vendor)?;
    Ok(summary(&board,&current.project_id))
}
pub(super) fn summary(board:&Board,project:&str)->Option<Ranking>{
    let rank_index=board.best.iter().position(|&i|board.rows[i].session.project_id==project)?;
    let leader = &board.rows[board.best[0]];
    let current_entry = &board.rows[board.best[rank_index]];
    let total = board.best.len();
    let rank = rank_index + 1;

    Some(Ranking {
        rank,
        total,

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

    })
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
            &Session { project_id: "jaxe".into(), ..session(2, "AMD", 60.0, None, 90) },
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

        assert!((result.score - 46.0).abs() < f64::EPSILON);
        assert_eq!(result.top_fps_average, 60.0);
        assert!(result.leader.metrics.fps_1_percent_low.is_none());
    }

    #[test]
    fn one_project_has_one_rank_even_after_fifteen_runs() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 1..=15 {
            storage::commit(tmp.path(), &session(i, "AMD", 100. - i as f64, None, 60), 100).unwrap();
        }
        let current = session(15,"AMD",85.,None,60);
        let r = calculate(tmp.path(), &current).unwrap().unwrap();
        assert_eq!((r.total, r.rank, r.score), (1, 1, 99.));
        let b = Board::load(tmp.path(),"AMD").unwrap();
        assert_eq!((b.rows.len(), b.top(), &b.worst[..]), (15, &[0][..], &[14][..]));
    }

    #[test]
    fn top_ten_and_worst_select_opposite_extremes_by_project() {
        let tmp = tempfile::tempdir().unwrap();
        for i in 1..=12 {
            for j in 0..=1 {
                let mut s = session(i*2+j, "AMD", (i+50*j) as f64, None, 60);
                s.project_id = HomeProjectCard::ALL[i as usize - 1].memory_filter_id().to_owned();
                storage::commit(tmp.path(), &s, 100).unwrap();
            }
        }
        let b = Board::load(tmp.path(),"AMD").unwrap();
        assert_eq!((b.best.len(),b.top().len(),b.worst.len()),(12,10,12));
        assert_eq!(b.rows[b.top()[9]].score,53.);
        assert_eq!(b.rows[b.worst[0]].score,1.);
        assert_eq!(b.rows[b.worst[11]].score,12.);
    }

    #[test]
    fn one_session_has_rank_one() {
        let temp = tempfile::tempdir().expect("temporary directory");
        let current = session(1, "AMD", 35.0, None, MIN_SESSION_SECONDS);
        storage::commit(temp.path(), &current, 100).expect("save current session");
        let result = calculate(temp.path(), &current)
            .expect("calculate ranking")
            .expect("current session should be ranked");
        assert_eq!((result.rank, result.total), (1, 1));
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
