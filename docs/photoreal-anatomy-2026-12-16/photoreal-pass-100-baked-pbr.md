# Pass 100 — VSNN-вульва: UV + запечённый PBR/SSS-набор (albedo/roughness/normal/AO/sss_mask/wet)

Дата: 2026-12-20. Чистый worktree `/tmp/voxy-scanpbr` (HEAD `c9923153`), без коммита.
Продолжение pass 97–99 и pass 106. Закрыта первая часть блокера pass 106
(«у сканов нет UV/PBR/SSS-карт»): у VSNN-скана 865997 появились UV-развёртка,
2048²-набор запечённых карт и материал, который читает только эти карты по UV
(в surface path нет процедурных масок/шума/bump-нод).

**Вердикт: baked-путь жизнеспособен (viable) как первый PBR/SSS-слой для скана.**
С тем же светом, камерой и постом, что pass 99 close, baked-кадр совпадает с
процедурным: MAE **1.97/255**, PSNR **37.49 дБ**, SSIM(luma) **0.9584**,
корреляция luma **0.9938**. Отличия видны на 100% кропе (микрорельеф кожи
зернистее/контрастнее, мокрые блики дробнее) и объясняются главным образом
разрешением карт (10.1 px/mm против ~15 px/mm рендера). Фотореализм этим
проходом не заявляется: это первый рабочий UV + baked PBR/SSS-набор, а не
новый best-of-кадр.

## Что сделано

- **`tools/photoreal-anatomy/bake_scan_pbr.py`** (Blender 5.3, Cycles CPU,
  `--background --factory-startup`):
  * грузит VSNN-меш через helpers `scan_pelvis_scene` (`import module` →
    `load_scan` + `scan_masks` + `build_mesh` + `build_material`), т.е. та же
    геометрия/outward-нормали/поля, что pass 99;
  * делает **UV-развёртку Smart UV Project** (angle 66°, island margin 0.01 —
    фиксированные параметры), сохраняет UV-массив в `vsn_865997_uv.npz` и
    считает статистику (острова, coverage, zero-area, texel density, seams);
  * строит bake-цели и через `bpy.ops.object.bake` запекает 6 карт (albedo,
    roughness, normal, ao, sss_mask, wet) в 2048² PNG; пишет PNG собственным
    детерминированным энкодером (8/16 бит, sRGB/Non-Color);
  * пишет `vsn_865997_manifest.json`: размеры/битность/каналы/цветовые
    пространства, байты, sha256, пиксельные статистики (по UV-covered текселям),
    UV-статистика, настройки, audit normal-карты.
- **`tools/photoreal-anatomy/scan_pelvis_baked_scene.py`** — baked-версия
  `scan_pelvis_scene.py --view close`: та же сцена/камера/свет/DOF/рендер
  (переиспользуются `setup_stage`, `setup_camera`, `setup_render`), но материал
  собран только из 6 карт через `UVMap` (image texture → Principled).
  UV берутся из `vsn_865997_uv.npz` (не переразворачиваются), sha256 карт
  сверяются с манифестом (есть `--no-hash-check`).
- **`tools/photoreal-anatomy/verify_scan_pbr.py`** — независимая проверка
  (bundled Python, без Blender): файлы/размеры/sha256, PNG IHDR, собственная
  распаковка PNG (CRC/zlib/filters), сверка пиксельных статистик с манифестом,
  проверка UV (порядок лупов/треугольников, [0,1], площадь, zero-area,
  raster-покрытие). Итог: **124/124 PASS** (`photoreal-pass-100-verify.json`).
- **`tools/photoreal-anatomy/make_scan_pbr_board.py`** — A/B-доска, 100% кроп,
  contact sheet карт, UV-layout, метрики (`photoreal-pass-100-baked-metrics.json`).

## Файлы pass 100

Скрипты (новые):
- `tools/photoreal-anatomy/bake_scan_pbr.py`
- `tools/photoreal-anatomy/scan_pelvis_baked_scene.py`
- `tools/photoreal-anatomy/verify_scan_pbr.py`
- `tools/photoreal-anatomy/make_scan_pbr_board.py`

