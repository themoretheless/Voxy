# Pass 107 — старая clumped/curly pubic-система на VSNN-скане (v4)

Дата: 2026-12-21. Worktree `/tmp/voxy-scanhair` (HEAD `7bbd562c`, без коммита).
Продолжение pass 105-hair-tuned и pass 106-dense-hair: tuned simple scan-hair D
(12000 тонких прядей) всё ещё читается как шерсть/пушок. Проверяем старую
**clumped curly** систему из pass 32/94 (`female_pelvis_scene.py::add_procedural_hair`,
main worktree) на скане VSNN с материалом/масками pass 99 (v4).

**Итог: да, это естественнее D** — видны завитки, пучки и разное направление
волос, а не равномерный «мех». Но кандидат разреженнее и пятнистее D; в best-of
не ставится, pass 99/104 без волос остаётся основным. Фотореализм не достигнут.

## Что сделано

- Новый модуль **`tools/photoreal-anatomy/scan_clumped_hair.py`** — порт старого
  `add_procedural_hair` на скановые массивы (`pos/nrm/tris`, v4 `mucosa`).
  Логика кудрей/пучков/сегментов сохранена:
  * `clump_roots()`: 24 тёмных пучка × ~13 волос + 12 средних × ~11 (радиус
    пучка 2.4/2.6 мм), остальные — одиночные; с корнями на треугольники по
    площади×весу;
  * pubic: **12 сегментов** (13 точек), поворот вокруг `curl_axis`
    (`curl_step` 0.26–0.62 рад/шаг, `rot_axis`), гравитация + боковой наклон
    `sx`; длина `0.0007 + 0.0032·beta(1.4,2.2)^1.15` м (0.7–3.9 мм, 6 % ×1.9);
    радиус 37–67 мкм, taper 0.86;
  * stubble: 4 сегмента, длина 0.22–1.02 мм, радиус 40–60 мкм, taper 0.70;
  * vellus: 4 сегмента, длина 0.30–1.25 мм, радиус 14–22 мкм, taper 0.68;
  * 4 материала Principled Hair BSDF (MELANIN): dark 0.90 / mid 0.72 /
    stubble 0.91 / vellus 0.34 (+tint), Random 0.55 — как в старом скрипте.
- **`tools/photoreal-anatomy/scan_pelvis_scene.py`**: добавлен `--clumped-hair`
  (взаимоисключающий с `--hair`), вызывается после `build_material()` и всегда
  использует outward-массивы `load_scan()`. Флаги: `--clumped-count-scale`
  (default 1.0), `--clumped-length-scale` (1.0), `--clumped-curl-scale` (1.0),
  `--clumped-mask-dx` (0.0070), `--clumped-seed` (20261216). В `SCENE_SUMMARY`
  пишутся `clumped_hair`, `clumped_counts`, `clumped_*`.
- **Счётчики — старые дефолты функции: 2400 pubic (1680 dark + 720 mid) /
  900 stubble / 850 vellus** = 4150 прядей, 39 950 точек (4 curve-объекта).
  (В вызове pass 94 было 2400/1400/1100; здесь взяты дефолты «2400 etc».)

## Маски: что пришлось поправить под скан

Старые маски (mons `z 0.050–0.066, |x|<0.009`; majora `|x| 0.0058–0.0108,
z 0.003–0.040`; perineum `z<0.013, |x|<0.0078`) написаны в той же
look-dev-системе около T=(0,−0.0605,0.03), но под узкий процедурный пелвис.
На скане:
- v4-`mucosa` центроид смещён к **x ≈ +0.0071** (вульва скана на ~7 мм правее
  anchor x=0), `z 0.0008..0.0424` → маски сдвинуты на `dx=0.0070`;
- вульва/лабии скана шире старых полос → x-края расширены (mons до
  `|x−dx| 0.016–0.026`, majora `0.011–0.030`);
- добавлены скановые гейты: `1 − 0.97·sstep(0.05,0.30, mucosa_tri)`,
  front-facing `sstep(0.05,0.35,−fn_y)` и нижний срез `sstep(−0.012,0,z)`.

Итоговые маски (относительно `x−dx`, `z`):

| зона | формула |
|---|---|
| mons | `ss(0.043,0.052,z)·(1−ss(0.063,0.068,z))·(1−ss(0.016,0.026,ax))` |
| majora | `ss(0.011,0.014,ax)·(1−ss(0.021,0.030,ax))·ss(0.000,0.006,z)·(1−ss(0.038,0.050,z))` |
| peri | `ss(0.010,0.002,z)·(1−ss(0.007,0.014,ax))·(1−ss(−0.014,−0.004,z))` |

`w_pubic = clip(0.68·mons + 1.0·majora + 0.50·peri, 0, 1)`; stubble/vellus —
старые комбинации с расширенными полосами (см. `clumped_masks()`).
`CLUMPED_MASKS` из финального прогона: `area_share_pubic 0.2032`,
`stubble 0.1949`, `vellus 0.2230`, `mucosa_mean_pubic 0.036`, `cand_pubic 6881`
(для сравнения: старые маски без сдвига/гейтов давали 35 % площади pubic-маски
с mucosa>0.1 и 17 % с mucosa>0.3).

