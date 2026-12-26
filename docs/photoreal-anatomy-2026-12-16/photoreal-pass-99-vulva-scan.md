# Pass 99 — VSNN CC0-вульва: скано-специфичные маски v4 + отдельный материал

Дата: 2026-12-20. Работа в чистом worktree `/tmp/voxy-scanv` (HEAD `cf19a283`), без коммита.
Продолжение pass 97/98. Учтены pass 100–106 (другая сессия, незакоммиченные, main worktree):
их лучший скан-кадр — `scan_vulva_cc0_pass105_oblique.png`; в pass 102/103 волосы и капли
на скане отклонены; v2/v3-маски стартуют со сглаженного старого wet-поля (k-NN перенос).

**Фотореализм не достигнут.** Ниже — что именно добавлено, что улучшилось и что всё ещё
не так.

## Что нового относительно pass 97–105

- Новый скрипт **`tools/photoreal-anatomy/scan_pelvis_scene.py`** (Cycles, CPU):
  * маски **полностью выводятся из скана** — без старого `tones`/`wet`/`rough`/`patch`
    и без k-NN-переноса: BVH ambient occlusion (48 лучей, 2.2 см) + знаковая
    cotan-кривизна (Лапласиан·нормаль) + координатная «чаша» вульвы;
  * новый материал: Principled BSDF с `RANDOM_WALK_SKIN` SSS, wet-coat по `wet`,
    шероховатость, mottling/вены/эритема, Fordyce-точки, 4-слойный bump
    (макро-морщины → микроскладки → поры → зерно);
  * камера/свет/world/DOF, ручной look-at с up=+Z; view-пресеты `close`/`oblique`/`wide`;
  * `--hair` — опциональная scan-field система (см. ниже), в финальные кандидаты не взята.
- Композиции pass 105 (`oblique`) и pass 103 (`wide`) воспроизведены 1:1 (камера, линза,
  f/14, area-светильники), чтобы получить прямое A/B «их материал → наш материал».
  Третий кандидат — своя close-камера (центрированная, `--shade outward`).
- Найдена и описана особенность нормалей `prep_scan_probe.py` (см. раздел «Нормали»).

## Файлы pass 99

Скрипт:
- `tools/photoreal-anatomy/scan_pelvis_scene.py`

Результаты (рабочая папка):
- `/private/tmp/voxy-photoreal/renders/scan_vulva_pass99_close.png` — **лучший кандидат**
  (1200×1800, 64 spp, outward-нормали + фронтальный свет, DOF f/22)
- `/private/tmp/voxy-photoreal/renders/scan_vulva_pass99_oblique.png` — камера/свет pass 105
- `/private/tmp/voxy-photoreal/renders/scan_vulva_pass99_wide.png` — камера/свет pass 103
- `*_raw.png` — сырые 16-bit Cycles-рендеры этих трёх кадров (до post)
- `/private/tmp/voxy-photoreal/renders/scan_vulva_pass99_comparison.png` — 8-панельная A/B-доска
- `/private/tmp/voxy-photoreal/renders/scan_vulva_pass99_masks.png` — диагностика масок (2×2)
- `/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json` — свежий вывод `prep_scan_probe.py`
- `/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99_fields.npz` — поля `mucosa/wet/erythema/ao/curv/...`
- копии в docs: `scan_vulva_pass99_{close,oblique,wide,masks}.png`,
  `comparison_scan_vulva_pass99.png`

## Воспроизведение

