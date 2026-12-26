# Pass 100 (breast) — BSNN 865997: UV + запечённый PBR/SSS-набор (albedo/roughness/normal/AO/sss_mask/wet)

Дата: 2026-12-20. Чистый worktree `/tmp/voxy-scanpbrb` (HEAD `35d21488`), без коммита;
main worktree не тронут. Продолжение [pass 99 по груди](photoreal-pass-99-breast-scan.md)
и pass 100 по VSNN-вульве ([pass 100 baked PBR](photoreal-pass-100-baked-pbr.md)).
У BSNN-скана 865997, как и у VSNN, теперь есть UV-развёртка, 2048²-набор
запечённых карт и материал, который читает только эти карты по UV (в surface
path нет процедурных масок/шума/bump-нод).

**Вердикт: baked-путь жизнеспособен (viable) как первый PBR/SSS-слой для BSNN,
но паритет с pass 99 зависит от кадра.** На **wide** (1200×1500, 64 spp CPU, те
же камера/свет/мир/волосы/пост): MAE **1.36/255**, PSNR **38.97 дБ**,
SSIM(luma) **0.9644**, luma corr **0.9991** — уровень VSNN pass 100
(37.49 дБ / 0.9584). На **macro** тот же набор даёт MAE **3.84/255**, PSNR
**31.06 дБ**, SSIM(luma) **0.8858**, luma corr **0.9669**: ареола заметно
зернистее/контрастнее и светлее, чем в pass 99 — 2048² при **5.94 px/mm**
против ~16 px/mm макро-кадра (2.7× недосэмплинг микрорельефа; подробности в
«Пределах»). Фотореализм этим проходом не заявляется.

## Что сделано

- **`tools/photoreal-anatomy/bake_scan_chest_pbr.py`** (новый, 628 строк;
  Blender 5.3, Cycles CPU, запуск **без** `--factory-startup`, как и pass-99
  `scan_chest_scene.py`):
  * грузит BSNN через тот же upright/masks-путь, что pass 99:
    `scan_chest_scene.read_stl` → `upright` → `refine_apex` → центрирование по
    середине сосков → `vertex_normals`/`curvatures` → `scan_masks` +
    crease/ridge. Геометрия не меняется: те же 49 313 вершин / 96 826
    треугольников, тот же STL, тот же кадр (`apex_normal = (-0.0646, 0.0004,
    -0.0010)`, `apex_pierced = (0.0646, -0.0004, 0.0010)`);
  * добавляет UV-слой `UVMap`: **Smart UV Project angle 42°, island margin 1 %**
    + детерминированный **`uv.pack_islands`** (`CONCAVE`, `SCALED` margin 0.5 %,
    rotate ANY) → 66.5 % атласа, 5.94 px/mm. Угол 66° (как у VSNN) на этом
    меше даёт 155 завёрнутых текселей, в т.ч. видимый цветовой артефакт на
    границе ареолы в macro — поэтому 42°; остаточных overlap-текселей 9 (см.
    ниже). UV-массив пишется в `bsn_865997_uv.npz` (uv, tris,
    loop_vertex_index), статистика — в манифест;
  * строит pass-99 материал (`scan_chest_scene.build_material`) и запекает его
    через `bpy.ops.object.bake` в 6 карт: albedo/roughness — emission-бейк
    выходов Base Color/Roughness; normal — Cycles NORMAL (TANGENT, +Y up) со
    всей pass-99 bump-цепочкой; ao — emission-бейк нового BVH-AO поля (48
    лучей, 22 мм, `scan_pelvis_scene.scan_ao`); sss_mask и wet — emission-бейк
    геометрических areola/nipple масок (формулы ниже). Общие хелперы PNG
    (8/16-бит, sRGB/Non-Color), UV-статистики, квантизации и normal-аудита
    переиспользованы из `bake_scan_pbr.py`;
  * пишет `bsn_865997_<map>_2048.png` и `bsn_865997_manifest.json` (размеры,
    битность, каналы, цветовые пространства, байты, sha256, пиксельные
    статистики по UV-covered текселям, UV-статистика, формулы масок,
    настройки, audit normal-карты, `normal_repair`);
  * пишет upright/centred mesh JSON во временную папку
    `/private/tmp/voxy-photoreal/mesh/scan_chest_pass99.json` (8.68 МБ): он
    нужен только generic-верификатору для независимой сверки порядка
    треугольников/мировой площади (STL остаётся источником истины; в репо
    файл не кладётся).
