# VOXY — photoreal anatomy look-dev: best-of / status (pass 108)

Дата: 2026-12-16. Генерация **с нуля** (Blender/Cycles + процедурные меши/шейдеры/пост);
фото из `nyash` — только референсы (в репозиторий не копируются, пиксели не используются).
Итог: **улучшенный офлайн-лоокдев, не фотореализм**; блокирующее условие — нет пригодной
базовой анатомии/скана и PBR/SSS-карт (см. [`BLOCKER.md`](BLOCKER.md)).

## Лучшие кадры (pass 99 / 108)

| Категория | Файл | Проход | Что важно | Цифры (медиана sRGB / sat / luma / p10–p90) |
| --- | --- | --- | --- | --- |
| Вульва, мягкий свет + DOF (лучший close-up) | [`labia_photoreal_pass94_soft.png`](labia_photoreal_pass94_soft.png) | 94 | 1200×1800, f/8 DOF; скульпт pass 84/86/87 + микрорельеф pass 93, плоские капли pass 91, плотнее щетина/пушок pass 94 (1400/1100), 18 капель, волосы 12 сегментов, 6 родинок | 0.769 / 0.580 / 0.502 • 0.340 • 0.628 • 0.424–0.757 |
| Вульва, боковое окно + DOF | [`labia_photoreal_pass94_side.png`](labia_photoreal_pass94_side.png) | 94 | 1200×1800; скульпт pass 84/86/87 + микрорельеф pass 93, плоские капли pass 91, плотнее щетина/пушок pass 94, боковой свет/грейд pass 19 | 0.725 / 0.529 / 0.443 • 0.382 • 0.577 • 0.365–0.765 |
| Вульва, верхнее макро (капюшон + minora) | [`labia_photoreal_pass49_soft_edges.png`](labia_photoreal_pass49_soft_edges.png) | 49 | 1200×1800, lens 74, f/13, сглаженный капюшон, нерегулярные края minora | 0.706 / 0.533 / 0.459 • 0.346 • 0.577 • 0.393–0.695 |
| Вульва, макро капюшона/головки | [`labia_photoreal_pass47_hood_soft.png`](labia_photoreal_pass47_hood_soft.png) | 47 | 1200×1800, lens 70, f/13; мягкий край капюшона + нерегулярные складки | 0.753 / 0.600 / 0.533 • 0.287 • 0.636 • 0.436–0.748 |
| Вульва в теле, портрет 3/4 (WIP) | [`body_context_pass85_portrait.png`](body_context_pass85_portrait.png) | 85 | 1200×1600, refined-тело 58k + pass 84 скульпт, складка «губа/бедро», band 12 мм/tuck 1.5 мм, 34 веснушки, ретушь шва x≈871 | 0.667 / 0.490 / 0.408 • 0.400 • 0.530 • 0.329–0.645 |
| Грудь, фронтальный мягкий портрет | [`breasts_photoreal_pass98_soft_frontal.png`](breasts_photoreal_pass98_soft_frontal.png) | 98 | 1400×1750, lens 40, f/3.4, асимметрия, вены 0.42; правый сосок — мягкий бугорок, левый — складчатый (pass 78/79), ареола pass 80, r_nipshade центр 0.95; мягкий свет pass 12 | 0.784 / 0.604 / 0.525 • 0.330 • 0.646 • 0.435–0.763 |
| Грудь, левая 3/4 ареола/сосок (лучший chest) | [`breasts_photoreal_pass80_sculpt_34.png`](breasts_photoreal_pass80_sculpt_34.png) | 80 | 1400×1750, lens 62, f/3.4; реальный скульпт соска (складки, щель, доли, бугорки; pass 78/79), ареола pass 80 (гребни/бугорки, калиброванная пигментация) | 0.737 / 0.584 / 0.522 • 0.284 • 0.621 • 0.507–0.729 |
| Грудь, скользящее макро соска | [`breasts_photoreal_pass80_grazing_soft.png`](breasts_photoreal_pass80_grazing_soft.png) | 80 | 1400×1750, lens 70, f/8; мягкий нижний ключ; складчатый сосок с щелью, ареола с реальными бугорками | 0.733 / 0.569 / 0.506 • 0.293 • 0.609 • 0.531–0.701 |

Заметка pass 107: scan/PBR/SSS-ветка (UV-карты 2048²+4096², толщина/SSS, 1600×2400 close; hair отклонён) — альтернативный путь; текущий best-of остаётся процедурным. См. [`SCAN-PBR-ACCEPTANCE-2026-12-20.md`](SCAN-PBR-ACCEPTANCE-2026-12-20.md).

Заметка pass 97: CC0-скан-базис «We Are Beautiful» (vulva standing/lying, breast) — см. [`photoreal-pass-97.md`](photoreal-pass-97.md); пробы `scan_*_pass97_*.png` — не best-of.

