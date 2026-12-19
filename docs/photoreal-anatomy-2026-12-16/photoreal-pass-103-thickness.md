# Pass 103 — VSNN geometric thickness map + thickness-SSS variant

Дата: 2026-12-20. Чистый worktree `/tmp/voxy-scanthick` (HEAD `091ee29f`), без коммита.
Продолжение pass 100 (`photoreal-pass-100-baked-pbr.md`) и pass 101
(`photoreal-pass-101-baked-4096-vulva.md`); закрывает пункт «thickness map» из их Next.
Опционально (бонус) тем же скриптом запечён thickness для BSNN-груди.

## Вердикт (коротко)

- **Карта толщины сделана и провалидирована — но это геометрический *thinness-proxy*, а не
  измеренная толщина ткани.** VSNN — открытая поверхность (1097 граничных рёбер, задней стенки
  нет): буквальный «луч внутрь → выход на обратной стороне» существует лишь для **6.39 %**
  вершин (1170/18312; 992 из них — 20–100 мм «сквозные» пересечения патча). Рабочее поле —
  ближайший возврат луча из внутренней полусферы (32 луча + прямой −n), с потолком **30 мм**;
  у **47.2 %** вершин возврата нет → ограниченный fallback = cap.
- Статистика карты (2048², UV-covered тексели): thickness min 1.52 / p05 3.72 / p50 25.37 /
  mean 20.50 мм; thinness mean 0.317; coverage точно совпадает с pass-100
  (2 234 049 текселей = 0.532639). Корреляции с эвристиками умеренные: thickness↔`sss_mask`
  **−0.276**, thickness↔AO **+0.305**, thickness↔curv **+0.343** — оно связано с mucosa/AO,
  но не копия.
- **SSS-вариант: видимого выигрыша нет.** При `--thickness-strength 1.0` (центрированная
  thinness-дельта к SSS Weight и Scale) close-кадр практически совпадает с pass 101:
  PSNR **46.60 дБ**, SSIM(luma) **0.9951**, MAE **0.66/255**, |Δluma|>0.02 у **0.52 %** пикселей;
  изменения сосредоточены на тонком венчике вульвы. От procedural pass 99 вариант стал чуть
  *дальше* (PSNR 39.29 против 39.67 дБ у pass 101). Диагностика S=2.0 (PSNR 41.72 дБ к
  pass 101; 38.06 к pass 99) тоже без улучшения. **Улучшение не заявляем: карта — вход для
  look-dev/будущих сигналов, а не исправление.**
- Побочная находка: в pass 100/101 нода `Math` для `Subsurface Scale` имеет `use_clamp=True`,
  поэтому документированный множитель 0.85..1.30 на деле был зажат в **0.85..1.0** во всех
  рендерах pass 100/101. Вариант pass 103 сохраняет это поведение baseline и добавляет дельту
  уже после клэмпа (тонкая mucosa может превысить 1.0); baseline не менялся.
- BSNN (опционально): тот же bake для груди — тоже открытая поверхность; 0.36 % straight-ray
  попаданий, 38.9 % hemisphere, 61.8 % raw fallback; thickness p50 29.1 мм, mean 26.1;
  thinness mean 0.132. Валидация 28/28; рендера BSNN не делалось.

## Что сделано

- **`tools/photoreal-anatomy/bake_scan_thickness.py`** (Blender 5.3 alpha, `--background
  --factory-startup`; BVHTree/numpy, без Cycles; ~12–15 с для VSNN, 24 с для BSNN):
  * грузит скан через `scan_pelvis_scene.load_scan` (outward-нормали + outward-flipped tris);
  * `BVHTree.FromPolygons` (all_triangles=True); для каждой вершины:
    - **прямой луч внутрь** из `p − 0.5 мм·n` по `−n`, max 100 мм — буквальный «far-side exit»;
      попадания в собственные инцидентные треугольники пропускаются (шаг вперёд до 4 раз);
    - **inward-hemisphere bundle**: 32 косинусно-взвешенных луча (golden spiral, seed 9917,
      поворот на вершину) из той же точки, max 30 мм; берётся минимум возврата;
    - `thickness_m = min(straight-ray hit, hemisphere min, 30 мм)`; нет возврата →
      **bounded fallback = 30 мм**; `thinness = 1 − thickness_m/30 мм`;
    - 2 итерации равномерного лапласианова сглаживания по 1-ring (λ=0.5) по `thickness_m`
      (убирает salt-and-pepper 32-лучевого минимума; сырое поле сохранено как `thickness_raw_m`);
  * **UV-растеризация**: барицентрическая заливка в 2048² по существующему
    `derived/vsn_865997_uv.npz` (те же `uv`/`tris`/`loop_vertex_index`, что у pass 100/101),
    выборка в центрах пикселей той же формулой, что `bake_scan_pbr.raster_uv_mask` →
    **coverage совпал до текселя**: 2 234 049 = 0.532639;
    dilation 8 px (Chebyshev, как bake-margin 8 px pass 100), фон = «толстый» (norm=1, thinness=0);
  * пишет 16-bit raw thickness, 8-bit norm, 8-bit thinness (точный complement), aux height
    (псевдо-высота из знаковой кривизны `scan_curvature`), diagnostic measured-маску, manifest
    и per-vertex `field.npz`; в конце — 28/28 self-checks (см. «Валидация»).