- **`tools/photoreal-anatomy/scan_chest_baked_scene.py`** (новый, 401 строка) —
  baked-версия `scan_chest_scene.py`: та же геометрия/upright/apex-центрирование,
  те же `build_world_and_lights` и `build_camera`, тот же (неизменённый)
  hair-система `add_hair`, те же настройки рендера (1200×1500, 64 spp,
  adaptive 0.015, OIDN, bounces 8/4/6/6, seed 20261220, AgX, 16-bit raw) и
  тот же пост. Материал собран только из 6 карт через `UVMap` (image texture
  → Principled → Normal Map); UV берутся из `bsn_865997_uv.npz` (не
  переразворачиваются), sha256 карт сверяются с манифестом (есть
  `--no-hash-check`). Скрипт ассертит и печатает `MATERIAL_AUDIT`:
  `has_attribute_node=false`, `has_noise_or_voronoi=false`, `has_bump_node=false`.
- **`tools/photoreal-anatomy/make_breast_pbr_board.py`** (новый, 242 строки) —
  A/B-доска macro и wide, 100 % кроп, contact sheet 6 карт, UV-layout,
  метрики (`scan_breast_pass100_baked_metrics.json`). Переиспользует
  метрики/шрифты из `make_scan_pbr_board.py`.
- **`tools/photoreal-anatomy/verify_scan_pbr.py`** — использован **без
  изменений** как generic: `--prefix bsn_865997 --mesh <upright mesh JSON>`.
  Итог: **124/124 PASS**, `ok: true`, `failures: []`
  (`photoreal-pass-100-baked-pbr-breast-verify.json`).

## Файлы pass 100 (breast)

Скрипты (новые; существующие файлы не менялись):
- `tools/photoreal-anatomy/bake_scan_chest_pbr.py`
- `tools/photoreal-anatomy/scan_chest_baked_scene.py`
- `tools/photoreal-anatomy/make_breast_pbr_board.py`

Ассеты (`assets/anatomy/we-are-beautiful/derived/`, **13.97 МБ** всего):
- `bsn_865997_albedo_2048.png`, `bsn_865997_roughness_2048.png`,
  `bsn_865997_normal_2048.png`, `bsn_865997_ao_2048.png`,
  `bsn_865997_sss_mask_2048.png`, `bsn_865997_wet_2048.png`
- `bsn_865997_uv.npz` (1 508 670 Б)
- `bsn_865997_manifest.json` (14 958 Б; hashes/sizes/metrics/mask formulas)

Рендеры (рабочая папка `/private/tmp/voxy-photoreal/renders/`):
- `scan_breast_pass100_baked_macro_raw.png` — сырой 16-bit Cycles, 1200×1500, 64 spp CPU (8.49 МБ)
- `scan_breast_pass100_baked_macro.png` — **кандидат после post** (2.75 МБ)
- `scan_breast_pass100_baked_wide_raw.png` / `scan_breast_pass100_baked_wide.png` (1200×1500, 64 spp CPU)
- `scan_breast_pass100_baked_ab_board.png` — A/B pass 99 macro vs pass 100 baked macro
- `scan_breast_pass100_baked_wide_ab_board.png` — A/B pass 99 wide vs pass 100 baked wide
- `scan_breast_pass100_baked_crop100.png` — 100 % кроп: A | B | |A−B|×4 (x=300..900, y=430..1090)
- `scan_breast_pass100_baked_maps.png` — contact sheet 6 карт
- `scan_breast_pass100_baked_uv_layout.png` — UV wireframe (2048)
- `scan_breast_pass100_baked_metrics.json`
- `scan_breast_pass100_baked_macro_summary.json`, `..._wide_summary.json` (JSON `BAKED_SCENE_SUMMARY`)
- контроль: `breast_pass100_control_nonormal_raw.png` / `.png` (см. «Контроль нормали»)

