# RDNA 2 (RX 6800 XT) Fixes & Performance Optimization Fork (`larp-more-better v0.7.0-hotfix2`)

Этот форк основан на **`larp-more-better v0.7.0-hotfix2`** и содержит полный набор проверенных исправлений для видеокарт **AMD RDNA 2 (RX 6000 / RX 6800 XT)**, патч дальности теней **CSM Cascade 0**, разблокировку **FSR 4.1.2 + Intel XeSS 2× Frame Generation** на AMD и оптимизированный игровой пресет с прямым `.bat`-запускатором.

Тестовый стенд: **Intel Core i9-9900K (8C/16T) · AMD Radeon RX 6800 XT 16 GB (RDNA 2) · Windows 11 · GTA 6 Recomp (Xbox Series master)**.

---

## 📊 Сравнение производительности (До / После)

Все замеры выполнены в одной и той же точке игрового мира (балкон Джейсона) с удержанием 40–60 секунд в установившемся режиме (`0` перекомпиляций шейдеров, `0` фризов, `making=0`), с активными **RT GI**, **RT Reflections**, **FSR 4.1.2**, **Intel XeSS 2× Frame Generation** и **удлинёнными тенями (`LARP_CSM_EXTEND=1`)**:

| Конфигурация | Вывод / Внутр. рендер | Нативный FPS (trimmed) | Время кадра | 1% Low (нативный) | Отображаемый FPS (XeSS 2×) | VRAM | Прирост к базе |
|---|---|---|---|---|---|---|---|
| **База (`PS5 Pro`, `2560×1440`, FSR 4 Bal)** | `2560×1440` (`1488×832`) | `28.69 FPS` | `34.86 мс` | `27.33 FPS` | `~57.4 FPS` | `9 835 МБ` | `0.0%` |
| **Series S + FSR 4 Bal (`clean`)** | `2560×1440` (`1488×832`) | `30.19 FPS` | `33.13 мс` | `29.30 FPS` | `~60.4 FPS` | `9 026 МБ` | `+5.2%` |
| **Series S + FSR 4 Perf (`0.50`)** | `2560×1440` (`1280×720`) | `31.52 FPS` | `31.72 мс` | `30.41 FPS` | `~63.0 FPS` | `8 950 МБ` | `+9.9%` |
| **Оптимизированный `2560×1440` (чистый GI + SSRO 4)** | `2560×1440` (`1152×648`) | `32.37 FPS` | `30.90 мс` | `31.23 FPS` | `~64.7 FPS` | `8 310 МБ` | `+12.8%` |
| **🔥 Итог: нативный `1920×1080` + FSR 4 Ultra Quality (`0.77`)** | **`1920×1080` (`1472×832`)** | **`33.28 FPS`** | **`30.05 мс`** | **`31.81 FPS`** | **`~66.6 FPS`** | **`~8 310 МБ`** | **`+16.0%` (+16.4% 1% Low)** |

### Что дало наибольший эффект:
- **Нативный `1920×1080` 1:1 + FSR 4.1.2 Ultra Quality (`0.77` = `1472×832`):** убирает мыльный нецелочисленный даунскейл `1440p → 1080p` на Full HD мониторе, даёт на **62% больше реальных пикселей рендера** чем `1152×648` (фактически уровень 2K Balanced внутри) и одновременно экономит ~2–3 мс на проходах FSR 4 и XeSS 2× FG.
- **Профиль `console = "series-s"` + ручной тюнинг `[graphics.game]`:** снижает число draw-вызовов (`5760 → 5209`) и потребление VRAM (`-1.53 ГБ`) при полностью сохранённых RT GI, RT-отражениях и High-текстурах.
- **Оптимизации движка в `[overrides]`:** `LARP_SMART_SPLIT=1`, `LARP_FIX_BOUND_SPLIT_RENDER_RES=1`, `LARP_ECL_COALESCE=1`, `LARP_OPT_RT_LIVE_LEAN=1`, `LARP_HOST_OFFLOCK_PREP=1`, `LARP_WHOLE_ATOMIC=1`, `LARP_SHADOW_FAST_LOOKUP=1`, `LARP_HEAP_PASS_CLAIM=1`, `LARP_SUBMIT_POST_OFFLOAD=1`, `LARP_PRECISE_COPY_WAIT=1`.

---

## 🛠️ Что исправлено в исходном коде

