<div align="center">

# ENDINSY PIXEL SOULS

**Track the fight. Remember the run.**  
*Твой забег. Твои победы.*

Independent Windows boss tracker for **Dark Souls Remastered · Dark Souls III · Elden Ring**.

[Beta / Бета](#release-status) · [Project page](docs/index.html) · [English](#english) · [Русский](#русский)

![Elden Ring roulette widget — synthetic demo](docs/assets/roulette-en.png)

</div>

## English

Endinsy Pixel Souls brings three games into one browser dashboard, with independent game detectors and customizable local OBS Browser Sources.

### Features
- Vanilla and supported randomizer runs; independent run profiles and character/NG-cycle separation where identity is verified.
- Boss encounter and arena progress, including multi-phase encounters. A completed arena counts once.
- Elden Ring randomizer: 44 main arenas and 208 total encounters in the supported full mapping; settings and DLC may change the goal.
- Pixel-art boss portraits, live battle status, victory history and manual/automatic death counters.
- OBS counter and portrait row; optional full-width DS1/DS3 roulette with optical portrait normalization, transparent backing and animated discovery history; Elden Ring vertical and roulette widgets with ten visible portraits, overflow stack and golden major-encounter accents.
- Optional speedrun clock, arena-based splits, previous-run comparison, scrolling history, automatic finish and gold celebration.
- Russian and English UI. Local browser interface; no cloud account required.

### Start on Windows
1. Open this repository’s **Releases** tab and download the published Windows package when available. Extract the complete archive. Verify provided SHA-256 checksums before running.
2. Start the supplied Pixel Souls launcher. The dashboard opens locally (default DS1/DS3: `http://127.0.0.1:17847/`; Elden Ring: `http://127.0.0.1:17848/`).
3. Choose a game and mode, then start the game **offline**. For randomizer mode, select the correct log directory and seed. Review the connected character/profile before relying on automatic counts.
4. For OBS, use the tracker’s own widget links and add a **Browser Source**. The source is local; OBS must run on the same computer. Select **Shut down Pixel Souls** in the unified dashboard when finished. Closing the browser alone does not stop the engines.

### OBS layouts
| Layout | Recommended source size |
|---|---:|
| Counter / boss row | Use dimensions shown by the tracker |
| DS1/DS3 roulette, readout above portraits (`/obs?part=wide&layout=above&game=ds1`, or `game=ds3`) | 2560 × 154 |
| DS1/DS3 roulette, icons only (`layout=icons`) | 2560 × 92 |
| DS1/DS3 roulette, stats only (`layout=stats`) | 900 × 90 |
| DS1/DS3 roulette, combined legacy layout (`part=wide`, no `layout`) | 1920 × 150 |
| Elden Ring roulette (`/obs?part=seal`) | 1040 × 184 |
| Separate speedrun splits (`/timer-obs?layout=splits`) | 520 × 700 |
| Standalone clock (`/timer-obs?layout=clock`) | 360 × 88 |

Use the address offered by the selected game's interface so the correct game is included. The optional DS roulette reveals from the centre, fills left and then right, and scales its cards to the source width; use the larger above or icons layout for a full-width 1440p stream. The backing panel is transparent, the portrait sizes are optically normalized, and the original counter/row and Elden Ring URLs are unchanged. Existing source dimensions and positions remain yours to adjust.

### Safety and limitations
- **Offline play only, without active anti-cheat.** Do not start online or protected multiplayer with the tracker active; compatibility with anti-cheat is neither promised nor certified.
- Game detectors read selected process data and local randomizer information. They do **not** intentionally write game memory, inject DLLs, or modify game saves. The tracker writes its own profiles and settings.
- The local HTTP service binds to loopback. Do not publicly expose it or forward its ports.
- Exact game build, randomizer version, and seed matter. Unknown encounters or unavailable reads may require manual confirmation; automatic detection is not guaranteed for every combination.
- This is an independent fan project, not an official product. Dark Souls, Elden Ring and related names belong to their respective rights holders. Project code, art and bundled dependencies may have separate terms; see the repository's license and third-party notices.

### Release status
**Public beta.** Features are subject to change. Elden Ring tracking, speedrun timers/splits and the new Dark Souls roulette have had less extensive live-game testing than the established Dark Souls trackers and may still contain inaccuracies or bugs. Full live coverage, clean-install verification and long OBS sessions remain release checks. Report reproducible problems in Issues with the tracker version, game build, mode, steps, expected/actual result, and sanitized screenshots. Never upload personal saves, spoiler logs, stream keys or account tokens.

---

## Русский

Endinsy Pixel Souls объединяет три игры в одном браузерном интерфейсе. Игровые детекторы независимы, а виджеты работают в локальном OBS.

### Возможности
- Обычная игра и поддерживаемые рандомайзеры; отдельные профили забегов, персонажей и циклов NG при подтверждённой идентификации.
- Учёт арен и многофазных встреч: завершённая арена даёт одну победу.
- Elden Ring: 44 основные арены и 208 встреч в полном поддерживаемом наборе рандомайзера; параметры и DLC могут менять цель.
- Пиксельные портреты, отображение боя, история побед, ручной и автоматический счётчик смертей.
- Счётчик и лента портретов; отдельная широкая рулетка DS1/DS3 с оптическим выравниванием портретов, прозрачным фоном и анимацией истории; вертикальный виджет и рулетка Elden Ring: десять видимых портретов, стопка истории и золотые рамки основных встреч.
- Таймер спидрана, этапы по аренам, сравнение с предыдущим забегом, прокрутка истории и золотая анимация финиша.
- Интерфейс RU/EN; облачный аккаунт не нужен.

### Запуск
1. Скачайте опубликованную Windows-сборку на вкладке **Releases**, когда она станет доступна. Распакуйте архив целиком и проверьте SHA-256.
2. Запустите прилагаемый лаунчер Pixel Souls. Интерфейс откроется локально (адреса по умолчанию: DS1/DS3 — `http://127.0.0.1:17847/`, ER — `http://127.0.0.1:17848/`).
3. Выберите игру и режим. Запустите игру **офлайн**; для рандомайзера укажите правильный каталог логов и сид. Перед автоматическим учётом проверьте определённый профиль персонажа.
4. Для OBS скопируйте ссылку нужного виджета из интерфейса и создайте «Источник браузера» на том же компьютере. По окончании нажмите **Выключить Pixel Souls** в общем интерфейсе. Закрытие браузера не завершает работу движков.

### Размеры виджетов
| Виджет | Рекомендуемый размер |
|---|---:|
| Счётчик / лента | По подсказке интерфейса |
| Рулетка DS1/DS3, счётчик над портретами (`/obs?part=wide&layout=above&game=ds1` или `game=ds3`) | 2560 × 154 |
| Рулетка DS1/DS3, только иконки (`layout=icons`) | 2560 × 92 |
| Рулетка DS1/DS3, только счёт (`layout=stats`) | 900 × 90 |
| Рулетка DS1/DS3, прежний совмещённый вид (`part=wide`, без `layout`) | 1920 × 150 |
| Рулетка Elden Ring | 1040 × 184 |
| Отдельный таймер с этапами | 520 × 700 |
| Компактный таймер без списка | 360 × 88 |

Новая рулетка DS раскрывается из центра, заполняет левую половину, потом правую; портреты оптически выровнены и масштабируются по ширине источника. Фон панели прозрачный. Старые источники счётчика, ленты и Elden Ring не изменены. Размер и положение на холсте настраиваются отдельно.

### Ограничения и безопасность
- **Только офлайн, без активного античита.** Не использовать в сетевой игре или защищённом мультиплеере; совместимость с античитами не гарантируется.
- Трекер читает выбранные данные процесса и локальные сведения рандомайзера. Он не предусматривает запись в память игры, DLL-инъекции или изменение игровых сохранений; собственные настройки и прогресс хранятся отдельно.
- Не публикуйте локальные порты трекера в интернете.
- Версии игры и рандомайзера имеют значение; неподтверждённые встречи могут требовать ручного учёта.
- Это независимый фан-проект, не связанный официально с FromSoftware, Bandai Namco или издателями игр. Права на названия принадлежат правообладателям; условия для кода, графики и зависимостей смотрите в лицензиях и уведомлениях репозитория.

**Статус: открытая бета.** Трекер Elden Ring, спидран-режимы (таймеры и сплиты) и новая рулетка Dark Souls прошли менее обширное тестирование в игре, чем прежние трекеры Dark Souls, и пока могут содержать неточности и ошибки. Полная живая проверка, чистая установка и длительная работа в OBS остаются отдельными этапами. О проблемах сообщайте в Issues: версия трекера и игры, режим, шаги, ожидаемый и фактический результат. Не прикладывайте личные сохранения, логи со спойлерами, токены и ключи трансляций.

---

*All preview screenshots use synthetic demo states, not personal player progress. / Все скриншоты демонстрационные.*


## Build and verification / Сборка и проверка

[Build instructions](BUILD.md) | [Changelog](CHANGELOG.md) | [Source manifest](SOURCE-MANIFEST.json) | [Third-party notices](THIRD-PARTY-NOTICES.md) | [Security policy](SECURITY.md)


## Open source / Открытый код

The original project code is available under the [MIT License](LICENSE). Use, study, modify and redistribute it while retaining the license notice. Third-party content, game marks and artwork are excluded from the code license.

Оригинальный код доступен по [лицензии MIT](LICENSE): пользуйтесь, изучайте, изменяйте и распространяйте, сохраняя уведомление о лицензии. Игровые названия, сторонние материалы и портреты не входят в лицензию на код.

[How flag detection and victory counting work / Как работают флаги и зачёт побед](DETECTION.md)
### Widget language / Язык виджетов
The common language setting is shared by all three games. OBS sources without `lang` follow it; explicit `lang=ru` or `lang=en` intentionally pins the language.

Общий язык применяется ко всем трём играм. Виджеты OBS без параметра `lang` автоматически следуют настройке; `lang=ru` или `lang=en` фиксирует язык намеренно.