Копии в docs (`docs/photoreal-anatomy-2026-12-16/`):
- `scan_breast_pass100_baked_macro.png`, `scan_breast_pass100_baked_wide.png`
- `scan_breast_pass100_baked_ab_board.png`, `scan_breast_pass100_baked_wide_ab_board.png`
- `scan_breast_pass100_baked_crop100.png`, `scan_breast_pass100_baked_maps.png`,
  `scan_breast_pass100_baked_uv_layout.png`
- `photoreal-pass-100-baked-pbr-breast-metrics.json`,
  `photoreal-pass-100-baked-pbr-breast-verify.json`

Суммарно новые файлы (скрипты + derived + docs-копии + этот md) — **~30 МБ**
(derived 13.97 МБ + docs-картинки 16.01 МБ + скрипты/JSON/md). Это больше
pass 100 VSNN (20.5 МБ): у груди 0.0789 м² поверхности против 0.0220 м² у
вульвы, поэтому и карты, и UV/манифест крупнее.

## Воспроизведение

```sh
cd /tmp/voxy-scanpbrb
PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
B=/Applications/Blender.app/Contents/MacOS/Blender
D=assets/anatomy/we-are-beautiful/derived
R=/private/tmp/voxy-photoreal/renders

# 1) UV + bake 2048² (дефолты = закоммиченный набор; ~42–57 с CPU; без --factory-startup!)
$B --background --python tools/photoreal-anatomy/bake_scan_chest_pbr.py -- --outdir $D

# 2) независимая проверка (124 проверки; mesh JSON пишет шаг 1)
$PY tools/photoreal-anatomy/verify_scan_pbr.py --prefix bsn_865997 \
  --mesh /private/tmp/voxy-photoreal/mesh/scan_chest_pass99.json \
  --json-out docs/photoreal-anatomy-2026-12-16/photoreal-pass-100-baked-pbr-breast-verify.json

# 3) baked macro / wide: та же камера/свет/мир/волосы, что pass 99
$B --background --python tools/photoreal-anatomy/scan_chest_baked_scene.py -- \
  --view macro --out $R/scan_breast_pass100_baked_macro_raw.png \
  --resx 1200 --resy 1500 --samples 64 \
  --summary-json $R/scan_breast_pass100_baked_macro_summary.json
$B --background --python tools/photoreal-anatomy/scan_chest_baked_scene.py -- \
  --view wide --out $R/scan_breast_pass100_baked_wide_raw.png \
  --resx 1200 --resy 1500 --samples 64 \
  --summary-json $R/scan_breast_pass100_baked_wide_summary.json

# 4) post — ровно параметры pass 99
for v in macro wide; do
  $PY tools/photoreal-anatomy/post_process.py \
    $R/scan_breast_pass100_baked_${v}_raw.png $R/scan_breast_pass100_baked_${v}.png \
    --exposure 1.00 --contrast 1.20 --saturation 1.14 --warmth 0.008 \
    --vignette 0.22 --grain 0.008 --sharpen 0.45 --bloom 0.08
done

# 5) A/B доски + 100% кроп + map sheet + UV layout + metrics json
$PY tools/photoreal-anatomy/make_breast_pbr_board.py
```

Полезные флаги `bake_scan_chest_pbr.py`: `--uv-angle 42` (дефолт; 66 — как
VSNN, но даёт folds), `--no-pack` (выключить pack_islands), `--res 1024`,
`--normal-bits 16`, `--ao-rays 48`, `--ao-seed 9917`, `--no-mesh-json`.
`scan_chest_baked_scene.py`: `--ao-strength` (дефолт 0.15, 0 — чистый
albedo-пас), `--normal-strength` (1.0; 0 — контроль), `--no-hair`,
`--no-dof`, `--no-hash-check` (после повторного bake), `--view wide|threeq|macro|macro_pierced`.

## UV-развёртка и статистика