```sh
cd /tmp/voxy-scanv
PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
B=/Applications/Blender.app/Contents/MacOS/Blender
M=/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json
R=/private/tmp/voxy-photoreal/renders

$PY tools/photoreal-anatomy/prep_scan_probe.py --scan vulva-stand --out $M
# 18312 verts, 35525 tris, bbox [-0.052 -0.121 -0.050] .. [0.068 0.000 0.068]

# 1) oblique: камера/свет pass 105, нормали скана как отдаёт prep (--shade prep)
$B --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_scene.py -- \
  --mesh $M --out $R/scan_vulva_pass99_oblique_raw.png --view oblique \
  --resx 1000 --resy 1400 --samples 64 --shade prep --light soft --exposure 0.42 \
  --dump-fields /private/tmp/voxy-photoreal/mesh/scan_vulva_pass99_fields.npz

# 2) wide: камера/свет pass 103
$B --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_scene.py -- \
  --mesh $M --out $R/scan_vulva_pass99_wide_raw.png --view wide \
  --resx 1000 --resy 1300 --samples 64 --shade prep --light soft --exposure 0.42

# 3) close: своя центрированная камера, outward-нормали, фронтальный свет
$B --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_scene.py -- \
  --mesh $M --out $R/scan_vulva_pass99_close_raw.png --view close \
  --resx 1200 --resy 1800 --samples 64 --shade outward --light front --exposure 0.0

# post (post_process.py из этого worktree; без clarity — её в нём нет)
$PY tools/photoreal-anatomy/post_process.py $R/scan_vulva_pass99_oblique_raw.png $R/scan_vulva_pass99_oblique.png \
  --exposure 2.3 --contrast 1.07 --saturation 1.02 --warmth 0.012 --bloom 0.14 --vignette 0.22 --grain 0.009 --sharpen 0.45
$PY tools/photoreal-anatomy/post_process.py $R/scan_vulva_pass99_wide_raw.png $R/scan_vulva_pass99_wide.png \
  --exposure 2.3 --contrast 1.07 --saturation 1.02 --warmth 0.012 --bloom 0.14 --vignette 0.22 --grain 0.009 --sharpen 0.45
$PY tools/photoreal-anatomy/post_process.py $R/scan_vulva_pass99_close_raw.png $R/scan_vulva_pass99_close.png \
  --exposure 1.06 --contrast 1.08 --saturation 0.97 --warmth 0.008 --bloom 0.12 --vignette 0.24 --grain 0.007 --sharpen 0.38
```

Cycles: CPU, 64 spp, adaptive 0.02 (min 8), OIDN denoise, max_bounces 8 / diffuse 4 /
glossy 6 / transmission 6, AgX `look=None`, 16-bit PNG, seed 9917.
Время (CPU, параллельно шла другая сессия): oblique 83.5 с, wide 68.7 с, close 194.2 с
(включая ~3 с на AO/маски). `python -m py_compile` — OK; все три рендера запущены из
чистого worktree `/tmp/voxy-scanv`.

## Скано-специфичные поля (без старого переноса)

Все поля — float point attributes; считаются из `positions/normals/indices` скана.

- `ao` — ambient occlusion: 48 косинусно-взвешенных лучей по полушарию, BVH, max 2.2 см,
  origin +0.45 мм по нормали, вращение по вершине от фиксированного seed 9917;
  1 = открыто. p1/p50 = 0.375/1.0; p5 = 0.75; минимум 0.208 в глубине преддверия.
  Нормали для AO всегда «наружные» (к камере, −Y), независимо от `--shade`.
- `curv` — знаковая средняя кривизна: cotan-Лапласиан·нормаль / средняя длина ребра
  (среднее ребро 1.21 мм); **>0 = вогнутая складка**, <0 = выпуклые labia/clitoris.
  p1/p50/p99 = −0.132 / 0.003 / 0.09.
- Координатная «чаша» вульвы вокруг anchor (0, −0.0605, 0.030): `u=x/0.0205`,
  `v=(z−0.028)/0.0305`, `r=sqrt(u²+v²)`, `region=sstep(1.18,0.62,r)`
  (полная внутри r<0.62, ноль при r>1.18: x≈±0.014 → ±0.024 м, z≈0.009..0.047 → −0.008..0.064).