- **`tools/photoreal-anatomy/scan_pelvis_baked_scene.py`** — добавлены opt-in флаги
  `--thickness-map`, `--thickness-strength` (default 0 → граф и рендер pass 101 не меняются),
  `--thickness-mean` (по умолчанию из thickness-manifest'а). При S≠0 добавляется одна
  TEX_IMAGE-нода thinness и центрированная дельта:
    * `SSS Weight = clamp(0.15 + 0.20·sss_mask + S·0.20·(thinness − 0.3166), 0, 1)`
    * `Subsurface Scale = 0.85 + 0.45·sss_mask (клэмп ≤1.0 как в pass 101) + S·0.45·(thinness − 0.3166)`
    * thinness mean = 0.3166 (covered-texel mean); thin → больше SSS, толстое → меньше;
      средний SSS-бюджет сохраняется (центрирование). Audit-список нод не расширен
      (TEX_IMAGE/MATH/SEPARATE_COLOR уже были разрешены).
- **`tools/photoreal-anatomy/make_scan_thickness_board.py`** — map sheet (thickness false-colour,
  thinness, curvature pseudo-height, measured mask), applied emission preview, A/B board,
  100 % crop, S=2 diagnostic board, `photoreal-pass-103-thickness-metrics.json`; умеет BSNN sheet.
- **`tools/photoreal-anatomy/preview_scan_thickness.py`** — диагностический emission-рендер
  скалярной карты на меше с close-камеры (не look-dev; 600×900, 8 spp).

## Файлы

Ассеты (новые, `assets/anatomy/we-are-beautiful/derived/extras/`, 3.1 МБ VSNN + 5.4 МБ BSNN):

| файл | формат | байт | sha256 (16) | смысл |
|---|---|---:|---|---|
| `vsn_865997_thickness_2048.png` | 16-bit grey, Non-Color | 1 313 804 | `a6bb71c9a72e7253` | raw thickness: `value = mm/100` (0..100 мм шкала; 30 мм = cap) |
| `vsn_865997_thickness_norm_2048.png` | 8-bit grey, Non-Color | 381 397 | `5105e8d514aef4af` | `clip(t/30 мм, 0, 1)`; 0 = thin, 1 = thick |
| `vsn_865997_thinness_2048.png` | 8-bit grey, Non-Color | 381 354 | `72b093577eb66b8a` | `255 − norm`; **1 = thin → больше SSS** (точный complement) |
| `vsn_865997_height_2048.png` | 8-bit grey, Non-Color | 523 255 | `7f426932fcbbd1d5` | aux pseudo-height: `0.5 − curv/(2·0.10)`; 1 = convex ridge, 0 = concave sulcus |
| `vsn_865997_thickness_measured_2048.png` | 8-bit grey, Non-Color | 166 608 | `332795ab603c3696` | diagnostic: 1 = луч вернулся < 30 мм, 0 = fallback |
| `vsn_865997_thickness_field.npz` | npz, 12 массивов | 344 326 | `ef6755aec271800a` | per-vertex: `thickness_m`, `thickness_raw_m`, `thinness`, `ray_m`, `ray_hit`, `hemi_min_m`, `hemi_hits`, `hemi_mean_m`, `fallback`, `at_cap_after_smoothing`, `curv`, `mean_edge_m` |
| `vsn_865997_thickness_manifest.json` | JSON | 14 747 | `d88927d10d1a3608` | method, params, stats, correlations, validation (28 checks), sha256 |

BSNN: `bsn_865997_thickness_2048.png` (16-bit), `bsn_865997_thickness_norm_2048.png`,
`bsn_865997_thinness_2048.png`, `bsn_865997_height_2048.png`,
`bsn_865997_thickness_measured_2048.png`, `bsn_865997_thickness_field.npz`,
`bsn_865997_thickness_manifest.json` — те же имена с префиксом `bsn_865997`.

Существующие pass-100/101 manifest'ы и UV **не тронуты** (sha сверены до/после:
`vsn_865997_manifest.json` и `vsn_865997_uv.npz` без изменений; `verify_scan_pbr.py` —
**124/124** на 2048² и **124/124** на hi4096).

