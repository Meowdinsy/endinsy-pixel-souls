# Changelog

## 0.6.24 (DS1/DS3) / 0.9.14 (ER) - public beta, 2026-12-30

- Hardened seed-change and process-identity guards against stale game-world flags and restart edge cases.
- Improved auto-profile continuity during transient save-read failures.
- Made timer rollback retryable after a storage error; avoid reuse of orphaned attempt IDs.
- Bounded malformed local inputs and rejected overlong persisted log fields.
- Corrected returned-encounter hero display and fitted long localized boss names in the roulette.
- Added independent translucent clock and scrolling splits overlays plus readable uniform roulette cards.
- Portable launcher checks both local service ports before startup.

Verification for this beta: 380 Linux tests; 400 native Windows tests passed, 3 intentionally ignored. 66 visual checks after fixes, 48 launcher checks across PowerShell versions, and live read-only monitoring ran separately. These sets overlap and are not added into one total. Full offline gameplay validation and clean-machine installation remain recommended beta validation checks.
