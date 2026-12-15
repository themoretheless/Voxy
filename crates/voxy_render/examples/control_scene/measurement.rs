//! GPU execution and physical presentation have different time bases. A
//! completed command buffer alone cannot prove that the window was shown.
use super::{DisplayTimestamps, LIMIT_NS, SAMPLES};
use serde_json::{Value, json};

fn metrics(ms: &[f64]) -> Value {
    if ms.len() != SAMPLES || ms.iter().any(|s| !s.is_finite() || *s <= 0.) {
        return json!({"passed":false});
    }
    let mut sorted = ms.to_vec();
    sorted.sort_unstable_by(f64::total_cmp);
    let p99 = sorted[(SAMPLES * 99).div_ceil(100) - 1];
    let mean = sorted.iter().sum::<f64>() / SAMPLES as f64;
    let limit = LIMIT_NS as f64 / 1e6;
    json!({
        "samples_ms":ms, "p99_ms":p99, "mean_ms":mean, "max_ms":sorted.last(),
        "passed":p99 <= limit && mean <= limit,
    })
}

pub(super) fn summarize(gpu: &[f64], display: Option<&[Option<f64>]>) -> Value {
    let intervals = display.and_then(DisplayTimestamps::intervals_ms);
    let gpu = metrics(gpu);
    let shown = metrics(intervals.as_deref().unwrap_or_default());
    json!({
        "gpu_interval":"start of skinning compute through end of transparent pass",
        "gpu":gpu, "display":shown, "display_source":"MTLDrawable.presentedTime",
        "seconds_including_anchor":display,
        "passed":gpu["passed"]==true && shown["passed"]==true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_skipped_display_cannot_pass_on_a_fast_gpu() {
        let good = vec![5.; SAMPLES];
        let mut times: Vec<_> = (0..=SAMPLES).map(|i| Some(10. + i as f64 / 125.)).collect();
        assert_eq!(summarize(&good, Some(&times))["passed"], true);
        assert_eq!(summarize(&good, None)["passed"], false);
        assert_eq!(summarize(&good, Some(&times[1..]))["passed"], false);
        assert_eq!(summarize(&good[1..], Some(&times))["passed"], false);
        for i in [0, 2, SAMPLES] {
            let before = times[i];
            for skipped in [None, Some(0.)] {
                times[i] = skipped;
                assert_eq!(summarize(&good, Some(&times))["passed"], false);
            }
            times[i] = before;
        }
    }

    #[test]
    fn enforce_nearest_rank_and_mean_without_rounding() {
        let mut times = [5.; SAMPLES];
        times[..3].fill(9.);
        assert_eq!(metrics(&times)["passed"], true);
        times[3] = 8.331;
        assert_eq!(metrics(&times)["passed"], false);
        times[3] = 8.33;
        times[1] = 1_050.;
        assert_eq!(metrics(&times)["passed"], false);
        assert_eq!(metrics(&[1000. / 120.; SAMPLES])["passed"], false);
    }
}
