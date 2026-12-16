# Rejected runs — 120 Hz main/default display fallback

These are the **9 of 12** planned `bodycam-quality` runs that did **not** land on the requested
M27P6 160 Hz display (`--window-monitor refresh:160`). They are excluded from all 160 Hz
evidence, tables, and interval claims.

| run | arm | reported display | window | status |
|---|---|---|---|---|
| pair01-bodycam-balanced | bodycam-balanced | `Monitor #41055` 120 Hz | [3840, 2160] at [0, 78] | excluded (main/default display) |
| pair02-bodycam-balanced | bodycam-balanced | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair02-bodycam-50 | bodycam-50 | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair02-bodycam-75 | bodycam-75 | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair02-bodycam | bodycam | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair03-bodycam | bodycam | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair03-bodycam-75 | bodycam-75 | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair03-bodycam-50 | bodycam-50 | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |
| pair03-bodycam-balanced | bodycam-balanced | `Monitor #41055` 120 Hz | [1920, 1080] at [1096, 438] | excluded (main/default display) |

- `pair01-bodycam-balanced` fell back to the main display at **3840x2160** (the others at
  1920x1080), all on `Monitor #41055` at 120 Hz.
- Only `pair01-bodycam`, `pair01-bodycam-75`, and `pair01-bodycam-50` were on the M27P6
  `Monitor #10100` at 160 Hz and are retained under `../runs/`.
- The run-time tool did not yet reject display fallback when these runs were made
  (refresh/name/mixed-display validation was added afterwards); the contamination was found
  in a post-run per-run display audit. The original contaminated summary/README are kept
  here as `contaminated-original-summary.json` / `contaminated-original-README.md` for audit only.
- M27P6 is still offline; these runs cannot be rerun. The 120 Hz interval numbers in these
  runs are **not** used. Their raw CPU prepack/upload statistics are display-independent and
  are quoted separately as raw stats in the parent summary.