### 1. Исправление вылетов, трассировки лучей (RT) и контуров листвы на AMD RDNA 2 (RX 6000)
- **Детект RDNA 2/RDNA 4 и AMD RT-режим в хосте (`crates/larp-gpu/src/host.rs`):** передача `set_host_rdna2` / `set_host_rdna4` по PCI Device ID и включение AMD-ветки `set_host_rt`.
- **Неунифицированные индексы дескрипторов и ветвления на AMD (`crates/larp-shader/src/emit/bitcode/opt/amd_branches.rs`, `crates/larp-shader/src/emit/shader/nonuniform.rs`):** устранены сбои компилятора драйвера `amdxc64.dll` и зависания/вылеты (`0x887A0006`) на RDNA 2 при входе в игровой мир.
- **Фикс ступенчатых тёмных контуров в небе над деревьями/листвой (`LARP_KILLS_GO_ON`, порт PR `#3535` / issue `#3027`, `crates/larp-shader/src/emit/lower.rs`, `emit/mod.rs`, `shader_cache.rs`, `host.rs`):** при `LARP_NO_LIVE_QUADS` убитые пиксели выходили сразу на `kill`, из-за чего у соседних пикселей в 2×2-кваде ломались производные `ddx`/`ddy` (mip LOD) на краях альфа-тестовой листвы. Теперь пиксели продолжают выполнение до экспорта (без `isHelperLane`/`QuadRead`, чтобы не вызывать `0x887A0006` на AMD), за исключением 5 известных небезопасных шейдеров (`AMD_UNSAFE_KILLS_GO_ON`: `35dff73759428365`, `43fc2af1f70920f1`, `59b1ba494f18c894`, `b37565055f2f7d3b`, `c10e7d95d8266d2a`). Влияние на FPS минимальное (`32.2–33.0` нативных FPS, ~`64.5–65.9` с XeSS 2×); при необходимости отключается через `LARP_KILLS_GO_ON=0`.
- **Исправление 16×16 квадратных артефактов солнечных теней и RT (`crates/larp-gpu/src/rt.rs`, `crates/larp-gpu/src/draw.rs`, `crates/larp-shader/src/emit/by_hash.rs`, `lower.rs`, `shader.rs`):** корректная обработка RT-проходов, отбрасывание несобранных консольных BVH-проходов на AMD (`LARP_RT_DROP_UNBUILT`), обход бага `W6-MESH-F16-INTRINSIC-SRAM=0` (убирает чёрные машины/объекты на RDNA 2).
- **Разблокировка FSR 4.1.2 и Intel XeSS 2× Frame Generation на AMD (`crates/larp-gpu/src/fsr.rs`, `crates/larp-gpu/src/xefg.rs`):** стабильная связка `LARP_FSR_VERSION=4` + `LARP_XESS_FG=2` на RX 6800 XT.

### 2. Увеличение дальности прорисовки теней CSM (`apps/larp/src/csm.rs`)
- В оригинальном консольном билде `EntityTracker` сжимал `CSM Cascade 0` до ~4 метров перед персонажем.
- Добавлен патч **`LARP_CSM_EXTEND=1`** (и опциональный `LARP_CSM_RES=1024..4096`), отключающий 4-метровое сжатие нулевого каскада теней — тени на дорогах, зданиях и объектах отрисовываются на полной дистанции без резкой границы под ногами.

### 3. Устранение визуальных артефактов при оптимизации
- **Мельтешащие тёмные пятна RT GI на освещённых стенах:** выявлены и устранены (причиной были `global_illumination_quality = "low"` и небезопасные для RDNA 2 флаги `LARP_RT_OWN_COMPACTION`, `LARP_RT_TL_REFIT`, `LARP_DEEP_BARRIERS`, `LARP_STORE_PROVENANCE`). Возвращён стабильный `global_illumination_quality = "medium"` и стандартные барьеры D3D12.
- **Чёрные точки/рябь под машинами:** устранены поднятием `ssro_sample_count = "4"`, `shadow_soft_shadows = "medium"`, `directional_shadow_quality = "medium"`, `directional_screen_space_shadow_quality = "1"`, `rt_dynamic_shadows = "on"`, `reflection_quality = "medium"`.

---

## 🚀 Готовый пресет и прямой запускатор

В папке [`presets/rdna2-rx6800xt/`](presets/rdna2-rx6800xt/) лежат:
- [`lmb.optimized.toml`](presets/rdna2-rx6800xt/lmb.optimized.toml) — готовый оптимизированный конфиг (пропишите свои пути `game_dir` и `cache_dir` в секции `[meta]`).
- [`Play_GTA6_Optimized.bat`](presets/rdna2-rx6800xt/Play_GTA6_Optimized.bat) — прямой запуск `bin\larp.exe` в обход лаунчера (с правильными `LARP_CONFIG`, `LARP_DATA_DIR`, `LARP_CACHE_DIR`), чтобы случайно не перезаписать настройки кликом по пресету в лаунчере.
