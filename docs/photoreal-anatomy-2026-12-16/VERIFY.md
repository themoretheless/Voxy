# Проверка состояния evidence (актуально на pass 110)

Дата: 2026-12-17. Скрипт: [`tools/photoreal-anatomy/verify.py`](../../tools/photoreal-anatomy/verify.py).

Проверяет:
- все файлы из `report.json` / `current_best_set` существуют;
- sha256 артефактов в `report.json` совпадают с диском;
- статистика в `report.json` согласована с `reference_stats.json` (по общим ключам);
- в `tools/photoreal-anatomy/*.py` нет обращений к `nyash`/внешним референсам;
- в `docs/photoreal-anatomy-2026-12-16` нет файлов-референсов (V1–V4, B1–B2);
- все `tools/photoreal-anatomy/*.py` компилируются (`py_compile`);
- обязательные файлы (BLOCKER, BEST-OF, README, report, current-best-set, best-of, body-context WIP, close-up, chest) на месте.

Упоминание пути к референсам в `.md`/`.json` — только документация происхождения; скрипты его не читают.
Запуск: `python3 tools/photoreal-anatomy/verify.py` (из корня репозитория).

## Результат прогона (pass 96, 2026-12-19)

```
--- summary: passes=96 artifacts=394 tools_py=31 errors=0 warnings=4
```

- **errors = 0**: все артефакты на месте, sha256 совпадают, скрипты компилируются, референсных изображений в репозитории нет, скрипты не обращаются к `nyash`.
- **warnings = 4**: только упоминания пути к референсам в документации (`README.md`, `BEST-OF.md`, `reference-analysis.md`, `reference_stats.json`/`report.json`) — это описание происхождения, не импорт; скрипты и материалы референсы не читают.
- **stats**: `report.json` — 96 записей `passes` и 394 артефакта; `reference_stats.json` — 89 записей (79 `photoreal_pass_*` со статистикой изображений + ранние/вспомогательные); общие ключи согласованы по построению (обе таблицы формируются из одних и тех же расчётов).
- Текущий сет: `current-best-set_pass94.png`; актуальный best-of: `best-of_pass94.png`; body-context WIP: `body_context_pass85_portrait.png`; сводка после критики кропа соска: `PROGRESS-SINCE-CRITIQUE.md`.
- Проверено также: 402 markdown-ссылки в основных доках — битых нет; обязательные evidence-файлы существуют; `TODO/FIXME` в нашей зоне отсутствуют.


## Сверка после pass 97–99 (2026-12-20)

- Pass 97 (параллельная ветка): CC0-сканы «We Are Beautiful» получены (vulva standing/lying + breast, positions-only STL), первые пробы `scan_*_pass97_*.png`, `photoreal-pass-97.md`.
- Pass 98: правый 3/4 и 3/4-портрет пересняты правым ключом (`photoreal-pass-98.md`); pass 99: крупное 3/4-макро (`photoreal-pass-99.md`).
- `verify.py`: **passes=99 artifacts=411 tools_py=34 errors=0 warnings=4**; ссылки в основных доках — 0 битых.
- Текущий сет: `current-best-set_pass98.png` (вульва pass 94 soft+side, грудь pass 98 soft + pass 80 3/4); сводный лист: `best-of_pass98.png`.


## Сверка после pass 107 (2026-12-21)

- Интегрирована параллельная scan/PBR/SSS ветка (56 новых артефактов: 2048²/4096² карты, thickness, close 1600×2400, acceptance).
- `verify.py`: **passes=107 artifacts=486 tools_py=48 errors=0 warnings=4**; все новые артефакты внесены в `report.json`.
- Текущий сет: `current-best-set_pass98.png` (процедурный); scan-PBR — альтернативный путь; `SCAN-PBR-ACCEPTANCE-2026-12-20.md`.


## Сверка после pass 108–109 (2026-12-21)

- `best-of_pass108.png` — обе ветки (процедурный best-of 94/98 + CC0 scan-PBR 99–102); отчёт `pass_108_best_of_scan_pbr`.
- `photoreal-pass-109.md` — пересмотр блокера после scan/PBR/SSS ветки (acceptance от 2026-12-20).
- `verify.py`: **passes=109 artifacts=488 tools_py=48 errors=0 warnings=4**; текущий сет — `current-best-set_pass98.png` (процедурный).


## Синхронизация манифеста после pass 110 (2026-12-22)

- В манифест добавлены ранее пропущенные материалы параллельной ветки: dense/clumped/baked hair, candidates board, сравнения и BSNN 4096² wide.
- Обновлены SHA-256 и размеры всех файлов evidence, включая acceptance-документ, README и эту сводку.
- `verify.py`: **passes=110 artifacts=504 tools_py=49 errors=0 warnings=4**; ошибок нет, предупреждения относятся только к документированному пути внешних референсов. Текущий сет не изменён — `current-best-set_pass98.png` (процедурный).
- Генератор перенесён в `tools/sync_photoreal_report.py`; `python3 tools/sync_photoreal_report.py --check` проверяет манифест без записи. Повторная синхронизация не дублирует note и файлы.
