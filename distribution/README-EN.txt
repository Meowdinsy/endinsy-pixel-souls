ENDINSY PIXEL SOULS — clean portable installation (Windows 10/11 x64; DS 0.6.26 / ER 0.9.15)
Do not automatically overwrite an existing tracker folder using this complete archive.
1. Extract the ENTIRE archive to a new writable folder, such as Documents\Pixel Souls, not Program Files. Do not run EXEs directly from the ZIP.
2. Run Start-Pixel-Souls.cmd. No administrator access is required. The dashboard opens at http://127.0.0.1:17847/; both services are local only.
3. Ordinary game: load a character in a supported offline build. If automatic identification cannot be confirmed, choose a profile manually. Do not import unconfirmed legacy progress.
4. DS1/DS3 randomizer: choose the appropriate randomizer log folder in the dashboard. ER: close its tracker, then run Start-Pixel-Souls.cmd -RandomizerPath "D:\YourRandomizer" (the folder containing event and spoiler_logs), and select the mode. This is an example path, not a required location. A fresh ER installation without a supplied folder starts in ordinary mode. An existing explicit random mode with missing logs blocks startup instead of silently switching modes.
5. OBS Browser Source URLs:
   DS1 head: http://127.0.0.1:17847/obs?game=ds1&part=head
   DS1 row: http://127.0.0.1:17847/obs?game=ds1&part=row
   DS3: same URLs with game=ds3.
   ER head: http://127.0.0.1:17848/obs?part=head
   ER row: http://127.0.0.1:17848/obs?part=row
   Set the size and position yourself. Separate timer: /timer-obs?game=ds1 or ds3 on 17847, /timer-obs on 17848.
6. To start without opening a browser, use Start-Pixel-Souls.cmd -NoBrowser. If another installation occupies a port, close that tracker manually. The launcher never stops unrelated processes.
7. Progress resides beside the program: ds\data, ds\data-ds3 and er\er-data. Back up or restore entire folders only after both trackers have stopped normally. Never place game save files here. For an existing installation, use a separately verified update patch and back up first; do not overwrite it with this clean archive.
8. Diagnostics: launcher-logs contains stdout/stderr from launches. PowerShell ExecutionPolicy Bypass applies only to the launcher process; no system setting is changed.
IMPORTANT: only verified game versions are supported. Offline only, with anti-cheat inactive. The tracker does not modify game data or disable anti-cheat; the user chooses the appropriate supported offline launch. Unknown version, changed character or missing observations should cause a fail-closed/manual fallback. This is an unofficial tracker, not affiliated with FromSoftware/Bandai Namco.

The binaries are unsigned. Windows may show a SmartScreen warning; verify the archive from the official project source. Do not disable Windows protection. Supported game builds are checked by the engines using executable SHA-256. This is a beta; clean-install and extended offline live-game testing remain recommended. Original code is MIT-licensed; see notices for third-party materials.

Important rollback restriction: DS Book V4 progress written by 0.6.23 cannot be read by DS 0.6.22. Before updating from an older installed version, keep a complete stopped-state backup of the old app and its data. To revert, restore the old executable AND its matching pre-update data to a separate folder; never run an older executable against the newer V4 data. Preserve the newer data separately.

OBS ADDENDUM (2026-12-30)
ER roulette: http://127.0.0.1:17848/obs?part=seal — 1040 x 184, ten equally sized visible cards, overflow stack, gold main-boss halos and larger labels. For a 2560 x 1440 canvas position x=760, y=1256 at 100%; scale proportionately for other canvases. Check your game HUD and notifications.
Large timer with scrolling splits: http://127.0.0.1:17848/timer-obs?layout=splits — 520 x 700. DS1/DS3: http://127.0.0.1:17847/timer-obs?game=ds1&layout=splits (or game=ds3).
Small independent clock: http://127.0.0.1:17848/timer-obs?layout=clock — 360 x 88; DS1/DS3 use the same layout=clock query with game=ds1/ds3 on port 17847. Both new timers have translucent backgrounds and are independent of the integrated timer switch. Existing OBS sources remain supported.

Launcher startup safety: both fixed loopback ports are checked before either new tracker starts. The launcher confirms that each occupied port belongs to the exact executable process, not merely an executable name. If a new conflict appears during startup, it refuses again. A later engine startup failure can leave the first engine running; close it manually if desired. The launcher never terminates any process automatically.

This beta includes the 0.6.26 / 0.9.15 engine audit and final guarded interface assets. The launcher preflights both fixed ports and verifies listener ownership; a later startup failure can leave one ready engine running and no process is terminated automatically. Native clean Windows startup and actual game integration remain separate beta validation checks.

To exit, choose “Shut down Pixel Souls” in the unified dashboard and confirm. Both engines save their own progress and timers before closing; the UI reports any unconfirmed shutdown. Closing a browser tab alone does not stop either engine. The language switch now applies to all dashboards and OBS widgets unless the source URL has an explicit lang=ru or lang=en. Remove that parameter to follow the shared setting.

OPTIONAL DS1/DS3 WIDE ROULETTE (beta)
DS1 above: http://127.0.0.1:17847/obs?game=ds1&part=wide&layout=above — 2560 x 154.
DS3 above: http://127.0.0.1:17847/obs?game=ds3&part=wide&layout=above — 2560 x 154.
For either game, replace layout=above with layout=icons (icons only, 2560 x 92) or layout=stats (stats only, 900 x 90). Remove layout to use the combined 1920 x 150 layout.
The reel starts at the centre, fills left, then grows right; full-width responsive geometry and optical portrait normalization preserve equal visual size. The backing is transparent. Set source dimensions and position to suit your canvas. Existing head/row sources are unchanged. The new roulette is a beta feature; extended live-game encounter and OBS validation remain separate checks.
