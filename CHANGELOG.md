# Changelog

## 0.6.26 (DS1/DS3) / 0.9.15 (ER) – wide roulette beta update

- Additional DS1/DS3 OBS roulette: `/obs?part=wide&layout=above&game=ds1` (or `game=ds3`), 2560 × 154; icons only (`layout=icons`), 2560 × 92; stats only (`layout=stats`), 900 × 90. The combined layout without `layout` remains 1920 × 150. The original head, row and timer remain unchanged.
- Question in the centre, animated reveal, gold victory effect, fill left then grow right. Full-width responsive geometry, transparent backing, optically normalized portrait scale and fitted bilingual names.
- Separate per-profile presentation journal with backward-compatible progress storage. Multi-phase display never adds arena victories. Older imported order may be approximate.
- Windows browser and OBS-source layout checks were performed; extended live-game encounter and OBS validation remain separate beta checks. Elden Ring remains 0.9.15.

## 0.6.25 (DS1/DS3) / 0.9.15 (ER) – beta update

- Unified language preference for all dashboards and OBS sources, including standalone timers. New widget links omit the language override.
- One graceful shutdown for both engines, with checked progress and timer persistence and explicit error reporting.
- GitHub Pages switches demo screenshots with RU/EN.

This update passed 390 Linux and 414 native Windows tests (3 ignored), separate browser locale/shutdown scenarios, and live local server checks of all seven language state endpoints, settings persistence and two coordinated shutdowns.

Previous beta was verified in a fresh directory on Windows: launcher, all 312 portraits, profile/timer/death persistence and restart. This is not a completely new Windows installation or full live-game coverage.

## 0.6.24 (DS1/DS3) / 0.9.14 (ER) - public beta, 2026-12-30

- Hardened seed-change and process-identity guards against stale game-world flags and restart edge cases.
- Improved auto-profile continuity during transient save-read failures.
- Made timer rollback retryable after a storage error; avoid reuse of orphaned attempt IDs.
- Bounded malformed local inputs and rejected overlong persisted log fields.
- Corrected returned-encounter hero display and fitted long localized boss names in the roulette.
- Added independent translucent clock and scrolling splits overlays plus readable uniform roulette cards.
- Portable launcher checks both local service ports before startup.

Verification for this beta: 380 Linux tests; 400 native Windows tests passed, 3 intentionally ignored. 66 visual checks after fixes, 48 launcher checks across PowerShell versions, and live read-only monitoring ran separately. These sets overlap and are not added into one total. Full offline gameplay validation and clean-machine installation remain recommended beta validation checks.