Ассеты (`assets/anatomy/we-are-beautiful/derived/`, **11.03 МБ** всего):
- `vsn_865997_albedo_2048.png`, `vsn_865997_roughness_2048.png`,
  `vsn_865997_normal_2048.png`, `vsn_865997_ao_2048.png`,
  `vsn_865997_sss_mask_2048.png`, `vsn_865997_wet_2048.png`
- `vsn_865997_uv.npz` (UV-массив, 611 820 Б)
- `vsn_865997_manifest.json` (10 072 Б; hashes/sizes/metrics)

Рендеры (рабочая папка `/private/tmp/voxy-photoreal/renders/`):
- `scan_vulva_pass100_baked_close_raw.png` — сырой 16-bit Cycles, 1200×1800, 64 spp CPU (9.66 МБ)
- `scan_vulva_pass100_baked_close.png` — **кандидат после post** (2.87 МБ)
- `scan_vulva_pass100_baked_ab_board.png` — A/B pass 99 close vs pass 100 baked
- `scan_vulva_pass100_baked_crop100.png` — 100% кроп: A | B | |A−B|×4
- `scan_vulva_pass100_baked_maps.png` — contact sheet 6 карт
- `scan_vulva_pass100_uv_layout.png` — UV wireframe (2048)
- `scan_vulva_pass100_baked_metrics.json`
- варианты (1024, 2048 16-bit normal, fidelity-контроль): `renders/pass100_variants/`

Копии в docs:
- `scan_vulva_pass100_baked_close.png`, `scan_vulva_pass100_baked_ab_board.png`,
  `scan_vulva_pass100_baked_crop100.png`, `scan_vulva_pass100_baked_maps.png`,
  `scan_vulva_pass100_uv_layout.png`, `photoreal-pass-100-baked-metrics.json`,
  `photoreal-pass-100-verify.json`

Суммарно новые файлы (скрипты + derived + docs-копии + этот md) — **~20.5 МБ**
(бюджет <25 МБ соблюдён).

## Воспроизведение

```sh
cd /tmp/voxy-scanpbr
PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
B=/Applications/Blender.app/Contents/MacOS/Blender
M=/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json
D=assets/anatomy/we-are-beautiful/derived
R=/private/tmp/voxy-photoreal/renders

# 0) меш из CC0 STL (воспроизводит sha256 ad3787dd…; уже лежит в $M)
$PY tools/photoreal-anatomy/prep_scan_probe.py --scan vulva-stand --out $M

# 1) UV + bake 2048² (дефолты = закоммиченный набор); ~36–43 с CPU
$B --background --factory-startup --python tools/photoreal-anatomy/bake_scan_pbr.py -- \
  --mesh $M --outdir $D

# 2) независимая проверка (124 проверки)
$PY tools/photoreal-anatomy/verify_scan_pbr.py --json-out /private/tmp/voxy-photoreal/verify_scan_pbr.json

# 3) baked close: та же камера/свет, что pass 99 close; ~78 с CPU
$B --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_baked_scene.py -- \
  --mesh $M --out $R/scan_vulva_pass100_baked_close_raw.png --view close \
  --resx 1200 --resy 1800 --samples 64

# 4) post — ровно параметры pass 99 close
$PY tools/photoreal-anatomy/post_process.py $R/scan_vulva_pass100_baked_close_raw.png $R/scan_vulva_pass100_baked_close.png \
  --exposure 1.06 --contrast 1.08 --saturation 0.97 --warmth 0.008 --bloom 0.12 --vignette 0.24 --grain 0.007 --sharpen 0.38

# 5) A/B board + 100% crop + map sheet + UV layout + metrics
$PY tools/photoreal-anatomy/make_scan_pbr_board.py
```

Полезные флаги: `--ao-strength 0` — выключить AO-множитель (чистый альбедо-пас);
`--no-hash-check` — рендер после повторного bake (см. «Воспроизводимость»);
`--res 1024 --bake-margin 4 --normal-bits 16` — 1024²-вариант (5.1 МБ карт, метрики ниже);
`--normal-bits 16` — 2048² с 16-битной normal-картой (14.5 МБ, визуально то же).