Сводный лист: [`best-of_pass108.png`](best-of_pass108.png) (верх: процедурный best-of pass 94/98; низ: CC0 scan-PBR pass 99–102); [`best-of_pass98.png`](best-of_pass98.png) — только процедурный сет (актуальный набор: вулва pass 94 soft/side, oblique pass 89, body-context pass 85, грудь pass 98 soft и pass 80 3/4/grazing; pass 71/72/74/75 — альтернативы). Текущий сет: [`current-best-set_pass98.png`](current-best-set_pass98.png)
(вульва pass 81 soft + side, грудь pass 80 soft + 3/4). Альтернативы: [`breasts_photoreal_pass98_right_34.png`](breasts_photoreal_pass98_right_34.png) (правый 3/4, правый ключ), [`breasts_photoreal_pass98_threequarter_portrait.png`](breasts_photoreal_pass98_threequarter_portrait.png) (3/4-портрет), [`breasts_photoreal_pass99_areola_macro.png`](breasts_photoreal_pass99_areola_macro.png) (крупное 3/4-макро на актуальном скульпте; pass 56 — старая версия), [`labia_photoreal_pass89_oblique.png`](labia_photoreal_pass89_oblique.png) (косой 3/4 close-up на актуальном скульпте — вошёл в лист pass 90),
[`breasts_photoreal_pass45_areola_folds.png`](breasts_photoreal_pass45_areola_folds.png) (правая ареола),
[`breasts_photoreal_pass72_threequarter_current.png`](breasts_photoreal_pass72_threequarter_current.png) (3/4 портрет, текущий материал), [`breasts_photoreal_pass71_right_areola.png`](breasts_photoreal_pass71_right_areola.png) (правая 3/4-ареола), [`labia_photoreal_pass74_wet_macro.png`](labia_photoreal_pass74_wet_macro.png) (влажное макро складок/интроитуса), [`body_context_pass67_crease.png`](body_context_pass67_crease.png) (body-context landscape),
[`body_context_pass42_oblique.png`](body_context_pass42_oblique.png) / [`body_context_pass43_side_lit.png`](body_context_pass43_side_lit.png) (body-context).

## Что улучшено за pass 29–82

- **Вульва:** вены/тон/DOF; 12-сегментные тонкие волосы; фестоны minora и край капюшона
  сглажены/искривлены (pass 47/49); микрорельеф мукозы (pass 57); 18 капель (UV-сферы);
  6 родинок; wet coat 0.82; Random Walk SSS; верхнее макро и макро капюшона; оба close-up
  (soft pass 58, side pass 59) согласованы с актуальным скульптом; **body-context**: пригонка
  краевой полосы патча к ближайшей поверхности тела (median 0.2 мм), band 12 мм,
  tuck 1.5 мм, внешние нормали к телу, тон/моттлинг правой полосы, «бродячие» волосы,
  3/4-ракурс, ретушь шва; body-context на refined-теле 58k вершин + веснушки/моттлинг (pass 65).
- **Грудь:** вены 0.29→0.42; мягкая асимметрия (левая полнее/ниже); 3/4-портрет; 3/4-ареола
  (правая — pass 45, левая — pass 51/52/53/55/56); искривлённые складки ареолы (pass 45);
  Voronoi-трещины соска (pass 52); лобуляция кончика + впадина соска (pass 55);
  мелкий микрорельеф ареолы (pass 61); мягкий/оконный свет и DOF; фронтальный мягкий
  портрет переснят на актуальном материале (pass 69).
- **Пост:** грейды, bloom/halation/CA/distort/vignette/grain/sharpen; локальная ретушь шва
  (только body-context WIP, задокументирована как пост).

## Честные ограничения (что мешает фотореализму)

- **Вульва:** процедурный скульпт на плоском патче; в body-context — пригнанная полоса,
  остаётся более светлая/гладкая зона справа и пост-ретушь шва; фестоны minora/капюшон —
  синусоидальные (искривлены, но процедурны); капли — UV-сферы; мукоза гладковатая.
- **Грудь:** CC0-манекен; ареола — шейдерный диск с бугорками/складками; сосок — эллипсоид
  с шейдерными трещинами; вены/стрии/пушок/родинки — процедурные.
- **Кожа/волосы:** без измеренных PBR/SSS-карт и UV; волосы — процедурные curves.
- **Поиск ассетов:** CC0-сканов/текстур, пригодных под задачу, не найдено (MakeHuman — упрощённая
  топология; Meshy — стилизованное AI; медицинские — CC BY-SA схемы; ambientCG — нет кожи;
  Summer Engine — неподтверждённые права). См. [`BLOCKER.md`](BLOCKER.md).

## Воспроизведение

- Скрипты: [`tools/photoreal-anatomy`](../../tools/photoreal-anatomy) (`sculpt_vulva.py`,
  `prepare_female.py`, `make_vulva_bridge.py`, `female_pelvis_scene.py`,
  `female_pelvis_side_scene.py`, `female_chest_scene.py`, `female_chest_soft_scene.py`,
  `female_body_fit_scene.py`, `retouch_body_seam.py`, `post_process.py`).
- Blender: `/Applications/Blender.app/Contents/MacOS/Blender`; Cycles ~192 spp; HDRI из
  `assets/hdr` (`VOXY_PHOTOREAL_HDRI` или путь по умолчанию).
- Документация по каждому проходу: `photoreal-pass-<N>.md`; статистика — `reference_stats.json`,
  `report.json`; манифест референсов — `/private/tmp/voxy-photoreal/reference/selection.json`
  (локальные кропы удалены после анализа; в репозитории их нет).