На 600×900 / 16 spp были пробы трёх ширин: широкая (`share 0.272`) — ровнее,
но разреженно; узкая (`0.156`) — густые пятна; выбрана средняя (`0.203`).
Также пробовались `--clumped-count-scale 1.25` (3000 pubic: заметно гуще и
ровнее) и `--clumped-length-scale 1.15` (почти как база); в финал не взяты,
чтобы остаться на старых 2400/900/850.

## Рендер и файлы

Команда (из `/tmp/voxy-scanhair`; Cycles CPU, 64 spp, 1200×1800, seed 9917,
close-камера pass 99, outward-нормали + `--light front`, f/22, DOF, AgX):

```sh
B=/Applications/Blender.app/Contents/MacOS/Blender
PY=/Users/themoretheless/.dsh/dsh-runtimes/dsh-primary-runtime/dependencies/python/bin/python3
M=/private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json
R=/private/tmp/voxy-photoreal/renders

$B --background --factory-startup --python tools/photoreal-anatomy/scan_pelvis_scene.py -- \
  --mesh $M --out $R/scan_vulva_pass107_clumped_hair_close_raw.png \
  --view close --resx 1200 --resy 1800 --samples 64 --clumped-hair

$PY tools/photoreal-anatomy/post_process.py \
  $R/scan_vulva_pass107_clumped_hair_close_raw.png \
  $R/scan_vulva_pass107_clumped_hair_close.png \
  --exposure 1.06 --contrast 1.08 --saturation 0.97 --warmth 0.008 \
  --bloom 0.12 --vignette 0.24 --grain 0.007 --sharpen 0.38
```

Post — ровно параметры pass 99 close. Время 192.34 с CPU (с AO/масками; 48 AO
лучей, 18312 вершин). Лог: `CLUMPED_MASKS ...`, `CLUMPED_HAIR_ADDED objects 4
points 39950`.

Рабочие файлы (`/private/tmp/voxy-photoreal/renders/`):
- `scan_vulva_pass107_clumped_hair_close.png` — **кандидат** 1200×1800, post;
- `scan_vulva_pass107_clumped_hair_close_raw.png` — raw 16-bit до post;
- `scan_vulva_pass107_clumped_hair_compare.png` — 3-панель 600×900:
  pass 99 (без волос) | pass 106 hairD | pass 107 clumped (он же в docs);
- `scan_vulva_pass107_clumped_hair_crop100.png` — 3-панель 100 %-кропа
  (x 90..590, y 520..1020): pass 99 | hairD | clumped;
- `scan_vulva_pass107_probe1..3*.png`, `..._probe_c125*`, `..._probe_l115*` —
  низкорезные пробы масок/масштабов (600×900, 16 spp).

Копии в docs (`docs/photoreal-anatomy-2026-12-16/`):
- `scan_vulva_pass107_clumped_hair_close.png`
- `comparison_vulva_pass107_clumped_hair.png`
- `scan_vulva_pass107_clumped_hair_crop100.png`

## Оценка (честно)

**Vs pass 106 hairD (12000 тонких прямых прядей):** clumped-система выглядит
естественнее — видны отдельные завитки/дуги, маленькие пучки (по 6–20 волос),
разнонаправленность и разная длина; на 100 %-кропе это читается как pubic
hair, тогда как D — как короткая шерсть/велюр. Волосы не лезут на mucosa
(гейт по v4-полю; центроид mucosa в pubic-маске 0.036).

**Минусы:** кандидат **разреженнее и пятнистее** D. Покрытие: плотнее левый
фланг (x<0) и нижний правый, сверху — полоса mons; есть заметные голые зоны,
особенно справа-сверху (вульва скана смещена вправо, правый фланг почти
упирается в кадр). Верх mons частично вне фокуса DOF (f/22). D покрывает всю
кожу ровнее; если нужна «плотная шерсть», D будет плотнее — но именно она и
выглядит как мех. Спиралей-«проволок» почти нет (в отличие от pass 105).

**Vs pass 99 (без волос):** добавление волос не ломает кожу/мукозу/блик;
медиана RGB: pass 99 `0.698/0.506/0.424`, hairD `0.682/0.482/0.396`,
pass 107 `0.682/0.490/0.404`; luma p10/p50/p90: `0.436/0.540/0.635` →
`0.402/0.519/0.627` (D) → `0.412/0.523/0.631` (107), mean 0.528 → 0.508/0.513.
То есть 107 затемняет кадр чуть меньше D.

**Статус:** **принято относительно D** как более естественный hair-вариант
(завитки/пучки/направление), но это всё ещё не photo-real и не новый best-of;
pass 99/104 без волос остаётся основным кадром. Ограничения: процедурные
кривые без коллизий; маски — эвристика под VSNN; один seed; смотрели только
close (oblique/wide с clumped не рендерились); тонкие vellus/stubble почти не
видны на 600×900 и слабее — на 100 %.

**Next:** если нужен плотнее — `--clumped-count-scale 1.25` (3000 pubic);
попробовать 1400/1100 stubble/vellus как в вызове pass 94; отдельный
clump-нойз для распределения пучков; проверить oblique/wide.