- `cavity=sstep(0.975,0.50,ao)`, `sulcus=sstep(0.012,0.080,curv)`.
- **`mucosa`** `= region * clip(0.20 + 0.68*cavity + 0.38*sulcus, 0, 1)`
  — >0.5 у **1012** вершин (5.5 %), sum 1320.6.
- **`wet`** `= region * sstep(0.18,0.70, 0.80*cavity + 0.38*sulcus)` — >0.5 у **933** вершин.
- **`erythema`** `= sstep(1.45,0.68,r) * clip(0.30 + 0.52*cavity + 0.30*sulcus,0,1)`
  — >0.5 у **1135** вершин (широкий мягкий румянец).
- В шейдере граница `mucosa` дополнительно «эродируется» шумом (Noise scale 95,
  detail 4, distortion 0.35): `fac = clamp(mucosa + (n−0.5)*0.26)` — без жёсткого овала.
- Значения, координаты и пороги подобраны по диаграммам `clay_concav_*` и AO-таблице
  для VSNN после `prep_scan_probe`; это не измеренная ground-truth-разметка.

Диагностика: `scan_vulva_pass99_masks.png` (mucosa / wet / erythema / AO; тот же ракурс,
что clay-диагностика). Видно, что маска садится на реальную «каплю» вульвы: дуга
капюшона, glans, labia minora и преддверие, а не на старый треугольник.

## Материал (Principled BSDF, RANDOM_WALK_SKIN)

- База (линейный RGB): кожа `srgb(0.79, 0.615, 0.525)`, mucosa `srgb(0.625, 0.345, 0.315)`,
  blush-множитель `(1.11, 0.80, 0.755)` × `erythema` (factor 0.58), вены `(0.76,0.79,0.89)`
  × слабый полосатый шум (55, distortion 1.0, factor 0.15).
- Mottling: noise 28 / 110 / 650 (object coords, distortion 0.4/0.25/0.2) → multiply-рампы
  0.80–1.14 / 0.86–1.11 / 0.93–1.07; mucosa — отдельный шум 140 и 420; граница mucosa
  эродирована (выше).
- Fordyce-точки: Voronoi F1 scale 640, d<0.13, ×`mucosa` ×0.30, светлее ×(1.22,1.10,1.06).
- Roughness: 0.465 (сухая кожа) → 0.295 (mucosa) → ×0.72 до ~0.135 (wet); ±0.20/0.10 шум.
- SSS: `Subsurface Weight` 0.15 → 0.35 по mucosa; `Subsurface Radius`
  (3.8, 1.25, 0.70) мм, scale 1.0; IOR 1.42; Specular IOR Level 0.45.
- Coat: `0.035 + 0.22*mucosa + 0.38*wet` (макс ~0.63); Coat Roughness
  `0.29 − 0.10*mucosa − 0.11*wet`; Coat IOR 1.33. Sheen 0.11 (dry), tint (1,0.85,0.72).
- Bump (цепочка Bump → Normal): макро-морщины noise 170 (strength 0.20, 1.2 мм) →
  микроскладки noise 820 с z-растяжением 0.22 (0.34, 0.70 мм; +45 % на mucosa) →
  поры Voronoi F1 2600 (0.44, 0.32 мм; ×(1−0.82*mucosa)) → зерно noise 3300
  (0.20, 0.22 мм).
- `--hair` (не в финале): scan-field на mons (z 0.036–0.062) и латеральных labia majora
  (|x| 0.010–0.038), минус mucosa (×1−0.95*sstep(...)), только front-facing; 700 прядей
  × 6 точек, длина 3–9 мм, curl 0.42, Hair BSDF melanin 0.72. Низкорезная проба показала,
  что корни ложатся на mons/латеральные зоны и не лезут на mucosa, но вид «жидковатый»;
  после отклонения волос в pass 102/103 в кандидаты не брался. Капли не добавлялись.

## Свет / камера / рендер

- HDRI: `assets/hdr/studio_small_03_1k.hdr` @0.075, rotation 120° (как в старом pelvis-скрипте);
  тёмный backdrop-плоскость y=0.34 (`0.028,0.026,0.028`, rough 0.75).
