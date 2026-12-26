# Pass 109 — board кандидатов VSNN close (2026-12-21)

Итоговая доска для выбора: [scan_vulva_candidates_board_2026-12-21.png](scan_vulva_candidates_board_2026-12-21.png)

1. **pass 94 — old procedural best-of**: самый богатый кадр (анатомия, свет, волосы),
   но процедурная геометрия/кожа.
2. **pass 99 — scan v4 material, no hair**: первый хороший скан-кадр; чистый skin,
   но без волос и мягче по тону.
3. **pass 104 — baked hi4096 + SSS fix, no hair**: паритет с pass 99 (PSNR 39.74 dB,
   SSIM 0.9787), UV/PBR/SSS-совместимый путь.
4. **pass 107 — scan v4 + clumped hair**: clumped/curly pubic hair; разреженно/пятнами.
5. **pass 108 — baked hi4096 + clumped hair**: лучший комбинированный scan-кандидат,
   но не Photo-realism и не new best-of.

**Честный вывод:** по «богатству» финального кадра старый процедурный pass 94/98
всё ещё сильнее; scan-путь даёт легитимную реальную геометрию и UV/PBR/SSS-базу
(проверено 124/124 + метрики), но без измеренных карт/body-context/плотных
волос до фотореализма не дотягивает. `hi4096` — рекомендуемый набор для
финальных close-рендеров; default остаётся 2048 ради размера.