## UV-развёртка и статистика

Smart UV Project: `angle_limit=66°`, `island_margin=0.01`, `area_weight=0`,
`correct_aspect=True`, `scale_to_bounds=False`. UV-слой `UVMap`; 106 575 лупов,
35 525 треугольников, 18 312 вершин. UV-массив — в `vsn_865997_uv.npz`
(sha256 `5829205b…`, 611 820 Б); UV-layout — `scan_vulva_pass100_uv_layout.png`.

| метрика | значение |
|---|---:|
| UV islands | **260** (крупнейший — 20 838 tris; 226 островов ≤5 tris — мелкие «крошки» на складках) |
| seam edges / boundary edges | 1 830 / 1 097 |
| UV bounds | [0.004136, 0.004136] … [0.988571, 0.995864] — целиком в [0,1] |
| суммарная UV-площадь | 0.532638 (53.3 % атласа) |
| raster coverage (2048², центры пикселей) | 2 234 049 текселя = 0.532639 |
| zero-area UV-треугольники (≤1e-12) | **0**; <1e-10 — 0; min UV-площадь 1.833e-9 (ненулевая, тонкие треугольники) |
| мировая площадь скана | 0.022024 м²; zero-area world tris — 0 |
| texel density | mean **10.07 px/mm**, p50 10.12, p05 8.95, p95 10.82 (min 8.04, max 10.89) |
| все ли вершины покрыты | да: все 18 312 вершин входят в UV-треугольники |

Проверено `verify_scan_pbr.py`: UV-массив конечен, треугольники в манифесте
совпадают с мешем после outward-флипа, все вершины покрыты, нулевых UV-площадей
нет, raster coverage совпадает с манифестом.

## Карты (2048², UV-атлас)

| map | смысл | формат | байт | sha256 (16) |
|---|---|---|---:|---|
| `vsn_865997_albedo_2048.png` | Base Color: кожа + mucosa + эритема + вены + моттлинг + Fordyce | sRGB, 8-bit RGB | 1 627 112 | `e944a78740ad0730` |
| `vsn_865997_roughness_2048.png` | Roughness: 0.465 кожа → 0.295 mucosa → 0.135 wet + шум | Non-Color, 8-bit grey | 642 098 | `a371361979f45283` |
| `vsn_865997_normal_2048.png` | tangent-space normal (+Y up), 4-слойный bump pass 99 | Non-Color, 8-bit RGB | 5 814 143 | `a3242a928132984e` |
| `vsn_865997_ao_2048.png` | scan-AO: 48 лучей / 22 мм, 1 = открыто | Non-Color, 16-bit grey | 2 053 770 | `8561de6491b0fdcf` |
| `vsn_865997_sss_mask_2048.png` | `mucosa` (0..1): SSS weight + radius scale | Non-Color, 8-bit grey | 163 098 | `c348a1c75b07528e` |
| `vsn_865997_wet_2048.png` | `wet` (0..1): мокрый coat | Non-Color, 8-bit grey | 111 364 | `aa4efb9079282065` |

Полные sha256 — в `vsn_865997_manifest.json`; проверка `verify_scan_pbr.py`
сверяет их и заново декодирует PNG. Формат/значения (по UV-covered текселям):

- **albedo**: mean RGB sRGB **0.761 / 0.554 / 0.459**; luma p10/p50/p90 =
  0.559 / 0.596 / 0.625. (Эмиссионный bake Base Color-сети pass 99; bakes в
  sRGB-изображение, PNG 8-bit sRGB.)
- **roughness**: min 0.169, mean 0.451, p50 0.463, max 0.529.
- **normal**: mean vector (0.0001, 0.0001, 0.9807); mean length 1.00016;
  mean tilt 9.96°, p50 9.30°, p99 25.80°, max 47.30°; z<0 — 0 %.
  Ошибка длины вне [0.98, 1.02] — 0 %. Normal вкл. всю bump-цепочку pass 99
  (macro/micro wrinkle, pores, grain).