- Area-светильники, цель T=(0,−0.0612,0.030), `--light soft` (как pass 24/105):
  Key (−0.115,−0.160,0.145) 0.62·0.92 W, 0.105 м, (1.0,0.91,0.82);
  Fill (0.125,−0.165,0.020) 0.075 W, 0.16 м, (0.86,0.92,1.0);
  Rim (0.045,−0.050,0.155) 0.18 W, 0.06 м, (1.0,0.78,0.64).
- `--light front` (для close, outward-нормалей): Key (−0.115,−0.195,0.045) 0.55 W, 0.07 м,
  (1.0,0.93,0.85); Fill (0.115,−0.190,0.015) 0.055 W, 0.12 м, (0.82,0.90,1.0);
  Rim (0.060,−0.070,0.040) 0.15 W, 0.045 м, (1.0,0.78,0.66);
  Bounce (0,−0.175,−0.055) 0.03 W, 0.10 м, (1.0,0.86,0.76).
- Камера: sensor_fit VERTICAL, sensor_height 24 мм, ручной look-at с up=+Z, DOF вкл.,
  focus_distance = |eye−target|, blades 7.

| view | eye | target | lens | f-stop | focus, м |
|---|---|---|---|---|---|
| close | (0.0015, −0.172, 0.0310) | (0, −0.0605, 0.0300) | 37.5 | f/22 | 0.1115 |
| oblique | (0.060, −0.185, 0.0450) | (0, −0.0600, 0.0280) | 50 | f/14 | 0.1397 |
| wide | (0, −0.200, 0.0400) | (0, −0.0600, 0.0300) | 45 | f/14 | 0.1404 |

- `--shade outward` (close): обход и нормали развёрнуты к камере (−Y), mean N≈(0,−0.45,−0.61).
- `--shade prep` (oblique, wide): нормали/обход как отдаёт `prep_scan_probe.py` — как в
  pass 100–105 (mean N≈(0,+0.45,+0.61)); см. «Нормали».

## Нормали скана — важная находка

`prep_scan_probe.py` строит нормали из обхода STL. У VSNN после преобразования **98.2 %
треугольников имеют fn_y>0**, mean N=(−0.012,+0.446,+0.613): нормали смотрят +Y (внутрь
тела / от камеры −Y). Из-за этого:

- pass 100–105, используя `normals_split_custom_set_from_vertices` как есть, фактически
  шейдили «обратную» сторону листа; верхний soft-key (`N·L`) при этом положителен
  (mons: N≈(0,+0.44,+0.87), L_key≈(−0.59,−0.51,0.59) → +0.29), поэтому их верхний свет
  «работает».
- Для outward-нормалей (mean N≈(0,−0.45,−0.61)) старый верхний key даёт N·L<0
  (key сверху фактически за поверхностью), поэтому в `scan_pelvis_scene.py` для close
  есть отдельный `--light front` (опущенные key/fill/bounce). AO и маски всегда считаются
  по outward-нормалям и от `--shade` не зависят.
- `--shade prep` оставлен только для A/B с pass 105/103 (и чтобы не менять их свет).
  Для «физически честного» рендера предпочтителен outward-вариант (close); при `--shade
  prep` random-walk SSS работает с нормалями «внутрь» — визуально артефактов не замечено,
  но это неоднозначность открытого патча, а не проверенная модель.

## Цифры (sRGB, после post; медиана RGB / luma p10–p50–p90)

