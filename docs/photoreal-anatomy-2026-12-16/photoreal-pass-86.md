# Pass 86 — асимметрия малых губ, сильнее продольные rugae, мельче складки капюшона

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 86: после pass 84 — меньше «плавленой» симметрии: асимметрия губ,
выраженнее продольные складки внутренних губ, мелкие поперечные складки у края капюшона.

## Что изменено (`sculpt_vulva.py`, после pass 84 блока)

- **Асимметрия малых губ:** левая полнее/выступает (+0.28 мм наружу, −0.22 мм по X),
  правая чуть площе (−0.16 мм наружу, +0.14 мм по X) в z 0.014–0.038.
- **Продольные rugae внутренних губ:** доп. проход 0.050 мм с модуляцией по Z
  (0.7+0.3·sin) — итого ~0.125 мм на пиках.
- **Складки капюшона:** доп. мелкие поперечные складки 0.085 мм у края (z≈0.0482),
  асимметричная фаза.
- Пересняты soft (камера/грейд pass 58) и side/window (сцена/грейд pass 59); 1200×1800, 192 spp.
- **Цифры:** soft **0.769/0.584/0.502** (sat 0.338, luma 0.628, p10/p90 0.421/0.758);
  side **0.729/0.533/0.447** (0.379, 0.579, 0.365/0.767).
- Сравнения: [`comparison_labia_mid_pass86.jpg`](comparison_labia_mid_pass86.jpg) (100%-кроп
  середины, pass 84 → 86), [`comparison_labia_top_pass86.jpg`](comparison_labia_top_pass86.jpg)
  (100%-кроп капюшона), [`comparison_labia_photoreal_pass86.png`](comparison_labia_photoreal_pass86.png),
  [`comparison_labia_photoreal_pass86_side.png`](comparison_labia_photoreal_pass86_side.png).

## Честный итог pass 86

**Лучше:** левая губа полнее правой (естественная асимметрия); внутренние поверхности
губ и mucosa рельефнее (rugae); край капюшона мельче и нерегулярнее; на 100%-кропах
разница с pass 84 видна. **Остаётся:** форма губ всё ещё процедурная/мягкая; капли —
сферы; кожа без измеренных PBR/SSS. **Фотореализм не достигнут.**

## Файлы pass 86

- [`labia_photoreal_pass86_soft.png`](labia_photoreal_pass86_soft.png), [`labia_photoreal_pass86_side.png`](labia_photoreal_pass86_side.png)
- [`comparison_labia_mid_pass86.jpg`](comparison_labia_mid_pass86.jpg), [`comparison_labia_top_pass86.jpg`](comparison_labia_top_pass86.jpg), [`comparison_labia_photoreal_pass86.png`](comparison_labia_photoreal_pass86.png), [`comparison_labia_photoreal_pass86_side.png`](comparison_labia_photoreal_pass86_side.png), [`current-best-set_pass86.png`](current-best-set_pass86.png)
- Скрипт: `sculpt_vulva.py`