UV-слой `UVMap`. Два шага (оба детерминированные):
**Smart UV Project** (`angle_limit=42°`, `island_margin=0.01`,
`margin_method=SCALED`, `area_weight=0`, `correct_aspect=True`,
`scale_to_bounds=False`) → **`uv.pack_islands`** (`rotate=True`,
`rotate_method=ANY`, `scale=True`, `margin_method=SCALED`, `margin=0.005`,
`shape_method=CONCAVE`).

Почему не 66°: на 96 826-треугольном патче Smart UV Project при 66° давал
**155 overlap-текселей** (внутри-островные folds), в т.ч. участок границы
ареолы, который в macro читался как россыпь красных пятен (первый пробный
bake/рендер). При 42° осталось **9 overlap-текселей** — все вне macro-кадра
(верхняя грудь / правый край патча). `pack_islands` поднял покрытие с
37.4 % (66°, без pack) до **66.46 %** при 42° и 5.94 px/mm (после pack).

| метрика | значение |
|---|---:|
| вершин / треугольников / лупов | 49 313 / 96 826 / 290 478 |
| UV islands | **378** (крупнейший — 36 850 tris; 293 острова ≤5 tris — мелкие «крошки») |
| seam edges / boundary edges | 4 068 / 1 806 |
| UV bounds | [0.003051, 0.003066] … [0.993118, 0.996953] — целиком в [0,1] |
| суммарная UV-площадь | 0.664608 |
| raster coverage (2048², центры пикселей) | 2 787 689 текселей = 0.664637 |
| zero-area UV-треугольники (≤1e-12) | **0**; <1e-10 — 0; min UV-площадь 8.69e-10 |
| мировая площадь скана | 0.07891093 м²; zero-area world tris — 0 |
| texel density | mean **5.94 px/mm**, p50 5.96, p05 5.74, p95 6.09 (min 5.26, max 6.11) |
| overlap-тексели (счётчик покрытий) | **9** из 2 787 689 (0.0003 %); extra hits 11, max multiplicity 3 |
| все ли вершины покрыты | да (все 49 313 входят в UV-треугольники) |

UV-массив — в `bsn_865997_uv.npz` (sha256 `0887ed2388a945f6…`, 1 508 670 Б).
Проверено `verify_scan_pbr.py`: UV конечен, в [0,1], порядок лупов/треугольников
совпадает с upright-мешем, все вершины покрыты, нулевых UV-площадей нет,
raster coverage совпадает с манифестом.

## Карты (2048², UV-атлас)

| map | смысл | формат | байт | sha256 (16) |
|---|---|---|---:|---|
| `bsn_865997_albedo_2048.png` | Base Color: кожа + моттлинг + blush + вены + crease/ridge + flush + areola/nipple + Montgomery + мягкая граница | sRGB, 8-bit RGB | 2 182 779 | `807fb9ce42e0b817` |
| `bsn_865997_roughness_2048.png` | Roughness: 0.43 кожа / 0.36 ареола / 0.32 сосок + mid/fine noise | Non-Color, 8-bit grey | 1 391 723 | `4df1cb47ade226db` |
| `bsn_865997_normal_2048.png` | tangent-space normal (+Y up), вся pass-99 bump-цепочка | Non-Color, 8-bit RGB | 7 107 336 | `2e5444e833601849` |
| `bsn_865997_ao_2048.png` | scan-AO: 48 лучей / 22 мм, 1 = открыто (новый BVH-AO) | Non-Color, 16-bit grey | 1 616 867 | `786bd135e0df5841` |
| `bsn_865997_sss_mask_2048.png` | areola/nipple thin-skin mask (0..1) | Non-Color, 8-bit grey | 72 119 | `3facdaf8ccd8a5b6` |
| `bsn_865997_wet_2048.png` | areola/nipple coat mask (0..1) | Non-Color, 8-bit grey | 72 403 | `e28843417d85299a` |

Полные sha256 — в `bsn_865997_manifest.json`; `verify_scan_pbr.py` сверяет их и
заново декодирует PNG. Значения — по UV-covered текселям:

- **albedo** mean RGB sRGB **0.7706 / 0.5698 / 0.4895**; luma p10/p50/p90 =
  0.5781 / 0.6122 / 0.6450. (Эмиссионный bake Base Color-сети pass 99; sRGB
  8-bit PNG.)