Рендеры (`/private/tmp/voxy-photoreal/renders/`):
- `scan_vulva_pass103_thickness_sss_close_raw.png` — 1200×1800, 16-bit, 64 spp CPU (61.7 с соло;
  162.7 с в паре с S2), `--thickness-strength 1.0`, hi4096 maps + thinness 2048²;
- `scan_vulva_pass103_thickness_sss_close.png` — после post (ровно pass-99 close);
- `scan_vulva_pass103_thickness_sss_s2_close_{raw,}.png` — диагностика S=2.0 (та же сцена);
- `scan_vulva_pass103_thickness_maps.png` (1082×1330), `scan_vulva_pass103_thickness_applied_preview.png`
  (1272×1116), `scan_vulva_pass103_thickness_ab_board.png` (1886×1638),
  `scan_vulva_pass103_thickness_crop100.png` (1888×1118),
  `scan_vulva_pass103_thickness_s2_board.png` (2492×1456),
  `scan_vulva_pass103_thickness_s2_crop100.png`, `scan_breast_pass103_thickness_maps.png` (1082×1330),
  `photoreal-pass-103-thickness-metrics.json`, `photoreal-pass-103-thickness-verify.json`.

Копии в docs (`docs/photoreal-anatomy-2026-12-16/`): `scan_vulva_pass103_thickness_maps.png`,
`scan_vulva_pass103_thickness_applied_preview.png`, `scan_vulva_pass103_thickness_ab_board.png`,
`scan_vulva_pass103_thickness_crop100.png`, `scan_vulva_pass103_thickness_s2_board.png`,
`scan_vulva_pass103_thickness_sss_close.png`, `scan_vulva_pass103_thickness_sss_s2_close.png`,
`scan_vulva_pass103_thinness_map.png`, `scan_vulva_pass103_thickness_measured_mask.png`,
`scan_breast_pass103_thickness_maps.png`, `photoreal-pass-103-thickness-metrics.json`,
`photoreal-pass-103-thickness-verify.json`, этот md.

## Метод: почему это proxy, а не толщина ткани

Скан VSNN — одна открытая поверхность (1 boundary loop, 1097 рёбер; 0 non-manifold). Замкнутого
объёма/задней стенки в данных нет, поэтому «выйти на обратной стороне» лучом неоткуда:

- **Прямой луч `−n` (100 мм)**: 1170/18312 = **6.39 %** вершин; из них ≤ 30 мм — 178 (0.97 %),
  > 30 мм — 992 (5.42 %); p50 39.4 мм, p95 64.8 мм, max 93.5 мм. Годятся только 178 «стенок»
  (в основном край преддверия, 2–10 мм): это и есть настоящие «opposed-wall» измерения.
- **Inward-hemisphere bundle (32 луча, 30 мм)**: возврат есть у 9738 вершин (**53.2 %**);
  min-return p50 9.94 мм, p95 27.48 мм; mean path 28.7 мм (почти всё 30).
- `thickness_m = min(прямой луч, min по bundle, 30 мм)`; **fallback 8645 = 47.2 %** вершин.
  После 2 итераций сглаживания «на cap» остаётся 36.0 % (сглаживание размазывает границу).
- `thinness = 1 − thickness_m/30 мм`; mean 0.317, p50 0.153, p95 0.874, max 0.949.
- Смысл поля: **расстояние до ближайшей встречной стенки в внутренней полусфере** —
  «тонкость складки/щели». Это не глубина ткани: у открытого скана её просто нет.
- Thinness согласуется с анатомией лишь частично: у вершин с `mucosa > 0.5` mean thinness
  **0.702**, у остальных 0.298 (по `field.npz` + pass-99 `scan_vulva_pass99_fields.npz`).