| кадр | размер | RGB med | luma p10/50/90 |
|---|---|---|---|
| pass 94 procedural best-of | 1200×1800 | .757/.569/.486 | .344/.604/.744 |
| pass 97 probe (old k-NN transfer) | 700×1050 | .439/.318/.267 | .243/.340/.393 |
| pass 98 raw (old wet ×0.35) | 1200×1800 | .439/.318/.267 | .247/.342/.392 |
| pass 100 masked | 1000×1500 | .624/.412/.333 | .357/.456/.544 |
| pass 101 curvature | 1000×1500 | .631/.416/.337 | .359/.461/.548 |
| pass 103 wide (other session) | 1000×1300 | .631/.431/.349 | .365/.471/.565 |
| pass 105 oblique (other session) | 1000×1400 | .651/.443/.361 | .391/.485/.579 |
| **pass 99 oblique** | 1000×1400 | .686/.451/.361 | .254/.498/.633 |
| **pass 99 wide** | 1000×1300 | .659/.439/.349 | .278/.482/.608 |
| **pass 99 close** | 1200×1800 | .698/.506/.424 | .441/.541/.637 |

Наш oblique/wide после post чуть светлее по медиане, но с более глубокими тенями
(p10 .25–.28 против .37–.39 у pass 103/105). Close — самый ровный по тону.

## Честный итог

**Что улучшилось vs pass 97/98:** ушли розовый «треугольник» и чужие волосы; mucosa
садится на реальную геометрию (AO-полость + вогнутые складки) и имеет мягкую, эродированную
шумом границу; wet-блеск локализован в преддверии/складках; появились SSS random-walk,
wet coat, mottling/вены/эритема, Fordyce-точки, 4-слойный bump; метаданные/маски
воспроизводимы (seed, пороги в коде).

**Vs pass 100–105 (та же камера/свет):** маски v4 — полностью скановые (v2/v3 начинались
со старого wet-приора); материал даёт сильнее разделение кожа/мукоза и мокрый блик, богаче
цветовая вариативность. Но A/B не идеально контрольный: в чистом worktree нет room-HDRI
(hotel/lythwood) и `clarity` в post_process.py — использован `studio_small_03_1k` @0.075 и
старый post без clarity; экспозиция post подобрана (2.3) под наш более тёмный raw.
Камера/линза/области-светильники совпадают. По общему впечатлению **pass 105 остаётся
более спокойным/фотографичным скан-кадром** (как и записано в pass 106); наш oblique/wide —
альтернативный материал v4: контрастнее, краснее/влажнее, с более явной mucosa, но и с
более тяжёлыми тенями. Безоговорочного выигрыша нет.

**Vs pass 94 (старый procedural best-of):** всё ещё **уступает как «фото»**. У pass 94
крупнее и драматичнее анатомия (пусть и процедурная), волосы/капли, шире тональный диапазон
(luma p10/90 .34/.74 против .44/.64 у close), резче свет. У скана честная геометрия, но
анатомия «innie» (малые labia minora, большой гладкий mons в кадре), материалам не хватает
PBR-текстур, волос и телесного контекста. Фотореализм не достигнут.

**Что ещё не так / ограничения:**
- открытый патч: в wide/oblique снизу слева виден тёмный край/силуэт (у close — чёрный
  уголок внизу слева); тела/бёдер/фона как в pass 105 нет; в кадре много гладкого mons;
- нет волос и капель (волосы дважды отклонены в pass 102/103; наша опциональная
  scan-field-система тоже не убедила на низком разрезе);
- нет UV/PBR-карт (albedo/normal/roughness/height/SSS) — всё процедурное; bump не
  повторяет реальный микрорельеф скана; SSS-радиусы не измерены;
- маски/пороги — эвристика под конкретный VSNN после `prep_scan_probe`, не ground truth;
  `region` привязан к look-dev координатам (anchor 0,−0.0605,0.03);
- DOF f/14–22 смягчает часть рельефа; SSS/шум дают «пластиковость» на крупных планах;
- тестировался только VSNN (не VLNN/BSNN); в clean worktree не было room-HDRI и
  обновлённого post_process.py.

**Next:** UV/triplanar-бейк albedo/normal/roughness/height/SSS из этих же полей; реальные
PBR-текстуры скана; посадка в body-context; сравнение с pass 94/105 на одинаковом свете.