- **roughness**: min 0.3216, mean 0.5272, p50 0.5294, p99 0.5529, max 0.5765.
- **normal**: mean vector (−0.00006, −0.00006, 0.98400); mean length 1.00020;
  mean tilt 8.98°, p50 8.18°, p99 24.84°, max 51.51°; z≤0 — 0 %;
  длина вне [0.98, 1.02] — 0 %.
  **`normal_repair`**: 9 из 2 787 689 covered-текселей (3.2e−6) в 4 одно-
  треугольных островах (1–3 текселя каждый) запеклись с z≤0 (вырожденный
  tangent basis, tilt до ~180°); ровно эти тексели перед квантизацией выставлены в плоскую нормаль
  (0.5, 0.5, 1.0) (координаты — в `maps[normal].normal_repair`; других правок
  карт нет). После правки max tilt 51.5°, z≤0 = 0.
- **ao**: min 0.2299, p01 0.6099, p50 1.0, mean **0.9796**. Это новый
  per-vertex BVH-AO поля груди (48 cosine-weighted лучей, 22 мм, seed 9917,
  origin +0.45 мм по outward-нормали, `scan_pelvis_scene.scan_ao`), emission
  bake. В pass 99 поля AO не было.
- **sss_mask**: mean 0.0200, p50 0, p99 0.5608, max 1.0; **wet**: mean 0.0205,
  p99 0.5765, max 1.0. На верификацию (вершины): `areola>0.5` — 3917,
  `nipple>0.5` — 570; `sss_mask` mean 0.0498, `wet` mean 0.0508.

### Формулы масок (геометрия скана, не измеренная толщина/влага)

```
sss_mask = clip((0.09*areola + 0.07*nipple) / 0.16, 0, 1)
wet      = clip((0.075*areola + 0.055*nipple) / 0.13, 0, 1)
ao       = scan_ao(P, F, vn, rays=48, seed=9917), max_dist=0.022 m
```

`areola`/`nipple` — те же `scan_chest_scene.scan_masks` (радиальное расстояние
в XZ от двух уточнённых apex'ов, R_AREOLA=20.5 мм, R_NIPPLE=6.2 мм,
угловые гармоники). Маски выбраны так, чтобы линейные ремапы **точно
воспроизводили pass 99**:

- SSS Weight = 0.125 + 0.16·sss_mask → 0.125 (кожа) → 0.215 (ареола) → 0.285 (сосок);
  Subsurface Radius (3.2, 1.1, 0.65) мм, Scale = 1.0 (как pass 99), IOR 1.42.
- Coat Weight = 0.030 + 0.13·wet → 0.030 → 0.105 (ареола) → 0.160 (сосок);
  Coat Roughness 0.30, Coat IOR 1.4; Sheen 0.14 / 0.45 / (1.0, 0.84, 0.70).

`sss_mask`/`wet` — геометрические areola/nipple-маски (не mucosa, не толщина,
не влажность): у груди mucosa-аналога нет. Bake: Cycles CPU, `samples=8`
(эмиссия/атрибуты), `samples=4` (normal), bake margin 8 px (EXTEND),
`use_adaptive_sampling=False`, denoise off. Emission bakes читают float-атрибуты
(`ao`, `sss_mask`, `wet`) и выходы Base Color/Roughness напрямую.

## Baked-материал (`scan_chest_baked_scene.py`)

Шейдерный граф: 6 `TEX_IMAGE` (через `UVMap`), 1 `UVMAP`, 1 `NORMAL_MAP`
(TANGENT, strength 1.0), 1 `MIX_RGB` (AO), 6 `MATH`, 3 `SEPARATE_COLOR`,
1 `BSDF_PRINCIPLED` (RANDOM_WALK_SKIN), 1 `OUTPUT_MATERIAL`. **Нет**
`ATTRIBUTE`, `TEX_NOISE`, `TEX_VORONOI`, `TEX_COORD`, `BUMP` — скрипт это
ассертит и печатает `MATERIAL_AUDIT` (`has_attribute_node=false`,
`has_noise_or_voronoi=false`, `has_bump_node=false`; `uv_node_map="UVMap"`).