- Aux `height`: `0.5 − curv/(2·0.10)` от знаковой cotan-Laplacian кривизны (pass-99
  `scan_curvature`); 1 = выпуклый гребень, 0 = вогнутая борозда, 0.5 = плоско. Это **relief-
  псевдо-высота, не метрическая высота**; отдельно не валидировалась кроме статистик.

## Статистика (VSNN, 2048², 2 234 049 covered texels)

| величина | min | p01 | p05 | p25 | p50 | p75 | p95 | p99 | max | mean |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| thickness, мм (сглаж.) | 1.52 | 2.35 | 3.72 | 10.12 | 25.37 | 30.00 | 30.00 | 30.00 | 30.00 | 20.50 |
| thinness (1=thin) | 0.000 | 0.000 | 0.000 | 0.000 | 0.153 | 0.663 | 0.875 | 0.922 | 0.949 | 0.317 |
| thickness_norm (1=thick) | 0.051 | 0.078 | 0.126 | 0.337 | 0.847 | 1.000 | 1.000 | 1.000 | 1.000 | 0.683 |

- coverage: 2 234 049 текселей = 0.532639 (точно pass-100); dilation 8 px → 2 704 245 (0.644742).
- vertex-level (18312): thickness min 1.52 / p50 25.33 / mean 20.40 мм; raw (до сглаживания)
  min 1.11 / p50 26.86 / mean 20.40; thinness mean 0.320; thinness>0.5 — 36.3 % вершин.
- `measured` маска: 0.526 texel = 52.8 % вершин (raw fallback 47.2 %); `at_cap_after_smoothing` 36.0 %.
- straight-ray: hits 1170 (6.39 %), hit_mm p50 39.38, p95 64.78, max 93.51; ≤30 мм 178 (0.97 %);
  >30 мм 992 (5.42 %); hemisphere any-hit 9738 (53.18 %), mean hits/vertex 2.67;
  min-hit p50 9.94 / p95 27.48 мм; mean path mean 28.72 мм.
- correlations (Pearson, covered texels): `thickness↔sss_mask` **−0.2756**, `thickness↔ao`
  **+0.3046**, `thickness↔wet` −0.2256, `thickness↔curv` +0.3425, `thickness↔height` −0.3496;
  `thinness↔sss_mask` +0.2756, `thinness↔ao` −0.3046. Информационно, не ground truth.

## Валидация

- `bake_scan_thickness.py`: **`THICKNESS_VERIFY PASS (28/28)`** → `manifest.validation`:
  tris/UV match; **coverage == pass-100 manifest texel count (2 234 049)**; PNG dims/bit-depth
  (16-bit raw 2048², 8-bit norm/thinness/height/measured); thickness finite & ≤30 мм; thinness∈[0,1];
  norm+thinness — точный 8-bit complement (255); полный диапазон (norm 13..255, thinness 0..242);
  независимое перечитывание PNG через `verify_scan_pbr.decode_png` совпадает с in-memory;
  correlations конечны; measured-маска согласована с растеризованным fallback (texel 0.5264).
- `photoreal-pass-103-thickness-verify.json`: **76/76** (VSNN 38/38 + BSNN 38/38): к 28 checks
  манифеста добавлены sha256 всех файлов и PIL-размеры/режимы.
- `verify_scan_pbr.py`: **124/124** (pass-100 2048²) и **124/124** (pass-101 hi4096) — не сломаны;
  sha pass-100 manifest/UV до/после совпадают.
- Coverage не изменился ни на тексель; `thickness_measured` texel fraction 0.526 согласуется
  с vertex `1−fallback` 0.528.
- Повторный bake в отдельную папку: все 5 PNG + `field.npz` + manifest — **байт-в-байт same**
  (sha256 совпали), т.е. порядок лучей/растеризация детерминированы (seed 9917).

## SSS-вариант: как считалось и что вышло

Формула (S = `--thickness-strength`, mean = 0.3166 — covered-texel mean thinness):

```
SSS Weight = clamp(0.15 + 0.20*sss_mask + S*0.20*(thinness - mean), 0, 1)
SSS Scale  = 0.85 + 0.45*sss_mask (в pass101 зажат Math-clamp'ом в ≤1.0)
             + S*0.45*(thinness - mean)                  # дельта уже после клэмпа
```