- **ao**: min 0.213, p01 0.432, p50 0.997, mean 0.963 (scan-AO pass 99;
  НЕ новый ray-traced AO — см. ограничения).
- **sss_mask = mucosa**: mean 0.0565, p99 0.965; **wet**: mean 0.0339, p99 1.0.

Bake: Cycles CPU, `samples=8` (эмиссия/атрибуты), `samples=4` (normal),
bake margin 8 px (EXTEND); normal — `NORMAL` bake, `normal_space=TANGENT`,
`normal_r/g/b=POS_X/POS_Y/POS_Z`; `use_adaptive_sampling=False`; denoise off.
AO/sss_mask/wet — emission bake float-атрибутов (`ao`, `mucosa`, `wet`),
albedo/roughness — emission bake выходов Base Color / Roughness из
`build_material` pass 99.

## Baked-материал (`scan_pelvis_baked_scene.py`)

Шейдерный граф: 6 `TEX_IMAGE` (через `UVMap`), 1 `NORMAL_MAP` (TANGENT,
strength 1.0), 12 `MATH`, 1 `MIX_RGB` (AO), 3 `SEPARATE_COLOR`,
1 `BSDF_PRINCIPLED` (RANDOM_WALK_SKIN), 1 `OUTPUT_MATERIAL`. **Нет**
`ATTRIBUTE`, `TEX_NOISE`, `TEX_VORONOI`, `TEX_COORD`, `BUMP` — скрипт это
ассертит и печатает `MATERIAL_AUDIT` (`has_attribute_node=false`,
`has_noise_or_voronoi=false`, `has_bump_node=false`).

- Base Color = albedo × lerp(1, ao, **0.15**) (MixRGB MULTIPLY, Fac=0.15:
  `--ao-strength 0.15`, `0` — чистый альбедо-пас).
- Roughness = карта roughness (0..1).
- Normal = Normal Map(normal map, UVMap, strength 1.0).
- SSS: `Subsurface Weight = 0.15 + 0.20*sss_mask` (0.15..0.35 — как pass 99);
  `Subsurface Scale = 0.85 + 0.45*sss_mask` (радиус (3.8, 1.25, 0.70) мм
  × 0.85..1.30); `RANDOM_WALK_SKIN`; IOR 1.42; Specular IOR Level 0.45.
- Coat: Weight = `0.035 + 0.22*sss_mask + 0.38*wet`; Roughness =
  `0.29 − 0.10*sss_mask − 0.11*wet`; Coat IOR 1.33.
- Sheen 0.11 / roughness 0.46 / tint (1.0, 0.85, 0.72) — как pass 99.

Камера/свет/мир/DOF/рендер — те же функции, что pass 99 close:
`--view close --light front --exposure 0.0`, eye (0.0015, −0.172, 0.0310),
target (0, −0.0605, 0.0300), lens 37.5 мм, f/22, DOF; front-rig (Key/Fill/Rim/Bounce),
`studio_small_03_1k.hdr` @0.075, rot 120°, backdrop; 1200×1800, 64 spp,
adaptive 0.02 / min 8, OIDN, max_bounces 8 (diffuse 4 / glossy 6 / transmission 6),
AgX look=None, seed 9917; 16-bit PNG raw. Post — ровно pass 99 close:
`--exposure 1.06 --contrast 1.08 --saturation 0.97 --warmth 0.008 --bloom 0.12
--vignette 0.24 --grain 0.007 --sharpen 0.38`.

## A/B: pass 99 procedural vs pass 100 baked (close)

`scan_vulva_pass100_baked_ab_board.png` (1886×1638), 100% кроп —
`scan_vulva_pass100_baked_crop100.png` (1888×1108; A | B | |A−B|×4).
Оба кадра — одинаковые 1200×1800, 64 spp CPU, свет, камера, пост.

