//! Present intervals, never a sum of FPS values across swap chains.
use super::*;
use std::collections::{BTreeMap, HashSet};

pub(super) const MIN_INTERVALS_FOR_ONE_PERCENT_LOW: u64 = 100;
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Metrics {
    pub fps_average: Option<f64>,
    pub fps_max: Option<f64>,
    pub fps_1_percent_low: Option<f64>,
    pub frametime_average_ms: Option<f64>,
    /// Recorded peak frametime in each 100 ms bucket of the last ~31.5 s.
    /// Older histories and title-only Linux sources have no samples.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub frametime_tail_ms: Vec<(u64, f64)>,
    pub ram_peak_mb: Option<f64>,
    pub vram_peak_mb: Option<f64>,
    pub ram_total_mb: Option<f64>,
    pub vram_total_mb: Option<f64>,
    pub intervals: u64,
}
#[derive(Default)]
pub(super) struct Stream {
    // Peak in each 100 ms column. Keep this separate from the statistics.
    columns_ms: VecDeque<(u64, f64)>,
    n: u64,
    ms: f64,
    bins: BTreeMap<u32, (u64, f64)>,
    window: f64,
    count: u64,
    peak: Option<f64>,
    pub(super) recent: Option<f64>,
}
impl Stream {
    pub(super) fn push(&mut self, x: f64) {
        self.n += 1;
        self.ms += x;
        let slot = (self.ms / 100.) as u64;
        match self.columns_ms.back_mut() {
            Some((i, peak)) if *i == slot => *peak = peak.max(x),
            _ => self.columns_ms.push_back((slot, x)),
        }
        while self
            .columns_ms
            .front()
            .is_some_and(|(i, _)| slot.saturating_sub(*i) > 315)
        {
            self.columns_ms.pop_front();
        }
        // 0.1 ms through 1 second, 100 ms thereafter, bounded even after a long pause.
        let key = if x <= 1000. {
            (x * 10.).round().max(1.) as u32
        } else {
            10000 + (x / 100.).round().min(6000.) as u32
        };
        let bin = self.bins.entry(key).or_default();
        bin.0 += 1;
        bin.1 += x;
        self.window += x;
        self.count += 1;
        if self.window >= 1000. {
            let fps = 1000. * self.count as f64 / self.window;
            self.peak = Some(self.peak.unwrap_or(0.).max(fps));
            self.recent = Some(fps);
            self.count = 0;
            self.window = 0.;
        }
    }
    #[cfg(target_os = "linux")]
    pub(super) fn duration_seconds(&self) -> u64 {
        (self.ms / 1000.) as u64
    }
    pub(super) fn graph(&self) -> VecDeque<(Instant, f64)> {
        let now = Instant::now();
        self.columns_ms
            .iter()
            .filter_map(|&(slot, peak)| {
                now.checked_sub(Duration::from_millis(
                    (self.ms as u64).saturating_sub(slot * 100),
                ))
                .map(|t| (t, peak))
            })
            .collect()
    }
    pub(super) fn metrics(&self) -> Metrics {
        let mut low = None;
        if self.n >= MIN_INTERVALS_FOR_ONE_PERCENT_LOW {
            let k = self.n.div_ceil(100);
            let mut left = k;
            let mut total = 0.;
            for &(n, sum) in self.bins.values().rev() {
                let t = sum / n as f64;
                total += t * left.min(n) as f64;
                left = left.saturating_sub(n);
                if left == 0 {
                    break;
                }
            }
            low = Some(1000. * k as f64 / total);
        }
        Metrics {
            fps_average: Some(1000. * self.n as f64 / self.ms),
            fps_max: self.peak,
            fps_1_percent_low: low,
            frametime_average_ms: Some(self.ms / self.n as f64),
            frametime_tail_ms: self.columns_ms.iter().copied().collect(),
            intervals: self.n,
            ..Default::default()
        }
    }
}
#[derive(Default)]
pub(super) struct Feed {
    pub allowed: HashSet<u32>,
    columns: Option<[usize; 3]>,
    streams: BTreeMap<(u32, u64), Stream>,
}
impl Feed {
    pub fn line(&mut self, s: &str) {
        let fields = s.trim().split(',');
        if self.columns.is_none() || s.starts_with("Application,") {
            let pos = |name: &str| {
                fields
                    .clone()
                    .position(|v| v.trim_matches('"').eq_ignore_ascii_case(name))
            };
            if let (Some(a), Some(b), Some(c)) = (
                pos("ProcessID"),
                pos("SwapChainAddress"),
                pos("MsBetweenPresents"),
            ) {
                self.columns = Some([a, b, c]);
            }
            return;
        }
        let [a, b, c] = self.columns.unwrap();
        let get = |i| fields.clone().nth(i).map(|v| v.trim_matches('"'));
        let Some(pid) = get(a).and_then(|s| s.parse::<u32>().ok()) else {
            return;
        };
        if !self.allowed.contains(&pid) {
            return;
        }
        let Some(swap) = get(b).and_then(|s| {
            u64::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).ok()
        }) else {
            return;
        };
        let Some(ms) = get(c)
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite() && *x > 0.)
        else {
            return;
        };
        if self.streams.len() < 32 || self.streams.contains_key(&(pid, swap)) {
            self.streams.entry((pid, swap)).or_default().push(ms);
        }
    }
    pub fn graph(&self) -> VecDeque<(Instant, f64)> {
        self.streams
            .values()
            .filter(|s| s.ms >= 1000. && s.n >= 2)
            .max_by_key(|s| s.n)
            .map(Stream::graph)
            .unwrap_or_default()
    }
    pub fn sample(&mut self) -> Option<(u32, Metrics, Option<f64>)> {
        let (&(pid, _), s) = self
            .streams
            .iter_mut()
            .filter(|(_, s)| s.ms >= 1000. && s.n >= 2)
            .max_by_key(|(_, s)| s.n)?;
        Some((pid, s.metrics(), s.recent.take()))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_and_weighted() {
        let mut f = Feed::default();
        f.allowed.insert(7);
        f.line("Application,ProcessID,SwapChainAddress,MsBetweenPresents");
        for _ in 0..99 {
            f.line("a,7,0x1,10");
            f.line("b,9,0x2,30");
        }
        for s in ["a,7,0x1,NaN", "a,7,0x1,0", "a,7,0x2,50", "a,7,0x1,50"] {
            f.line(s)
        }
        let (pid, m, _) = f.sample().unwrap();
        assert_eq!(pid, 7);
        assert_eq!(m.intervals, 100);
        assert_eq!(m.fps_1_percent_low, Some(20.));
        assert_eq!(m.frametime_average_ms, Some(10.4));
        assert_eq!(m.fps_max, Some(100000. / 1040.));
    }
    #[test]
    fn frametime_tail_is_measured_and_bounded() {
        let mut s = Stream::default();
        for _ in 0..4000 { s.push(20.); }
        s.push(47.);
        let m = s.metrics();
        assert!(m.frametime_tail_ms.len() <= 316);
        assert_eq!(m.frametime_tail_ms.last().unwrap().1, 47.);
        assert!(m.frametime_tail_ms.windows(2).all(|p| p[0].0 < p[1].0));
        let decoded: Metrics = serde_json::from_str(r#"{"fps_average":60.0}"#).unwrap();
        assert!(decoded.frametime_tail_ms.is_empty());
    }
    #[test]
    fn actual_v1_layout_and_dominant_swapchain() {
        let mut f = Feed::default();
        f.allowed.insert(101);
        f.line("Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,Dropped,TimeInSeconds,msInPresentAPI,msBetweenPresents");
        for _ in 0..60 {
            f.line("game.exe,101,0x0000000000000ABF,DXGI,0,0,0,1.0,0.1,20.00");
        }
        for _ in 0..20 {
            f.line("game.exe,101,0x0000000000000ABC,DXGI,0,0,0,1.0,0.1,60.00");
        }
        let (_, m, live) = f.sample().unwrap();
        assert_eq!(m.fps_average, Some(50.));
        assert_eq!(live, Some(50.));
        assert_eq!(f.sample().unwrap().2, None);
    }
    #[test]
    fn one_percent_low_requires_one_hundred_intervals() {
        let mut s = Stream::default();
        for _ in 0..(MIN_INTERVALS_FOR_ONE_PERCENT_LOW - 1) {
            s.push(20.);
        }
        assert!(s.metrics().fps_1_percent_low.is_none());
        s.push(20.);
        assert!(s.metrics().fps_1_percent_low.is_some());
    }

    #[test]
    fn legacy_metrics_without_capacity_fields_still_load() {
        let legacy = r#"{
            "fps_average": 60.0,
            "fps_max": 70.0,
            "fps_1_percent_low": 40.0,
            "frametime_average_ms": 16.0,
            "ram_peak_mb": 1024.0,
            "vram_peak_mb": 2048.0,
            "intervals": 100
        }"#;
        let metrics: Metrics =
            serde_json::from_str(legacy).expect("legacy metrics should deserialize");
        assert_eq!(metrics.fps_average, Some(60.0));
        assert!(metrics.ram_total_mb.is_none());
        assert!(metrics.vram_total_mb.is_none());
    }

    #[test]
    fn insufficient() {
        let mut s = Stream::default();
        s.push(20.);
        assert!(s.metrics().fps_max.is_none() && s.metrics().fps_1_percent_low.is_none());
    }
}