При S=1.0 дельты: Weight −0.063..+0.127, Scale −0.143..+0.285 (для thinness 0..0.949) —
по размаху сопоставимо с текущей mask-модуляцией (0.20 / 0.45). Средний SSS-бюджет сохранён
центрированием. S=0 → граф нод и рендер pass 101 **байт-в-байт те же** (флаги не добавляют нод).

Метрики (все — против pass 101 hi4096 close, тот же кадр/свет/пост; `compare_metrics`
из `make_scan_pbr_board.py`):

| пара | MAE /255 | RMSE | PSNR, дБ | SSIM(luma) | luma corr | \|Δluma\| p95 | frac >0.02 |
|---|---:|---:|---:|---:|---:|---:|---:|
| S=1.0 vs pass 101 | **0.656** | 1.192 | **46.604** | **0.99514** | 0.99934 | 0.0095 | 0.52 % |
| S=2.0 vs pass 101 | 1.160 | 2.091 | 41.724 | 0.99169 | 0.99785 | 0.0174 | 3.78 % |
| pass 101 vs pass 99 (из pass 101) | 1.420 | — | 39.674 | 0.9787 | 0.99634 | — | — |
| S=1.0 vs pass 99 | 1.561 | — | 39.286 | 0.97745 | — | — | — |
| S=2.0 vs pass 99 | 1.880 | — | 38.057 | 0.97502 | — | — | — |

- S=1.0: `mean_signed_diff_rgb` (+0.0011, +0.0011, +0.0010), luma mean 0.5273 → 0.5285;
  **0.52 %** пикселей с |Δluma|>0.02. На 100 % кропе (`..._crop100.png`) разница — узкий
  венчик по краю преддверия/малых губ (тонкая зона), сама картинка практически неотличима.
  При S=2.0 разница заметнее (3.8 % пикселей), но выглядит как более «светящаяся»/менее
  контрастная mucosa, а не как более реалистичная кожа.
- **Вывод: видимой пользы нет.** S=1.0 почти тождественен pass 101 (46.6 дБ / 0.995), а к
  procedural pass 99 вариант стал чуть дальше (39.29 vs 39.67 дБ). Это не «улучшение», а
  переналожение тонкого SSS поверх уже существующей mucosa-эвристики. Честный итог:
  **толщина как сигнал получена, но на этом кадре она не даёт выигрыша**; не заявлять best-of.
- Почему так: thinness частично совпадает с mucosa (corr +0.28; mucosa mean thinness 0.70),
  а сама SSS-модель в pass 99 уже была откалибрована под mucosa-маску; добавлять нечего
  кроме небольшого перераспределения.

## Воспроизведение

```sh
cd /tmp/voxy-scanthick
PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
B=/Applications/Blender.app/Contents/MacOS/Blender
M=/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json
D=assets/anatomy/we-are-beautiful/derived
R=/private/tmp/voxy-photoreal/renders

# 1) thickness map bake (VSNN; ~12–15 с; дефолты = закоммиченный набор)
$B --background --factory-startup --python tools/photoreal-anatomy/bake_scan_thickness.py -- \
  --mesh $M --outdir $D/extras

# 1b) опционально BSNN (тот же скрипт; ~24 с; UV/манифест груди)
$B --background --factory-startup --python tools/photoreal-anatomy/bake_scan_thickness.py -- \
  --mesh /private/tmp/voxy-photoreal/mesh/scan_chest_pass99.json \
  --uv $D/bsn_865997_uv.npz --prefix bsn_865997 --outdir $D/extras

# 2) существующие verify не сломаны
$PY tools/photoreal-anatomy/verify_scan_pbr.py
$PY tools/photoreal-anatomy/verify_scan_pbr.py --derived $D/hi4096 --prefix vsn_865997 --mesh $M

# 3) SSS-вариант S=1.0 (hi4096 maps + thinness 2048²; тот же close/64 spp; ~62 с соло)
$B --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_baked_scene.py -- \
  --mesh $M --maps-dir $D/hi4096 \
  --out $R/scan_vulva_pass103_thickness_sss_close_raw.png \
  --view close --resx 1200 --resy 1800 --samples 64 \
  --thickness-map $D/extras/vsn_865997_thinness_2048.png --thickness-strength 1.0

# 4) post — ровно pass 99 close / pass 101
$PY tools/photoreal-anatomy/post_process.py $R/scan_vulva_pass103_thickness_sss_close_raw.png $R/scan_vulva_pass103_thickness_sss_close.png \
  --exposure 1.06 --contrast 1.08 --saturation 0.97 --warmth 0.008 --bloom 0.12 --vignette 0.24 --grain 0.007 --sharpen 0.38

# 5) диагностика S=2.0: та же команда с --thickness-strength 2.0 и
#    --out $R/scan_vulva_pass103_thickness_sss_s2_close_raw.png, затем тот же post

# 6) boards + metrics (+ BSNN sheet, если есть bsn_865997_thickness_manifest.json)
$PY tools/photoreal-anatomy/make_scan_thickness_board.py

# 7) emission-превью thinness / sss_mask на меше (диагностика, не look-dev)
$B --background --factory-startup --python tools/photoreal-anatomy/preview_scan_thickness.py -- \
  --map $D/extras/vsn_865997_thinness_2048.png --out $R/scan_vulva_pass103_thinness_applied_raw.png
$B --background --factory-startup --python tools/photoreal-anatomy/preview_scan_thickness.py -- \
  --map $D/vsn_865997_sss_mask_2048.png --out $R/scan_vulva_pass103_sssmask_applied_raw.png
# затем make_scan_thickness_board.py собирает из них ..._thickness_applied_preview.png
```