- Base Color = albedo × lerp(1, ao, **0.15**) (MixRGB MULTIPLY, Fac=0.15;
  `--ao-strength 0` — чистый albedo-пас); AO — новый для груди (в pass 99 его
  не было), влияет слабо (mean ao 0.98).
- Roughness = карта roughness.
- Normal = Normal Map(normal, UVMap, strength 1.0).
- SSS: Weight = 0.125 + 0.16·sss_mask; Scale = 1.0; Radius (3.2, 1.1, 0.65) мм;
  `RANDOM_WALK_SKIN`; IOR 1.42.
- Coat: Weight = 0.030 + 0.13·wet; Roughness 0.30; IOR 1.4; Sheen 0.14 / 0.45 /
  tint (1.0, 0.84, 0.70).
- IOR 1.42; Specular IOR Level 0.38.

Камера/свет/мир/DOF/волосы/рендер — те же функции, что pass 99
(`build_world_and_lights`, `build_camera`, `add_hair`): HDRI `studio_small_03_1k.hdr`
@0.06, rot 140°, тот же 4-area rig и backdrop; `macro` eye = apex_normal +
(−0.070, −0.275, 0.035), lens 110 мм, f/22, DOF; `wide` — eye
(−0.105, −0.600, 0.035) → (−0.045, 0.010, −0.020), lens 65 мм, f/4.
1200×1500, 64 spp, adaptive 0.015, OIDN, max_bounces 8 (diffuse 4 / glossy 6 /
transmission 6 / transparent 8), seed 20261220, AgX look=None, exposure 0;
16-bit PNG raw. Post — ровно pass 99: `--exposure 1.00 --contrast 1.20
--saturation 1.14 --warmth 0.008 --vignette 0.22 --grain 0.008 --sharpen 0.45
--bloom 0.08`. Волосы включены (идентичная pass-99 процедурная система: 2200
vellus + 170 areola fuzz + 22 terminal; seed 20261220).

## A/B: pass 99 procedural vs pass 100 baked

Доски: `scan_breast_pass100_baked_ab_board.png` (macro, 2102×1548),
`scan_breast_pass100_baked_wide_ab_board.png` (wide, 2102×1548);
100 % кроп — `scan_breast_pass100_baked_crop100.png` (1888×868; A | B |
|A−B|×4; x=300..900, y=430..1090; crop mean |Δ| = 9.06/255).

| метрика | macro (1200×1500) | wide (1200×1500) |
|---|---:|---:|
| mean \|Δ\| /255 | **3.84** | **1.36** |
| RMSE /255 | 7.14 | 2.87 |
| PSNR, дБ | **31.06** | **38.97** |
| SSIM (luma, 11×11 σ1.5) | **0.8858** | **0.9644** |
| luma corr | 0.9669 | 0.9991 |
| mean signed diff RGB | +0.0068 / +0.0054 / +0.0051 | +0.0013 / +0.0011 / +0.0011 |
| \|Δluma\| p50 / p95 | 0.0078 / 0.0535 | 0.0003 / 0.0235 |
| доля пикселей с \|Δluma\|>0.02 | 19.65 % | 6.93 % |

Тон/экспозиция (post-кадры):

| | pass 99 procedural | pass 100 baked |
|---|---:|---:|
| macro mean RGB | 0.7281 / 0.5221 / 0.4373 | 0.7348 / 0.5275 / 0.4424 |
| macro median RGB | 0.7294 / 0.5294 / 0.4471 | 0.7333 / 0.5333 / 0.4510 |
| macro luma mean; p10/p50/p90 | 0.5598; 0.4417/0.5638/0.6915 | 0.5654; 0.4487/0.5687/0.6920 |
| wide mean RGB | 0.3925 / 0.2888 / 0.2422 | 0.3938 / 0.2899 / 0.2432 |
| wide median RGB | 0.2078 / 0.1608 / 0.1294 | 0.2078 / 0.1608 / 0.1294 |
| wide luma mean; p10/p50/p90 | 0.3075; 0.0490/0.1708/0.6659 | 0.3086; 0.0490/0.1708/0.6682 |