| | pass 99 procedural | pass 100 baked |
|---|---:|---:|
| mean RGB (sRGB) | 0.683 / 0.493 / 0.413 | 0.684 / 0.493 / 0.413 |
| median RGB | 0.698 / 0.506 / 0.424 | 0.698 / 0.506 / 0.424 |
| luma mean | 0.5277 | 0.5280 |
| luma p10 / p50 / p90 | 0.436 / 0.540 / 0.635 | 0.433 / 0.541 / 0.637 |

Расхождения (B−A): **MAE 1.97/255**, RMSE 3.40/255, **PSNR 37.49 дБ**,
**SSIM(luma) 0.9584**, luma corr 0.9938; mean signed diff RGB
(+0.0007, +0.0002, −0.0001); |Δluma| p50 0.0042, p95 0.0247; 7.3 % пикселей
с |Δluma|>0.02; средний |Δ| по 100% кропу 2.82/255. Т.е. средний тон и
экспозиция совпадают практически точно, отличия сосредоточены в микрорельефе
и бликах.

**Что дало разрешение (контрольные рендеры):**

| вариант | MAE/255 | RMSE | PSNR, дБ | SSIM luma | luma corr |
|---|---:|---:|---:|---:|---:|
| 1024², normal 16-bit | 2.69 | 4.32 | 35.42 | 0.9359 | 0.9899 |
| 2048², normal 16-bit | 1.97 | 3.40 | 37.49 | 0.9583 | 0.9938 |
| **2048², normal 8-bit (итог)** | **1.97** | **3.40** | **37.49** | **0.9584** | **0.9938** |
| 2048², AO 0, SSS radius ×1.0 (fidelity-контроль) | 2.05 | 3.39 | 37.52 | 0.9585 | 0.9942 |

Выводы контроля: (1) 2048² заметно ближе к процедурному, чем 1024²;
(2) 8-bit normal не ухудшает ни метрики, ни вид (5.8 МБ вместо 14.5 МБ);
(3) вклад AO-множителя 0.15 и модуляции SSS-радиуса 0.85..1.30 в эти метрики
пренебрежимо мал (fidelity-вариант даёт те же PSNR/SSIM) — их можно
рассматривать как независимые look-dev ручки.

## Verdict — что именно «viable» и где предел

**Viable:** да. Baked-набор:
1. замыкает конвейер «скан → UV → карты → материал → рендер» без процедурных
   масок в surface path (audit графа: только image texture + арифметика);
2. воспроизводимо даёт кадр, почти совпадающий с pass 99 close по тону,
   экспозиции и общей структуре (PSNR 37.5 дБ, SSIM 0.958, luma corr 0.994);
3. даёт стандартные PBR-каналы (albedo/roughness/normal/AO) + маски
   (sss_mask/wet), пригодные для дальнейшего look-dev и для in-engine
   прототипа (пока офлайн: 2048², 8/16-bit, без мип-цепочек).

**Честные отличия (видны на 100% кропе):**
- кожа в baked-версии **зернистее и контрастнее** по микрорельефу, чем в
  процедурном рендере; мокрые блики в преддверии/на малых губах **дробнее и
  «искристее»**, чем гладкие блики pass 99;
- причина — разрешение: 2048² при 10.1 px/mm не вмещает микроскладки/поры/
  зерно pass 99 (объектные noise 820–3300) на масштабе рендера (~15 px/mm);
  нормаль-карта на границе Найквиста даёт лёгкую зернистость, roughness
  карта — фрагментированные блики;
- 8-bit normal даёт чуть большую измеренную «tilt»-статистику, чем 16-bit
  (mean 9.96° vs 8.75°, p99 25.8° vs 22.1°) из-за округления около z≈1 —
  на метрики A/B и на вид это не влияет (см. таблицу выше);
- mucosa в baked чуть «светлее/глянцевее» — комбинация SSS radius
  ×0.85..1.30 и AO-множителя; метрики при этом те же, что без них.

**Ограничения:**
- **UV**: 260 островов, из них 226 — мелкие (≤5 tris) «крошки» на складках;
  1830 seam-рёбер. Отдельного аудита seams/overlap не делалось (Smart UV
  Project не должен давать overlap); на close-кадре швов не видно, но на
  других ракурсах/крупнее их надо проверить. UV не оптимизирован под
  тексель-плотность (она ровная: p05..p95 = 8.95..10.82 px/mm).