#[cfg(test)]
#[test]
fn replay_frame_samples() {
    let mut feed = Feed::default();
    feed.allowed.insert(77);
    feed.line("Application,ProcessID,SwapChainAddress,MsBetweenPresents");
    let seconds = std::env::var("RUNNERAUTO_REPLAY_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(2)
        .clamp(2, 86400);
    for second in 1..=seconds {
        for _ in 0..60 {
            feed.line(std::hint::black_box("game.exe,77,0x1,16.66667"));
            feed.line(std::hint::black_box("other.exe,11,0x2,16.66667"));
        }
        let (pid, m, _) = feed.sample().unwrap();
        assert_eq!(pid, 77);
        assert_eq!(m.intervals, second * 60);
        assert!((m.fps_average.unwrap() - 60.).abs() < 0.01);
    }
}

#[test]
fn graph_retains_one_frame_spike_only_on_selected_swapchain() {
    let mut f = Feed::default();
    f.allowed.insert(10);
    f.line("Application,ProcessID,SwapChainAddress,MsBetweenPresents");
    for _ in 0..6000 {
        f.line("game,10,0x1,10");
    }
    f.line("game,10,0x1,31.4");
    f.line("game,10,0x2,99.9");
    let graph = f.graph();
    assert!(graph.len() <= 316);
    assert_eq!(graph.iter().map(|p| p.1).reduce(f64::max), Some(31.4));
    assert_eq!(f.sample().unwrap().1.intervals, 6001);
}
