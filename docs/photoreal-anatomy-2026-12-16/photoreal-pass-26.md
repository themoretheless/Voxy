# Pass 26 — мягкий портрет груди с актуальным материалом ареолы/соска

Дата: 2026-12-16. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 26: перерендерен мягкий (фронтальный) портрет груди с материалом
pass 21 — теперь оба варианта света (мягкий и оконный) используют актуальные бугорки
Монтгомери и радиальные складки соска.

## Что сделано

- **Сцена:** `female_chest_soft_scene.py` — копия актуальной сцены груди с возвращённым
  мягким светом pass 12: key (-0.58, 0.82, 0.60) 11 Вт 0.40 м; fill (0.65, 0.30, 0.55)
  0.70 Вт; rim 4.2 Вт; bounce 0.38 Вт; env 0.075; экспозиция 0.10.
- **Грейд:** pass 12 — exp 1.11, contrast 1.14, pivot 0.54, sat 0.88, warmth 0.01,
  bloom 0.10, vignette 0.21, grain 0.009, sharpen 0.50, CA 0.0008, distort −0.0025,
  halation 0.09, clarity 0.10.
- **Материал:** pass 21 — `gland_fac` 0.74, Voronoi 380, bump 1.02, радиальные складки
  соска `streak_n·a_nipple·0.65`; остальное pass 12/10/6.
- **Цифры:** медиана **0.780 / 0.604 / 0.525**, насыщенность 0.327, яркость 0.650,
  p10/p90 0.400/0.782 — как pass 12 (изменения в микрорельефе ареолы/соска).

## Честный итог pass 26

**Лучше:** оба световых варианта груди (мягкий pass 26 и оконный pass 22) согласованы по
актуальному материалу ареолы/соска; мягкий вариант даёт более широкий тональный диапазон
(p90 0.782 против 0.685 у окна), оконный — более объёмную светотень и медиану ближе к
общему диапазону референсов. **Не фотореализм:** форма груди — CC0-манекен; ареола/сосок/
пушок/стрии — процедурные; кожа без измеренных PBR/SSS-карт; всё офлайн.

## Файлы pass 26

- [`breasts_photoreal_pass26_soft.png`](breasts_photoreal_pass26_soft.png) — 1400×1750, 192 spp
- [`comparison_breasts_photoreal_pass26.png`](comparison_breasts_photoreal_pass26.png) — pass 12 → pass 26
- Оконный вариант: [`breasts_photoreal_pass22_window.png`](breasts_photoreal_pass22_window.png); макро: [`breasts_photoreal_pass21_areola_macro.png`](breasts_photoreal_pass21_areola_macro.png)

Вульва: [`labia_photoreal_pass24.png`](labia_photoreal_pass24.png), [`labia_photoreal_pass25_side_window.png`](labia_photoreal_pass25_side_window.png) (без изменений).