Ключевые флаги: `--max-thickness 0.030` (cap/fallback), `--ray-max 0.100`, `--eps 0.0005`,
`--hemi-rays 32`, `--seed 9917`, `--smooth 2` (0 = сырое min-return поле), `--dilate 8`,
`--curv-clip 0.10`, `--no-height`. У сцены: `--thickness-strength` (0=off), `--thickness-map`,
`--thickness-mean`. Время: bake 12.5 с (14.6 с с проверками), BSNN 24 с, рендеры 61.7 с (соло)
и по 162.7 с (S1+S2 параллельно на 16 ядрах), boards ≈ 20 с.

## Ограничения и честные оговорки

- **Это не измеренная толщина ткани.** Скан открыт (нет back side): 47.2 % вершин — fallback
  на cap; поле — «ближайшая встречная стенка в внутренней полусфере». Называть его thickness
  можно только как geometric thinness proxy. Не ground truth для SSS.
- **Не полноценный volumetric SSS-параметр**: SSS-радиусы (3.8/1.25/0.70 мм) не менялись;
  «тонкое = больше SSS» — эвристика, не физика.
- Разрешение: поле per-vertex (18 312 вершин, 10.07 px/mm, среднее ребро 1.14 мм), сглажено
  2 итерациями; деталь ниже ~1 мм — только интерполяция. `ray_m` / `hemi_*` в npz — сырые.
- `height` — псевдо-высота из кривизны (relief), а не метрическая высота; отдельного
  использования/рендера для неё нет.
- Корреляции с `sss_mask`/AO умеренные (0.28–0.30): поле не независимое измерение, а
  геометрический прокси, частично коррелирующий с существующей эвристикой.
- SSS-вариант: **выигрыша нет**; S=2.0 — только диагностика; на other views (oblique/wide),
  других картах/разрешениях и BSNN не проверялось.
- Побочная находка: `use_clamp=True` на `Subsurface Scale` в pass 100/101 (эффективно 0.85..1.0,
  а не 0.85..1.30). Baseline не чинился (чтобы A/B был чистым); при желании — отдельный проход.
- BSNN: только bake + карта + self-check; без рендера и без A/B; тот же открытый характер
  (1806 boundary edges), 61.8 % fallback, thinness mean 0.132 — ещё более «толстый»/капованный.

## Next

1. **BSNN**: если нужно — сравнить thinness с их `sss_mask`/AO и решить, полезен ли сигнал
   (у BSNN corr thinness↔sss_mask +0.48, ↔AO −0.07, fallback 61.8 % — почти весь толстый).
2. Не строить «толщину» как измерение на открытом скане: для настоящей толщины нужен
   закрытый объём / body-context / multi-view registration; альтернативы — curvature/ridge-
   based thinness или модель-гайд.
3. Если thickness-сигнал нужен в шейдере: перекалибровать SSS вместе с маской (не аддитивно
   к mucosa), проверить oblique/wide и 100 % кропы; сравнить с pass 94 на равном свете.
4. Исправить clamp у `Subsurface Scale` (pass 100/101 фактически 0.85..1.0) и пере-снять
   baseline; после этого честно перемерить вклад толщины.
5. 4096² thickness / per-texel ray sampling (сейчас 2048² + per-vertex) — только если сигнал
   себя оправдает.
