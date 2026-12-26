# Unity parity, раунд 42: матрица покрытия REA и актуализация статуса

Дата: 19 декабря 2026 года. Продолжение
[unity-parity-round-41-2026-12-19.md](unity-parity-round-41-2026-12-19.md).
MCP-каталог остаётся **119** (кода/схем не менялось).

## Что добавлено

- [unity-parity-coverage-2026-12-19.md](unity-parity-coverage-2026-12-19.md) —
  матрица покрытия REA-областей (ParticleSystemModule, AudioModule,
  AIModule/Navigation, UnityEngine.UI, Localization, VideoModule, hosts):
  реализовано, номера раундов, остающиеся ограничения; отдельный список
  приоритетных незакрытых пунктов (video containers/audio tracks, mic/webcam/
  HRTF, GPU particle jobs, exact audio presets, full SmartFormat).
- [unity-parity-status-2026-12-18.md](unity-parity-status-2026-12-18.md)
  обновлён до раунда 41: 8198 tests / 119 schemas, раунды 36–41, снята
  устаревшая строка «нет `<size>`» (раунд 39), отмечены auto-bake runtime
  integration (раунд 40) и GIF codec slice (раунд 41).
- Никаких изменений кода, схем или test count; catalog 119.

## Проверка

- HEAD после раунда 41: `c7282c98`; `git status --short` — docs-only изменения
  этого раунда; полный suite/формат/бюджет проверены в раунде 41 (8198 passed,
  0 failed, 433 ignored). Документный раунд не требует пересборки, но финальный
  gate выполнен на том же дереве.