**Wide:** baked практически неотличим от pass 99 — гистограмма/медианы
совпадают, отличия сосредоточены в микродеталях; это уровень VSNN pass 100.
**Macro:** baked заметно зернистее и контрастнее в ареоле; на 100 % кропе
видны «песчаная» зернистость, более резкие светлые крапинки (нормаль/roughness
на границе Найквиста) и менее читаемые Montgomery-железы; кожа вокруг
ареолы тоже чуть шероховатее. Средний тон совпадает в пределах +0.5 %
(luma mean 0.5654 vs 0.5598).

**Контроль нормали:** тот же macro, `--normal-strength 0` (нормаль-карта
выключена): MAE 5.05/255, PSNR 29.47 дБ, SSIM 0.8114, luma corr 0.9541 —
**хуже**, чем с картой (31.06 / 0.8858). Значит, нормаль-карта несёт реальный
микрорельеф pass 99, а не только шум; остаточное расхождение — это
разрешение/фильтрация, а не «лишняя» карта. Метрику подгонкой нормали не
улучшали.

## Verdict — что именно «viable» и где предел

**Viable:** да.
1. Замкнут конвейер «BSNN STL → upright/apex → UV → 6 карт → texture-only
   материал → рендер» без процедурных масок/шума/bump в surface path (audit
   графа: только image texture + арифметика). Это тот же UV/PBR/SSS-набор и
   формулы SSS/coating, что у VSNN pass 100.
2. На **wide** baked воспроизводит pass 99 практически как VSNN: PSNR 38.97 дБ,
   SSIM 0.9644, luma corr 0.9991, MAE 1.36/255; median/mean тон совпадают.
3. Есть стандартные PBR-каналы (albedo/roughness/normal/AO) + маски (sss_mask/
   wet) и новый AO-канал, пригодные для дальнейшего look-dev/инженерного
   прототипа (пока офлайн: 2048², 8/16-bit, без мип-цепочек).

**Честные отличия и предел (macro):**
- **Разрешение — главный предел.** 0.0789 м² поверхности на 2048² при 66.5 %
  покрытия даёт **5.94 px/mm** (p95 6.09), тогда как macro-кадр 1200×1500
  с 110 мм/0.286 м — это ~16 px/mm. Нормаль/roughness-микрорельеф (поры 2500,
  cobblestone 1150, grain 3200, Montgomery) на 2.7× ниже плотности рендера →
  алиасинг: «песчаная» ареола, резкие светлые крапинки, менее читаемые
  железы. У VSNN было 10.1 px/mm на 0.022 м² (и ~15 px/mm рендера, 1.5×) —
  поэтому там SSIM 0.958, а здесь на macro 0.886.
- **Wide** при ~4.3 px/mm рендера оказывается ниже плотности карты (5.94) —
  поэтому он близок к pass 99. Т.е. набор «достаточен для общего плана», но
  не для макро-кропа ареолы.
- **Normal map:** 9 вырожденных текселей (z≤0) заменены на плоскую нормаль
  (см. `normal_repair`); max tilt после — 51.5°. Normal 8-bit — как в
  закоммиченном VSNN-наборе (16-bit на груди не проверяли); 2 текселя из
  4 194 304 дают sub-LSB jitter между re-bake (1/255, G-канал) — см.
  «Воспроизводимость».
- **UV:** 378 островов (293 ≤5 tris — крошки), 4068 seam-рёбер; 9
  overlap-текселей (0.0003 %), все вне macro-кадра (верхняя грудь/правый
  край патча); на wide/other view их не проверяли отдельно. 66° (как VSNN)
  дал видимый fold на ареоле → 42°.
- **AO** — новый per-vertex BVH-AO (48 лучей/22 мм), а не per-texel
  ray-traced; в pass 99 его не было. Вклад в кадр слабый (`--ao-strength 0.15`,
  mean AO 0.98); контроль AO=0 не делался.