- **Normal не детерминирован до байта**: Cycles NORMAL bake на 3–4 из
  4 194 304 текселей даёт разницу 1/255 между повторными запусками
  (sub-LSB floating rounding). Остальные 5 карт + UV + `vsn_865997_uv.npz`
  после `use_adaptive_sampling=False` байт-в-байт одинаковы между прогонами
  (проверено сравнением 5 независимых запусков). Manifest фиксирует хеши
  закоммиченных карт; после re-bake используйте `--no-hash-check`.
- **AO** — это scan-field `ao` pass 99 (48 лучей BVH, 22 мм, по вершинам),
  запечённый emission'ом, а не отдельный per-texel ray-traced AO-пас.
  **thickness**-карты нет: `sss_mask` — это `mucosa` (0..1) и «thickness-like»
  роль выполняет только через SSS Weight/Scale; измеренной толщины кожи нет.
- **Значения карт — не ground truth**: albedo/roughness получены запеканием
  эвристического материала pass 99 (цвета/пороги подобраны по скану и
  референсам); это осмысленный визуальный слой, а не измеренные оптические
  свойства ткани. SSS-радиусы не измерены.
- **Не сделано этим проходом:** breast-скан (BSNN 865997) — bake-скрипт
  параметризован `--mesh/--prefix/--outdir`, но маски/агент для груди
  (scan_chest_scene.py) в этом проходе не подключались; 4096²-карты;
  height/thickness-карты; мип-цепочки/упаковка под движок; body-context;
  новые look-dev-кадры (oblique/wide) на baked-материале.
- **Фотореализм не достигнут** (как и в pass 99–106): это первый UV/PBR/SSS
  слой для скана; сравнение с pass 94/105 и вопрос «какой кадр лучше» —
  следующим шагом.

## Верификация и воспроизводимость

- `verify_scan_pbr.py` → **VERIFY PASS (124/124 checks)**, `ok: true`,
  `failures: []` (`photoreal-pass-100-verify.json`): файлы, размеры, sha256,
  IHDR (2048×2048, 8/16-bit, 1/3 канала), CRC/zlib/filters PNG, статистики
  против манифеста, UV-порядок/границы/площадь/zero-area/raster coverage,
  normal map (mean length 1.00016, z<0 = 0 %).
- `prep_scan_probe.py --scan vulva-stand` воспроизводит sha256 меша
  `ad3787dd…` (совпадает с `scan_vulva_pass99.json`), исходный CC0 STL —
  sha256 `10a0466a…` (см. `assets/anatomy/we-are-beautiful/README.md`).
- Повторный bake (2048², дефолтные флаги) в отдельную папку: UV, albedo,
  roughness, AO, sss_mask, wet — **байт-в-байт same**; normal — 3 текселя из
  4 194 304 отличаются на 1/255; manifest отличается только `normal.bytes/sha256`.
  В манифесте нет timestamp'ов; `settings`, `uv`, остальные карты совпадают.
- `python -m py_compile` для всех четырёх скриптов — OK.
- Время (CPU, без параллельной нагрузки): bake 2048² ≈ 36–43 с; рендер
  close ≈ 78 с; post+boards ≈ 10 с; verify ≈ 2 с. (pass 99 close в тот момент
  рендерился 194 с — другая сессия грузила CPU.)

## Next

1. 4096²-вариант (≈20 px/mm) для микрорельефа + проверить, что 8-bit normal
   держит; либо 2048² albedo/roughness + 4096² normal.
2. Пересобрать UV (меньше мелких островов / проверить seams на oblique/wide).
3. Breast-скан: подключить маски `scan_chest_scene.scan_masks` (areola/nipple) к
   тому же bake-пайплайну (`--mesh scan_chest_…json --prefix bsn_865997`).
4. Height/thickness bake и, при необходимости, per-texel AO / SSS-профиль.
5. Сравнить baked vs pass 94/105 на равном свете; решить, идёт ли baked-путь в
   best-of или остаётся альтернативным материалом.
