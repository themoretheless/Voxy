# Pass 80 — калибровка пигментации/бугорков ареолы после переделки соска

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 80: после pass 78/79 (реальная геометрия ареолы + бугорки) ареола
стала слишком пёстрой: тёмные точки Монтгомери, блотчи → «сыпь». Калибровка материала.

## Что изменено (`female_chest_scene.py`; soft/graze сцены пересобраны из неё)

- `mont_fac` (тёмные шейдерные точки Монтгомери) 0.50→**0.20**, цвет (0.66,0.42,0.34)→**(0.72,0.50,0.42)**;
  реальные геометрические бугорки остаются.
- Цветовая моттлинг-текстура: noise 560→**360**, амплитуда 0.86–1.10→**0.91–1.07**.
- Тёмный внешний обод ареолы: `r_radial` 0.66/0.55/0.50→**0.78/0.67/0.61**.
- Светлые железистые точки (gland) 0.74→**0.56**.
- Пересняты: soft frontal, left 3/4, grazing (1400×1750, 192 spp).
- **Цифры:** soft frontal **0.784/0.604/0.525** (sat 0.330, luma 0.646, p10/p90 0.434/0.763);
  3/4 **0.737/0.584/0.522** (0.284, 0.621, 0.507/0.729); grazing **0.733/0.569/0.506**
  (0.293, 0.609, 0.531/0.701).
- Сравнения: [`comparison_areola_pass80.png`](comparison_areola_pass80.png) (кроп ареолы до/после),
  [`comparison_breasts_photoreal_pass80.png`](comparison_breasts_photoreal_pass80.png) (soft до/после).

## Честный итог pass 80

**Лучше:** ареола больше не выглядит «сыпью» — светлее, ровнее, меньше тёмных точек, мягче
тёмный обод; на soft-фронтале грудь читается спокойнее и естественнее; складчатый сосок
сохранён. **Остаётся:** ареола/сосок — процедурные (геометрия + шейдер) на CC0-манекене;
микрорельеф кожи и SSS — синтетические; фотореализм не достигнут.

## Файлы pass 80

- [`breasts_photoreal_pass80_sculpt_34.png`](breasts_photoreal_pass80_sculpt_34.png)
- [`breasts_photoreal_pass80_grazing_soft.png`](breasts_photoreal_pass80_grazing_soft.png)
- [`breasts_photoreal_pass80_soft_frontal.png`](breasts_photoreal_pass80_soft_frontal.png)
- [`comparison_areola_pass80.png`](comparison_areola_pass80.png), [`comparison_breasts_photoreal_pass80.png`](comparison_breasts_photoreal_pass80.png), [`current-best-set_pass80.png`](current-best-set_pass80.png)
