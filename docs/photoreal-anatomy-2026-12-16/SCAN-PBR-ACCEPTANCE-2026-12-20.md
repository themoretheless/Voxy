# Photoreal anatomy — scan/PBR/SSS base: сводка и блокер (2026-12-20)

Цель «довести фотореалистичный рендер анатомии до уровня Blender» после
раундов 1–10 **не достигнута**. Ниже — что реально сделано и почему
дальнейший качественный скачок упирается в данные.

## Что сделано (подтверждено рендерами/метриками)

| Блок | Артефакт | Доказательство |
|---|---|---|
| CC0-сканы | `assets/anatomy/we-are-beautiful/` (VSNN, VLNN, BSNN STL; CC0, provenance/SHA-256) | `fetch_we_are_beautiful_scans.py --check`; `photoreal-pass-97.md` |
| STL→look-dev | `prep_scan_probe.py`, scan_pelvis_scene.py, scan_chest_scene.py | pass 99-vulva/breast-scan (scan-derived masks v4, SSS/wet material) |
| UV/PBR/SSS VSNN | 2048² + 4096² maps (`derived/`, `derived/hi4096/`), `bake_scan_pbr.py` | verify 124/124; pass 100 baked (37.49 dB / 0.958), 4096 close (39.67 dB / 0.979) |
| UV/PBR/SSS BSNN | 2048² + 4096² maps (`derived/`, `derived/hi4096/`), `bake_scan_chest_pbr.py` | verify 124/124; wide 38.97 dB / 0.964; macro 31.06→33.28 dB (4096) |
| Thickness/height | `derived/extras/` VSNN+BSNN, `bake_scan_thickness.py` | verify 76/76; proxy (open surface), no SSS gain |
| SSS fix | `scan_pelvis_baked_scene.py`: снят clamp у Subsurface Scale (0.85..1.0→0.85..1.30) | pass 104: PSNR 39.674→39.742, MAE 1.420→1.405 |
| High-res | 1600×2400 VSNN close (96 spp) | `photoreal-pass-102-baked4096-1600.md` |
| Отрицательные результаты | old-mask transfer, scan hair (500/1500/tuned A/B/C), droplets, thickness SSS | pass 98, 103, 105; задокументированы |

## Что всё ещё не так (блокер)

1. **Нет измеренных/фото-производных PBR/SSS-карт.** Все карты — запечённые
   эвристики pass 99 (цвета/пороги подобраны по скану/референсам); SSS-радиусы
   не измерены. CC0-сканы — positions-only STL (нет UV, albedo, normal,
   roughness, SSS, толщины). Без лицензированного скана с PBR/SSS-картами или
   разрешённых фото-референсов качественный скачок невозможен.
2. **Сканы — открытые surface-патчи** без тела: нет body-context, у груди
   открытые края и орнамент-рубец; вписать в тело не сделано.
3. **Волосы/капли** на скане не воспроизведены: old-mask перенос отклонён,
   scan-hair (up to 4000 strands) на 1200×1800 выглядит как редкие проволоки;
   капли не по месту.
4. **Старый процедурный best-of pass 94/98 всё ещё сильнее** как кадр
   (анатомия/свет/волосы/тональный диапазон). Baked-путь — альтернативный
   материал, не новый best-of; фотореализм не заявлен.
5. **В in-engine Voxy не перенесено** (только offline Blender/Cycles look-dev).

## Что разблокирует

- лицензированный анатомический скан/скульпт **с UV + измеренными PBR/SSS**;
- либо разрешение на конкретные фото-референсы/текстуры (не как пиксели без прав);
- либо сознательное принятие текущего scan-пути как «альтернативного look-dev»
  и переключение на другую задачу (in-engine порт/body-context).

**Итог:** фундамент (скан+PBR+SSS+рендеры) собран и проверен; цель
«фотореализм уровня Blender» — нет. Не отмечать как достигнутую.

## Проверка внешних CC0-источников 2026-12-21 (после паузы)

- **wearebeautiful-models / wearebeautiful-surfaces** (GitHub): в модели 865997
  только `surface.stl.gz`, `surface-low/med`, `solid.stl.gz`, manifest и
  `screenshot.jpg`. Скриншоты — плоский фиолетовый меш (не фото-текстура).
  UV/PBR/SSS/текстур нет. Манифест — метаданные модели, не карты.
- **MakeHuman system assets CC0** (zip 268 МБ): у скинов только diffuse
  (обычно 2048², например `young_lightskinned_female_diffuse.png`), **нет**
  normal/roughness/SSS-карт; UV-развёртка MakeHuman не совместима с UV сканов.
  Как источник «измеренных PBR/SSS» не подходит; максимум — ручной референс.
- **CraftPBR CC0 human skin**: 1K AI-сгенерированные PBR-карты (albedo/normal/
  roughness/height), seamless; это не измеренный скан и не фото-производная
  текстура, к UV сканов не привязано. Не использовано.
- Вывод: бесплатного лицензированного источника «скан + UV + измеренные
  PBR/SSS» найти не удалось; блокер не снят.

## Обновление 21 декабря: итоговые доски

- VSNN: [scan_vulva_candidates_board_2026-12-21.png](scan_vulva_candidates_board_2026-12-21.png)
  (pass 94 | 99 | 104 | 107 | 108); лучший комбинированный scan-кандидат — pass 108
  (hi4096 + SSS fix + clumped hair), но old pass 94 всё ещё богаче.
- BSNN: [scan_breast_candidates_board_2026-12-21.png](scan_breast_candidates_board_2026-12-21.png)
  (pass 98 | 99 | 100 | 101; wide и macro); 4096 wide — 41.61 dB / 0.982,
  macro — 33.28 dB / 0.939 против pass 99; old pass 98 всё ещё богаче.
- `hi4096` рекомендован для финальных close/wide; default 2048 оставлен ради размера.
