# larp-more-better-rdna2 (`0.8.2-rdna2`)

Community fork of [larp-more-better](https://github.com/larp-more-better/larp-more-better) (rebased on **v0.8.1** + selected **VODKA v0.9.1** non-NVIDIA fixes) focused on **AMD RDNA 2 (RX 6000 series)** stability, facial rig/mimic fixes, shadow quality, RTGI trail removal, performance, and flicker-free **Intel XeSS Frame Generation (2×)** HUD compositing.

Built universally with **Fat-LTO (`--profile dist`, `codegen-units=1`, `x86-64-v3`)** — works on all modern Intel (Haswell 2013+) and AMD Ryzen CPUs, and all GPUs (RDNA 2 fixes auto-activate by PCI Device ID).

---

## English

### What's New in `0.8.2-rdna2`
- **Lucia & NPC Facial Glitch Fix (`#757` / `CS_FormulaOperation` `0aa7934094794dbf`):** Ships both 1M and 2M (`heap-2097152`) DXIL replacements built from PR #4633 (`AllMemoryBarrierWithGroupSync()` around each FP16 expression round) — fixes cheek dents/creases during facial animation on AMD GPUs while keeping the full 2M descriptor heap (`views=2097152`).
- **Universal Fat-LTO Build + Expanded Bink Video Pool:** Compiled with `--profile dist` (`lto="fat"`, `codegen-units=1`, `x86-64-v3`) + expanded Bink staging pool (`128 MiB / 96 slots`) — measured **+5.6% Avg FPS**, **+7.2% 1% Low**, **+38% 0.1% Low**, and **−67% max hitch** (`173 ms → 57 ms`) on VIrage `fast-drive` (180 km/h) vs thin-LTO v0.8.1.
- **Story Mission Crash Guards (`LARP_SCRIPT_GUARD`):** Ported from VODKA v0.9.1 — safely recovers from two verified null-object script faults (`+0x3de5030` in-game console mission and `+0x4aad563` entity search) instead of crashing (`LARP_SCRIPT_GUARD=0` disables).
- **RDNA 2 Night Lighting Fix (`#4113`):** Keeps lane masks block-local on RX 6000 in irradiance-cache `Shade` (`0xa53a7977fe762268`) and `ShadeVerify` (`0x5a51983c7d66607b`).
- **Additional Stability & CPU Fixes (from VODKA v0.9.1):** HDR10 negotiation fallback to SDR (`#4134`), SDL 16 ms idle polling when no gamepad is connected, stale `CARDED` shadow-entry pruning, texture arena space recheck after allocation failure, and rejecting geometry aliases before first upload.

### Core RDNA 2 Fixes (Carried Forward)
- **RDNA 2 Stability & No TDR Crashes:** Auto-enables `LARP_NO_LIVE_QUADS=all` on RDNA 2 (`rdna2=true`) + extended AMD RT buffer retention (`LARP_RT_HOLD_FRAMES=60`).
- **Foliage Bright Sky-Outline Fix:** Auto-enables `LARP_KILLS_GO_ON=all-but:5` on AMD with `amd_branches` / `nonuniform` shader passes.
- **Extended Sun Shadows (15 m / 38 m / 85 m / 158 m):** Replaces the aggressive ~3.5 m stock/Vodka cascade cutoff with smooth `[0.05, 15.00, 38.00, 85.00, 158.00]` m CSM splits (`LARP_CSM_EXTEND=0` reverts to stock).
- **Zero-Cost RTGI Shadow-Trail Fix (`LARP_GI_TRAIL_FIX=1`):** Lowers the engine's temporal GI hysteresis (`0.995 → 0.88/0.90`) while keeping stock ray counts (`GI_BATCH=8`, `GI_ITERS=1`) — removes grainy trailing shadows behind moving cars at **0 FPS cost**.
- **XeSS Frame Generation HUD Composition + Temporal UI Splitter:** Enables `xefgSwapChainSetUiCompositionState(1)` and splits static HUD (crosshair, minimap — zero ghosting) from moving world-space prompts (`(F) TAKE`, map icons — smooth 60 FPS, zero flicker).
- **Pre-Tuned RDNA 2 Preset + Smart `.bat` Launchers:** Clean `lmb.toml` (+20% FPS overrides, `check_on_startup = false`) and two one-click launchers: `Play_GTA6.bat` and `Play_GTA6_LargePages.bat`.

### Fixed Issues — Visual Comparison

| Lucia Face Glitches on AMD (Before) | Fixed with `0aa7934094794dbf` (After) |
| :---: | :---: |
| ![Lucia face before](docs/media/lucia_face_before.jpg) | ![Lucia face after](docs/media/lucia_face_after.jpg) |

| Stock 3.5 m Shadow Cutoff (Before) | Foliage Sky-Outline Bug (Before) |
| :---: | :---: |
| ![Stock 3.5m shadows before](docs/media/before_csm_shadows.jpg) | ![Foliage sky-outline bug before](docs/media/before_foliage_outline.jpg) |

| XeSS-FG HUD Ghosting/Wobble (Before) | RTGI Noisy Shadow Trails Behind Cars (Before) |
| :---: | :---: |
| ![XeSS-FG HUD ghosting before](docs/media/before_hud_ghosting.gif) | ![RTGI shadow trails before](docs/media/before_rtgi_shadow_trails.gif) |

### Quick Start (Install & Run)
1. **Extract cleanly** into a new, empty folder (do **not** overwrite older v0.6/v0.7 installs).
   - *Upgrading from `0.8.0-rdna2` / `0.8.1-rdna2+`?* Copy your `data\` folder to keep your saves. **Note:** shaders will prewarm once on the first launch due to the new `0aa7934094794dbf` replacement and RDNA 2 night-lighting shader fix.
2. **Do NOT update through `larp-launcher.exe`!** Updating downloads the unpatched upstream binary and removes all RDNA 2 fixes (`check_on_startup = false` is already set in `lmb.toml`).
3. **Run `Play_GTA6.bat`:**
   - On the first run, it automatically searches for `game_scarlett_master.exe` (or opens a file picker **once** and saves the path into `lmb.toml`).
   - Wait for the one-time shader prewarm on the title screen to finish; all subsequent launches are fast.
4. **Optional — 2 MB Large Pages (`Play_GTA6_LargePages.bat`):**
   - Reduces CPU dTLB misses for smoother 1% lows.
   - **Requires Administrator setup once:** open `larp-launcher.exe` → click **Enable 2 MB Large Pages (Admin)** (accept the UAC prompt), then **sign out / reboot Windows once**. After that, launch the game using `Play_GTA6_LargePages.bat`.
5. **In-game hotkeys:** `F10` — settings overlay, `F9` — FPS overlay.

---

## Русский

### Что нового в `0.8.2-rdna2`
- **Фикс артефактов/вмятин на лице Люсии и NPC (`#757` / `CS_FormulaOperation` `0aa7934094794dbf`):** добавлены оба скомпилированных варианта замены (`1M` и `heap-2097152`) из PR #4633 с барьерами `AllMemoryBarrierWithGroupSync()` на каждом раунде — полностью убирает вмятины/заломы на щеках при мимике на AMD и сохраняет полную 2M-кучу дескрипторов (`views=2097152`).
- **Универсальная Fat-LTO сборка (`x86-64-v3`) + расширенный Bink-пул:** сборка с `--profile dist` (`lto="fat"`, `codegen-units=1`, `x86-64-v3` — работает на любых современных Intel/AMD) + буфер Bink-видео расширен до `128 MiB / 96 слотов`. На бенчмарке VIrage `fast-drive` (180 км/ч) дало **+5.6% среднего FPS**, **+7.2% 1% Low**, **+38% 0.1% Low** и снижение максимального фриза **со 173 мс до 57 мс**.
- **Защита от крашей в сюжетных миссиях (`LARP_SCRIPT_GUARD`, из VODKA v0.9.1):** перехватывает два проверенных null-pointer вылета скриптов (`+0x3de5030` в миссии с консолью и `+0x4aad563` при поиске сущности), не роняя игру (`LARP_SCRIPT_GUARD=0` отключает).
- **RDNA 2 фикс ночного освещения (`#4113`, из VODKA v0.9.1):** держит lane-маски локально на RX 6000 в проходах `Shade` и `ShadeVerify`.
- **Дополнительные фиксы стабильности и CPU (из VODKA v0.9.1):** корректный откат HDR10 → SDR при отказе swap chain (`#4134`), опрос SDL раз в 16 мс без геймпада, очистка устаревших записей `CARDED` теней, перепроверка арены текстур после отказа выделения и защита геометрии от битого первого аплоада.

### Базовые фиксы RDNA 2 (уже в сборке)
- **Стабильность на RDNA 2 (без вылетов и TDR):** авто-включение `LARP_NO_LIVE_QUADS=all` на RDNA 2 + удержание RT-буферов (`LARP_RT_HOLD_FRAMES=60`).
- **Фикс белой обводки деревьев на фоне неба:** авто-включение `LARP_KILLS_GO_ON=all-but:5` на AMD.
- **Увеличенная дальность теней от солнца (15 / 38 / 85 / 158 м):** вместо стокового обрыва на ~3.5 м (`LARP_CSM_EXTEND = "0"` вернёт сток).
- **Zero-cost фикс шумящих шлейфов RTGI (`LARP_GI_TRAIL_FIX=1`):** убирает зернистый шлейф теней за машинами с **0 потери FPS**.
- **Чистый HUD в XeSS Frame Generation:** прицел и миникарта без гостинга, мировые иконки (`(F) ВЗЯТЬ` и т.п.) плавные в 60 FPS и без мерцания.
- **Готовый пресет RDNA 2 + умные батники:** `Play_GTA6.bat` и `Play_GTA6_LargePages.bat`.

### Как установить и запустить
1. **Распакуй архив** в новую пустую папку (не поверх старых сборок v0.6/v0.7). Если переносишь сейвы — скопируй свою папку `data\`.
   - **Важно:** при первом запуске кэш шейдеров **прогреется заново один раз** (из-за нового шейдера мимики `0aa7934094794dbf` и RDNA 2 фикса ночного освещения) — все последующие запуски будут быстрыми.
2. **Не обновляй сборку через `larp-launcher.exe`!** Автообновление скачает оригинальный `larp.exe` и затрёт все фиксы для RDNA 2 (`check_on_startup = false` уже прописано в `lmb.toml`).
3. **Запусти `Play_GTA6.bat`:**
   - При первом запуске скрипт сам поищет `game_scarlett_master.exe` рядом, а если не найдёт — **один раз** откроет окно выбора файла и сохранит путь в `lmb.toml`.
   - На первом запуске дождись полной компиляции шейдеров на стартовом экране.
4. **Опционально — 2 MB Large Pages (`Play_GTA6_LargePages.bat`):**
   - Уменьшает промахи кэша CPU (dTLB) и делает фреймтайм / 1% low ровнее.
   - **Требует один раз выдать права администратора:** открой `larp-launcher.exe` → нажми **Enable 2 MB Large Pages (Admin)** (подтверди UAC) и **перезагрузи ПК / перезайди в Windows**. После этого запускай игру через `Play_GTA6_LargePages.bat`.
5. **Горячие клавиши в игре:** `F10` — меню настроек, `F9` — оверлей FPS.
