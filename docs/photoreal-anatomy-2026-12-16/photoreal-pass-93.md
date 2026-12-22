# Pass 93 — сильнее вестибулярные папиллы и cobble головки (мукоза рельефнее)

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 93: на 1:1-кропе мукоза всё ещё читалась гладковатой — усилил реальный
микрорельеф (не только bump).

## Что изменено (`sculpt_vulva.py`, блок pass 81)

- **Вестибулярные папиллы/мукозный cobble:** 68→**120** бугорков; амплитуда 0.06–0.14→
  **0.09–0.19 мм**; σx 0.22–0.42→**0.24–0.46 мм**, σz 0.42–0.70→**0.46–0.76 мм**.
- **Cobble головки клитора:** амплитуда 0.05–0.11→**0.07–0.14 мм** (24 бугорка).
- Пересняты soft (камера/грейд pass 58) и side/window (сцена/грейд pass 59); 1200×1800, 192 spp.
- **Цифры:** soft **0.773/0.584/0.506** (sat 0.335, luma 0.632, p10/p90 0.427/0.760);
  side **0.729/0.537/0.447** (0.377, 0.582, 0.368/0.769).
- Сравнения: [`comparison_vulva_mucosa_pass93.jpg`](comparison_vulva_mucosa_pass93.jpg)
  (1:1 кроп мукозы), [`comparison_labia_photoreal_pass93.png`](comparison_labia_photoreal_pass93.png),
  [`comparison_labia_photoreal_pass93_side.png`](comparison_labia_photoreal_pass93_side.png).

## Честный итог pass 93

**Лучше:** мукоза/преддверие и головка стали заметно бугристее — на 1:1-кропе видны
папиллы и неоднородность, меньше «плавленой» поверхности. **Остаётся:** это всё ещё
процедурные бугорки, не анатомический скан; кожа/волосы/капли без измеренных PBR/SSS.
**Фотореализм не достигнут.**

## Файлы pass 93

- [`labia_photoreal_pass93_soft.png`](labia_photoreal_pass93_soft.png), [`labia_photoreal_pass93_side.png`](labia_photoreal_pass93_side.png)
- [`comparison_vulva_mucosa_pass93.jpg`](comparison_vulva_mucosa_pass93.jpg), [`comparison_labia_photoreal_pass93.png`](comparison_labia_photoreal_pass93.png), [`comparison_labia_photoreal_pass93_side.png`](comparison_labia_photoreal_pass93_side.png), [`current-best-set_pass93.png`](current-best-set_pass93.png)
- Скрипт: `sculpt_vulva.py`
