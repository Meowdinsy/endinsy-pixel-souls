# Как работает детектор / Detection architecture

## Русский

Pixel Souls состоит из двух независимых Rust-программ: DS1/DS3 и Elden Ring. Общий браузерный интерфейс и виджеты OBS получают состояние из локальных HTTP-серверов. Для чтения игровой памяти используются Windows API с доступом только на чтение. Трекер не изменяет память игры, не внедряет DLL и не редактирует игровые сохранения.

### Чтение флагов
1. Определяем запущенный поддерживаемый процесс, проверяем точную сборку по SHA-256 исполняемого файла и состояние подключения. При неподдерживаемом билде или активном античите автоматическое чтение не выполняется.
2. Находим менеджер игровых событий относительно базы модуля. В DSR и DS3 идентификатор флага разбивается на категорию, регион, блок, группу и индекс бита; адрес определяется через проверенные таблицы памяти. В Elden Ring идентификатор делится на группу из 1000 флагов и индекс; дерево групп находит блок из 125 байтов, а маска выделяет нужный бит.
3. Проверяем согласованность менеджера и указателей. Результат имеет три состояния: **установлен (1), сброшен (0), неизвестен**. Неизвестное значение нельзя принимать за 0 или 1.
4. В обычной игре используется таблица арен; в рандомайзере данные текущего сида связывают портреты и фазы с канонической ареной и её флагом завершения. DS3 может читать локальные рандомизированные события для уточнения идентификатора полоски здоровья. Движок не использует чужой трекер.

### Зачёт побед
- Полоска здоровья и идентификатор босса определяют встречу и активную фазу, но не являются доказательством победы. В ER дополнительно проверяется карта персонажа, чтобы не принимать устаревшие полоски после загрузки за текущий бой.
- При обнаружении встречи фиксируется исходное состояние флага завершения. Переход подтверждённого 0 в 1 даёт победу. В ER после исчезновения полоски флаг проверяется ещё ограниченное время, чтобы не потерять запоздалое подтверждение. Неизвестный или другой новый босс отменяет неподтверждённую привязку.
- В обычной игре уже установленные подтверждённые флаги могут восстановить историю побед персонажа без выдумывания новых событий или времени сплита. В рандомайзере исходно установленный флаг не считается новой победой.
- Смерть, побег, телепортация, окончание фазы или исчезновение полоски не дают победу сами по себе. Отдельный счётчик смертей не влияет на количество побед.
- Победа дедуплицируется по ID арены, а не по имени. Две фазы одного босса в ER показываются одним портретом; разные боссы на одной арене могут раскрыть два портрета, но общий счёт увеличивается только на 1. Одинаковые боссы на разных аренах учитываются отдельно.
- При неопределённой привязке, отсутствии подтверждённого флага или ошибке чтения можно использовать ручную отметку. Автоматический идентификатор персонажа и цикл NG защищают профили; неподтверждённую личность не следует угадывать. Смена сида создаёт отдельный забег и сбрасывает временные наблюдения.
- Таймер спидрана записывает отдельный сплит на завершение арены. Сравнение по ID арены не зависит от порядка посещения. Повторные флаги не создают второй сплит. Цель задаётся настройками режима; автоматически завершить таймер можно только после достижения всех выбранных целей.

### Где смотреть код

| Назначение | Файлы |
|---|---|
| Чтение флагов DSR | [ds/src/flags.rs](ds/src/flags.rs) |
| Чтение флагов и таблицы DS3 | [ds/src/ds3.rs](ds/src/ds3.rs), [ds/src/ds3_events.rs](ds/src/ds3_events.rs) |
| Правила и тесты встреч DS | [ds/src/engine.rs](ds/src/engine.rs), [ds/src/ui.rs](ds/src/ui.rs), [ds/src/placements.rs](ds/src/placements.rs) |
| Считывание флагов и HUD ER | [er/src/live_flags.rs](er/src/live_flags.rs), [er/src/live_windows.rs](er/src/live_windows.rs) |
| Сопоставление арен и состояние ER | [er/src/live_map.rs](er/src/live_map.rs), [er/src/event_map.rs](er/src/event_map.rs), [er/src/live_state.rs](er/src/live_state.rs) |
| Таймер | [ds/src/run_timer.rs](ds/src/run_timer.rs), [er/src/run_timer.rs](er/src/run_timer.rs) |

Это бета: непроверенные комбинации версий, сидов или арен могут потребовать ручной отметки. Играйте офлайн, без активного античита.

## English

The two independent Rust engines read selected game-memory fields through read-only Windows APIs. They validate supported executable fingerprints and the connection before reading. DSR and DS3 resolve flag IDs through region/group tables; Elden Ring resolves a flag's thousand-bit group through the event-flag tree and tests a masked bit in its 125-byte storage block. An incoherent read remains **unknown**, never false or true by assumption.

Boss HUD/entity identity identifies encounters and phases, not victory. Vanilla mapping or the current randomizer seed connects an encounter to its arena completion flag. A new live win requires a confirmed clear-to-set completion observation, with deduplication by arena ID. ER keeps a bounded pending window for delayed completion flags after a gauge vanishes and checks map consistency. Unrelated or unidentified encounters and disconnects revoke pending evidence. In vanilla, confirmed previously-set flags can restore completed progress without inventing split times. A pre-existing flag is not a new randomizer victory.

Death, retreat, a phase transition or a disappearing health bar alone never constitutes a victory. The same boss across a single ER arena's phases is one portrait; different bosses on that arena may reveal separate portraits but share one win. Identical names at distinct arenas remain independent. Unknown or unsupported encounters can be marked manually. Character, NG cycle, and seed boundaries keep progress isolated. Timer splits are keyed by arena, not boss name or visit order, so repeated flags cannot create duplicate splits. The configured goal controls automatic finish.

See the file table above for the actual implementation and tests. This is a public beta: coverage of every live scenario is not guaranteed. Offline only; no active anti-cheat.