- **Маски/значения не ground truth:** `sss_mask`/`wet` — геометрические
  areola/nipple-поля, подобранные под pass-99 SSS/coat; толщина кожи/влага не
  измерялись. SSS Scale=1.0 без модуляции (в отличие от VSNN 0.85..1.30).
  albedo/roughness — bake эвристического pass-99 материала, а не фото-текстуры.
- **Орнамент на правом соске** (viewer-right) остаётся частью геометрии STL:
  геометрия не тронута, **metal-маски нет**, шейдится как кожа/рубец — как и в
  pass 99; в macro (normal apex) он не в кадре, в wide читается как участок
  кожи/рубец.
- **Не сделано:** 4096² (дало бы ~11.9 px/mm и, вероятно, сняло бы macro-предел),
  height/thickness-карты, мип-цепочки/упаковка под движок, threeq-кадр
  baked, body-context, сравнение с pass 94/98 на равном свете, вопрос
  «какой кадр лучше» — не решался. Фотореализм не достигнут (как и pass 99–106).
- **Не изменено:** `scan_chest_scene.py` (pass 99), `bake_scan_pbr.py` (VSNN),
  `verify_scan_pbr.py`, все существующие docs/ассеты. Новые 3 скрипта, 8
  derived-файлов, docs-копии и этот md — единственные добавления.

## Верификация и воспроизводимость

- `verify_scan_pbr.py --prefix bsn_865997 --mesh /private/tmp/voxy-photoreal/mesh/scan_chest_pass99.json`
  → **VERIFY PASS (124/124 checks)**, `ok: true`, `failures: []`
  (`photoreal-pass-100-baked-pbr-breast-verify.json`): 6 файлов/размеры/sha256,
  IHDR (2048×2048, 8/16-bit, 1/3 канала), CRC/zlib/filters PNG, статистики
  против манифеста, UV-порядок/границы/площадь/zero-area/raster coverage,
  normal map (mean length 1.0002, z≤0 = 0 %). (Проверка zero-area: 0;
  нормаль: `frac_z_negative=0.0`.)
- **Детерминизм:** повторный bake 42° в `/private/tmp/voxy-photoreal/breast_pass100_rebake42`
  (50.9 с): `bsn_865997_uv.npz`, albedo, roughness, AO, sss_mask, wet —
  **байт-в-байт same**; normal — **2 текселя из 4 194 304** отличаются на
  1/255 (G-канал, sub-LSB), manifest отличается только `mesh_json` (иной
  путь) и `maps[normal].bytes/sha256`. Тот же характер, что у VSNN (3–4
  текселя). Манифест фиксирует хеши закоммиченных карт; после re-bake
  используйте `--no-hash-check` у baked-scene.
- `python -m py_compile` для трёх новых скриптов — OK.
- Время (CPU, при высокой фоновой нагрузке): bake 42° ≈ 51–57 с; macro-рендер
  ≈ 39 с; wide-рендер ≈ 30 с; post ≈ 1 с; board/metrics ≈ 4 с; verify ≈ 2 с.
  (pass 99 macro в тех же условиях занимал ~299 с — baked-материал дешевле в
  рендере: нет процедурных нод.)
- Исходник: CC0 STL `assets/anatomy/we-are-beautiful/865997-BSNN-1_surface.stl`
  (sha256 `1e763e25983c8b7e…`); upright/apex-путь — `scan_chest_scene.py`
  (apex seeds `normal=(-0.0895, 0.0125)`, `pierced=(0.0397, 0.0145)` в
  нецентрированном кадре, SCALE=0.0028). Центр после центрирования:
  (−0.024902, −0.193632, 0.013492).

## Next

1. 4096²-вариант (≈11.9 px/mm) — должен снять основную часть macro-расхождения
   (в первую очередь normal/roughness; можно 2048 albedo/AO + 4096 normal).
2. Перепроверить остаточные 9 overlap-текселей и seams на threeq/oblique;
   при желании — вынести крошечные острова и перепаковать.
3. Height/thickness-карта и SSS-профиль (для груди — только через геометрию/
   маски, измерений нет).
4. Сравнить baked с pass 94/98 на равном свете; решить, идёт ли baked-путь в
   best-of или остаётся альтернативным материалом.
