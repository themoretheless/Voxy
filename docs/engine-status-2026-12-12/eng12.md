# ENG-12 · Сессия, управление и полное сохранение

[Как запустить](../desktop.md#общая-игровая-сессия) ·
[Сервер](../../crates/voxy_editor/src/bin/voxy_server.rs) ·
[Клиент](../../crates/voxy_editor/src/bin/voxy_server/remote.rs)

## R-11 · P0 · M · повтор после ошибки

У [приёмника](../../crates/voxy_scene/src/replication_session.rs) был риск
подтвердить старое или повреждённое состояние и потерять возможность повторить
корректный ответ. Отклонение дельты теперь сохраняет базу и номер последнего
успешного ответа. Правила проверяются также для вызовов в памяти, минующих
декодер. Ответ об отсутствии изменений допустим после первой подтверждённой
копии. Сервер проверяет заголовок, контрольную сумму и данные перед заменой
состояния. Шесть регрессий воспроизводились до исправления.

[Отдельный API с общим ключом](../../crates/voxy_scene/src/replication_session_auth.rs)
получает байты через [getrandom](https://docs.rs/getrandom/0.3.4/getrandom/).
`try_generate` возвращает ошибку при недоступности источника, а вывод отладки
скрывает содержимое ключа. Взаимная проверка сертификатов относится к другому
пути, описанному ниже.

## G-12 · P1 · L · доступ и восстановление по сети

- [Сертификаты](../../crates/voxy_editor/src/bin/voxy_server/tls.rs) проверяются
  в TLS 1.3. Использованы [проверка клиентской цепочки rustls](https://docs.rs/rustls/latest/rustls/server/struct.WebPkiClientVerifier.html),
  проверка имени сервера клиентом и ALPN `voxy-game/1`. Затем по точному конечному
  сертификату назначается роль. Сертификат от того же издателя вне списков
  отклоняется. Внешний адрес требует TLS.
- Для [каждого соединения](../../crates/voxy_editor/src/bin/voxy_server/socket.rs)
  установлен общий пятисекундный бюджет ввода и вывода. Одновременно обслуживаются
  до восьми запросов. Для входных команд выделено 32 места. Номер продвигается
  после успешной постановки в очередь. Публикация показывает отдельно номер
  последней применённой команды и её тик.
- Наблюдатель получает документ сцены. [Полное сохранение](../../crates/voxy_editor/src/bin/voxy_server/checkpoint.rs)
  доступно управляющему. Ожидающие на одной границе шага запросы используют
  одни и те же сериализованные данные. Лимит ответа 16 МиБ. Перед записью
  проверяются контейнер VOXYSAV1 и связь тика с подтверждением ввода.
  Существующий файл не заменяется.

[Проверка через loopback](../../tools/test_replication_desktop.py) использует
раздельные процессы с временными сертификатами. Она закрывает соединение в
середине подтверждения, повторяет запрос, проверяет неизменность тика применения,
отказ в смене команды при повторе и отказ при пропуске номера. Снимки
запрашиваются по частям с задержкой. После вытеснения базы за 120 тиков
сервер снова выдаёт полный снимок. За первой записью сохранения следует
прогон без новых команд. Редактор и плеер воспроизводят этот интервал
по отдельности из первого файла. Результат сравнивается с последним сохранением
сервера целиком, включая контрольную сумму.

[Сетевой тест](../../tools/test_replication_network.py) запускает те же проверки
в двух непривилегированных процессах в отдельных Linux-контейнерах с разными
IP. Используется внутренний мост Docker без публикации портов на хосте.
Образ должен быть доступен локально, содержать Python 3, libasound и libudev
и подходить под архитектуру исполняемых файлов. OpenSSL нужен на хосте.
Тест удаляет созданные им контейнеры, сеть и временные сертификаты.

```sh
cargo test --locked -p voxy_scene replication_session
cargo build --locked --release -p voxy_editor --bin voxy_editor --bin voxy_server -p voxy_app --bin voxy_player
python3 tools/test_replication_desktop.py --bin target/release --output /tmp/voxy-loopback
python3 tools/test_replication_network.py --image "$LOCAL_LINUX_IMAGE" --bin "$LINUX_BIN" --output /tmp/voxy-bridge
```

## Две системы

[Первый сетевой прогон](sessions/preliminary.json) выполнен на ранней
[версии механизма](sessions/preliminary.vpak) до изменения решателя контактов.
Linux ARM64 передал одну команду, несмотря на частично прочитанное подтверждение.
На Linux и на macOS ARM64 каждый из двух хостов игры независимо продолжил
[первое сохранение](sessions/preliminary-initial.slot) на
[158 тиков](sessions/preliminary-continue.json). Все четыре результата совпали
с [файлом сервера](sessions/preliminary-server.slot) побайтно.

В этих тестах есть переподключение, задержки и потерянный ответ на уровне
приложения. Отдельного стенда с потерями пакетов и изменяющейся задержкой
внешней сети нет. Проверенные роли допускают одного управляющего. Непрерывное
управление несколькими персонажами, перенос подтверждений между перезапусками
сервера, замена сертификатов без перезапуска и пользовательский сетевой
интерфейс плеера не квалифицированы.

В [повторном прогоне](sessions/bridge65.json) с TLS 1.3 два процесса
работали в изолированной сети Linux ARM64. После потери подтверждения
команды 1 сервер сообщил один факт применения на тике 212.
Из [одной точки](sessions/bridge65-initial.slot) в редакторе и плеере
на Linux ARM64 и macOS ARM64 выполнены [155 тиков](sessions/bridge65-continue.json).
Все четыре результата совпали побайтно с [сохранением сервера](sessions/bridge65-server.slot).
SHA-256 равна `9f656b14abd632cf3526c4d1a69ccfec9b10c1458a01d22d823c0d0c5afb8a5d`.
Обе системы работали на одной физической машине.


## Раунд 26 · ужесточение auth/session (task-161)

Долговременные файлы `auth.nonce`, `auth.watermark` и `auth.epoch` теперь
сопровождаются соседним `.anchor`-файлом с монотонной генерацией и keyed
BLAKE3-тегом поверх точных байт основного файла. Откат только основного файла,
удаление primary или companion, частичная запись (torn pair) и подмена
генерации отклоняются fail-closed; форматы primary сохранены, но прежние
primary-only файлы без companion требуют миграции (удалить/пересоздать
состояние). Восстановление **обоих** файлов к более старой внутренне
согласованной подлинной паре (**full-pair rollback**) проверки согласованности
проходит: без внешнего монотонного якоря его нельзя отличить от актуального
состояния, поэтому после него возможен повтор старых nonce/epoch. Вместе с
полным удалением всего доверенного состояния (primary + companion + ключ для
unkeyed, неотличимо от чистого старта) это принципиальный inherent limit;
regression-тесты явно документируют такое поведение (epoch, watermark, nonce).
Незаблокированные загрузки ограниченно повторяют кратковременный torn pair между
двумя atomic rename при параллельной записи и всё равно отказывают fail-closed
при устойчивом несовпадении.

Обновления `auth.epoch` выполняются под тем же sibling-lock протоколом, что
nonce/watermark: несколько процессов сходятся к максимальному принятому epoch,
затем проверяется откат. Unkeyed TLS-сервер по умолчанию персистит epoch в
`SERVER_DIRECTORY/auth.epoch` (и увеличивает его при рестарте); loopback без
каталога использует wall-clock/`--epoch`.

Legacy v1 теперь отклоняется по умолчанию; совместимость включается явно
`--allow-legacy-v1`/`VOXY_SERVER_ALLOW_LEGACY_V1=1` (remote fallback
`VOXY_CLIENT_LEGACY=1` требует этого на сервере). Для TLS scoped-сессий
привязка включена по умолчанию: session id выводится из leaf-сертификата
клиента; `--session`/`VOXY_SERVER_SESSION` задаёт явный токен, а
`--no-session-binding`/`VOXY_SERVER_NO_SESSION_BINDING=1` отключает привязку.
Loopback без сертификата сохраняет только явный `--session`.

Keyed checkpoint scoped-путь декодирует слот один раз до сохранения
epoch/watermark и записи файла. Watch в remote применяет ответ к staged-копии
receiver, сохраняет epoch и replay-watermark и только затем коммитит/печатает
состояние (ошибка записи/блокировки не печатает и не меняет состояние).
`AuthenticatedPredictionClient` получил durable epoch (`with_persistent_epoch` /
`with_persistent_session`) с сохранением до коммита staged-состояния; для
scoped character клиентов экспортированы `PersistentClientEpoch` и
`persist_client_epoch` (персистенция вызывается вызывающим кодом).

Квалификация: `replication_auth_multiprocess` (8 тестов) дополнен
multi-process epoch-lock, anchor rollback/deletion/torn, full-pair rollback
регрессиями (watermark/nonce/epoch) и конкурентными читатель/писатель тестами
для watermark/nonce; `replication_epoch_qualification` проверяет durable epoch
prediction-клиента; `server_auth` — legacy deny/opt-in, unkeyed epoch
persistence/rollback/anchor failure, TLS identity-session default/opt-out,
watermark write-failure без печати/коммита (с проверкой, что новый epoch уже
персистентен, а watermark — нет) и отклонение foreign-key anchored epoch.

Остаются: per-client identity keys/roles и отзыв доступа сверх TLS-ролей
controller/spectator и certificate-derived session не реализованы; scoped
character epoch персистится через helper вызывающего кода (CLI character нет);
loopback unkeyed epoch не персистится (используйте `--epoch`); full-pair
rollback и полное удаление доверенного состояния не обнаруживаются без внешнего
монотонного якоря; WAN/физическое железо не квалифицированы.

## Раунд 27 · per-client identity, роли, отзыв и command authorization (task-169)

Добавлен опциональный режим именованных идентичностей `--identities FILE`/
`VOXY_SERVER_IDENTITIES`; без него прежние legacy/scoped и TLS-роли не изменены.
Строгий JSON версии 1 задаёт `roles` (наборы возможностей `watch`, `save`,
`send`, `applied`, `checkpoint`, `character`, `prediction`, `input`),
`identities` (`name`, `role`, `key_file`, опциональный `cert_fingerprint` —
BLAKE3-256 DER leaf-сертификата, `enabled`) и `revoked`. Валидация отклоняет
malformed JSON/версию/неизвестные поля/роли/возможности, пустые роли, дубли
имён/ключей/сертификатов, небезопасные/отсутствующие key_file и ошибки
nonce-файлов до READY.

Каждая идентичность имеет собственный ключ; TLS-сертификат может
дополнительно проверяться по отпечатку. Клиент выбирает `--identity`/
`--identity-key` (env `VOXY_CLIENT_IDENTITY`/`VOXY_CLIENT_IDENTITY_KEY`, ключ по
умолчанию `<client_dir>/<name>.key`). Wire аддитивный и версионированный:
`VXID\x01` запросы (family, identity, session, epoch, body, BLAKE3 request tag),
`VXIR\x01` ответы (identity, role, generation, per-identity nonce, inner unkeyed
scoped reply, tag) и `VXIE\x01` понятные ошибки. Per-identity nonce high-water
хранится в `<config>.<identity>.<key_fp>.nonce` (anchored + lock), клиентские
`identity.<name>.watermark/epoch` — anchored/locked. В identity-режиме
не-identity запросы отклоняются; вне режима старый wire байт-совместим.

Политика проверяется до любых побочных эффектов (очередь input, checkpoint
capture, слот/watermark/вывод): матрица ролей/команд, spoofed identity
(чужой ключ/тег), unknown identity, role/capability denial, certificate
mismatch, missing/malformed identity проверяются unit/integration/TLS-тестами.
Аудит-счётчики (allowed/denied по командам/идентичностям/причинам, reloads,
sessions, epoch/generation) доступны через `IdentityAuthority::audit` и
пишутся в `<config>.audit.json`.

Hot reload: изменение содержимого конфигурации обнаруживается на каждом
identity-запросе. Валидное изменение увеличивает identity-epoch; сессии
изменённых/повышенных/пониженных/отозванных идентичностей инвалидируются
(tombstone — старый session id отклоняется навсегда, reconnect требует новую
session), неизменённые идентичности сохраняют сессии. Отзыв отклоняет старые и
новые сессии; снятие отзыва не воскрешает старые, новая session работает.
Malformed reload переводит режим в fail-closed: все identity-запросы получают
`config reload failed`, прежняя политика сохраняется внутри и восстанавливается
после исправления файла. In-flight/queued запросы: авторизация выполняется до
постановки в очередь/захвата, поэтому отклонённые не меняют состояние; уже
авторизованные обрабатываются по прежней/новой policy в зависимости от порядка
блокировки authority (детерминированно, без частичных изменений).

Квалификация: unit-тесты `replication_identity_authority` (config validation,
policy matrix, spoof/cert/wire tamper, downgrade/upgrade/revoke/reload, malformed
reload, audit); multi-process `identity_authorization_and_revocation_across_processes`
(per-identity nonce blocks, capability denial, revoke/downgrade через процессы);
`server_auth`: loopback matrix/hot reload/audit, TLS identity remote CLI +
certificate fingerprint + explicit-session invalidation + revocation + malformed
reload, startup validation; `tools/test_replication_desktop.py` headless
прогоняет identity-режим (alice/bob/carol, spectator/observer denials, spoof,
downgrade/revoke/malformed reload, audit). Остаются: TLS trust list и
controller/spectator сертификаты читаются при старте (новый сертификат/роль TLS
требует рестарта; identity cert_fingerprint/role/revocation reloadable), нет
CLI character/prediction/checkpoint/input в remote (wire и тесты есть),
несколько identity с одним TLS сертификатом без fingerprint не различаются на
уровне TLS (различаются ключом identity), cert-only/subject-идентичности не
поддерживаются (key_file обязателен, fingerprint — дополнительный фактор),
реестр сессий/tombstone и identity generation живут в памяти процесса (после
рестарта конфиг/отзыв сохраняются, история session id сбрасывается), in-flight
запросы, уже прошедшие authorize до reload, не отменяются (они уже допущены;
состояние меняется штатно), WAN/физическое железо не квалифицированы.
