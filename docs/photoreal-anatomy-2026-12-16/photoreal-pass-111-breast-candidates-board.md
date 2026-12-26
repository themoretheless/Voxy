# Pass 111 — board кандидатов BSNN (2026-12-21)

[scan_breast_candidates_board_2026-12-21.png](scan_breast_candidates_board_2026-12-21.png)

Верхний ряд (macro): pass 98 старый процедурный best-of; pass 99 scan v4
(геометрия из CC0 BSNN, areola/nipple-маски, SSS); pass 101 baked 4096 macro.

Нижний ряд (wide): pass 98 старый процедурный портрет; pass 100 baked 2048
wide; pass 101 baked 4096 wide (PSNR 41.61 dB, SSIM 0.982 против pass99 wide).

**Честный вывод:** старый процедурный pass98 всё ещё богаче по постановке
(анатомия/свет/волосы). Scan-путь даёт реальную геометрию и UV/PBR/SSS-базу,
4096² сокращает разрыв (macro 33.28 dB / 0.939; wide 41.61 dB / 0.982), но
остаются open-patch края, орнамент-рубец (nipper piercing), эвристические
карты, отсутствие body-context и фотореализма. `hi4096` — предпочтительный
набор для финальных кадров.
