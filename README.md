# larp-more-better-rdna2 (`0.8.1-rdna2+`)

Community fork of [larp-more-better](https://github.com/larp-more-better/larp-more-better) (rebased on **v0.8.1**) focused on **AMD RDNA 2 (RX 6000 series)** stability, shadow quality, RTGI trail removal, and flicker-free **Intel XeSS Frame Generation (2×)** HUD compositing.

Tested on **AMD Radeon RX 6800 XT (16 GB)** + **Intel Core i9-9900K** at **1080p Ultra Quality (FSR 4.1.2) + XeSS FG 2× (30 → 60 FPS)**.

---

## English

### What's Fixed (vs Upstream v0.8.1)
- **RDNA 2 Stability & No TDR Crashes:** Auto-enables `LARP_NO_LIVE_QUADS=all` on RDNA 2 (`rdna2=true`) + extended AMD RT buffer retention (`LARP_RT_HOLD_FRAMES=60`).
- **Foliage Bright Sky-Outline Fix:** Auto-enables `LARP_KILLS_GO_ON=all-but:5` on AMD with `amd_branches` / `nonuniform` shader passes.
- **Extended Sun Shadows (15 m / 38 m / 85 m / 158 m):** Replaces the aggressive ~3.5 m stock/Vodka cascade cutoff with smooth `[0.05, 15.00, 38.00, 85.00, 158.00]` m CSM splits (`LARP_CSM_EXTEND=0` reverts to stock).
- **Zero-Cost RTGI Shadow-Trail Fix (`LARP_GI_TRAIL_FIX=1`):** Lowers the engine's temporal GI hysteresis (`0.995 → 0.88/0.90`) while keeping stock ray counts (`GI_BATCH=8`, `GI_ITERS=1`) — removes grainy trailing shadows behind moving cars at **0 FPS cost**.
- **XeSS Frame Generation HUD Composition + Temporal UI Splitter:** Enables `xefgSwapChainSetUiCompositionState(1)` and splits static HUD (crosshair, minimap, corner panels — zero ghosting) from moving world-space prompts (`(F) TAKE`, map icons — smooth 60 FPS, zero flicker).
- **Pre-Tuned RDNA 2 Preset + Smart `.bat` Launchers:** Includes a clean `lmb.toml` (+20% FPS overrides, `check_on_startup = false` so the launcher never overwrites the patched binary) and two one-click launchers: `Play_GTA6.bat` and `Play_GTA6_LargePages.bat`.

### Fixed Issues — Before (Visual Reference)

| Stock 3.5 m Shadow Cutoff (Before) | Foliage Sky-Outline Bug (Before) |
| :---: | :---: |
| ![Stock 3.5m shadows before](docs/media/before_csm_shadows.jpg) | ![Foliage sky-outline bug before](docs/media/before_foliage_outline.jpg) |

| XeSS-FG HUD Ghosting/Wobble (Before) | RTGI Noisy Shadow Trails Behind Cars (Before) |
| :---: | :---: |
| ![XeSS-FG HUD ghosting before](docs/media/before_hud_ghosting.gif) | ![RTGI shadow trails before](docs/media/before_rtgi_shadow_trails.gif) |

### Quick Start (Install & Run)
1. **Extract cleanly** into a new, empty folder (do **not** overwrite older v0.6/v0.7 installs).
2. **Do NOT update through `larp-launcher.exe`!** Updating downloads the unpatched upstream binary and removes all RDNA 2 fixes (`check_on_startup = false` is already set in `lmb.toml`).
3. **Run `Play_GTA6.bat`:**
   - On the first run, it automatically searches for `game_scarlett_master.exe` (or opens a file picker **once** and saves the path into `lmb.toml`).
   - First launch compiles the full shader cache once on the title screen; all subsequent launches are fast.
4. **Optional — 2 MB Large Pages (`Play_GTA6_LargePages.bat`):**
   - Reduces CPU dTLB misses for smoother 1% lows.
   - **Requires Administrator setup once:** open `larp-launcher.exe` → click **Enable 2 MB Large Pages (Admin)** (accept the UAC prompt), then **sign out / reboot Windows once**. After that, launch the game using `Play_GTA6_LargePages.bat`.
5. **In-game hotkeys:** `F10` — settings overlay, `F9` — FPS overlay.

---

## Русский

### Что исправлено (относительно оригинала v0.8.1)
- **Стабильность на RDNA 2 (без вылетов и TDR):** автоматически включается `LARP_NO_LIVE_QUADS=all` на RDNA 2 + удержание RT-буферов (`LARP_RT_HOLD_FRAMES=60`).
- **Фикс белой обводки деревьев на фоне неба:** автоматически включается `LARP_KILLS_GO_ON=all-but:5` на AMD.
- **Увеличенная дальность теней от солнца (15 / 38 / 85 / 158 м):** убран резкий обрыв теней на ~3.5 м (как в стоке и в Vodka); при желании можно вернуть сток через `LARP_CSM_EXTEND = "0"`.
- **Zero-cost фикс шумящих шлейфов RTGI (`LARP_GI_TRAIL_FIX=1`):** снижает темпоральный гистерезис RTGI в движке (`0.995 → 0.88/0.90`) без увеличения числа лучей (`GI_BATCH=8`, `GI_ITERS=1`) — убирает зернистый шлейф теней за едущими машинами с **0 потери FPS**.
- **Чистый HUD в XeSS Frame Generation:** включён `xefgSwapChainSetUiCompositionState(1)` + темпоральный сплиттер HUD: прицел и миникарта без гостинга, мировые иконки (`(F) ВЗЯТЬ` и т.п.) плавные в 60 FPS и без мерцания.
- **Готовый быстрый пресет RDNA 2 + умные батники:** в архиве уже лежит чистый `lmb.toml` (пресет на +20% FPS и отключённая проверка обновлений) и два батника — `Play_GTA6.bat` и `Play_GTA6_LargePages.bat`.

### Как установить и запустить
1. **Распакуй архив** в новую пустую папку (не поверх старых сборок v0.6/v0.7). Если переносишь сейвы — скопируй свою папку `data\`.
2. **Не обновляй сборку через `larp-launcher.exe`!** Автообновление скачает оригинальный `larp.exe` и затрёт все фиксы для RDNA 2 (в нашем `lmb.toml` проверка обновлений уже отключена).
3. **Запусти `Play_GTA6.bat`:**
   - При первом запуске скрипт сам поищет `game_scarlett_master.exe` рядом, а если не найдёт — **один раз** откроет окно выбора файла и сохранит путь в `lmb.toml`.
   - На первом запуске дождись полной компиляции шейдеров на стартовом экране — дальше игра будет запускаться быстро.
4. **Опционально — 2 MB Large Pages (`Play_GTA6_LargePages.bat`):**
   - Уменьшает промахи кэша CPU (dTLB) и делает фреймтайм / 1% low ровнее.
   - **Требует один раз выдать права администратора:** открой `larp-launcher.exe` → нажми **Enable 2 MB Large Pages (Admin)** (подтверди UAC) и **перезагрузи ПК / перезайди в Windows**. После этого запускай игру через `Play_GTA6_LargePages.bat`.
5. **Горячие клавиши в игре:** `F10` — меню настроек, `F9` — оверлей FPS.
