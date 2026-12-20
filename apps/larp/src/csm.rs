//! Extended CSM Cascade 0 shadow distance (`LARP_CSM_EXTEND=1`) and optional
//! Ultra CSM resolution override (`LARP_CSM_RES=2560|3072|4096`).
//!
//! What the title does (retail build `b99f876b`, image offsets):
//! 1. In `CCascadeShadows` cascade-sphere setup (`+0x981410`), after computing the normal
//!    camera-frustum bounding sphere `[rsi]` for cascade `r14d`, Cascade 0 (`r14d == 0`) enters
//!    `EntityTracker` (`+0x2ee0f0`), which collapses Cascade 0 into a tight ~4 m sphere centered on
//!    the player (`1.4 m * ~2.9 = ~4.06 m`, blended at `1.0`). Beyond ~4–5 m shadows abruptly drop
//!    to the much coarser Cascade 1.
//!    When `LARP_CSM_EXTEND=1` is set, the `jne +0x981515` at `+0x981413` becomes an unconditional
//!    `jmp +0x981515; nop`, taking the exact same frustum-sphere path already used by Cascades 1/3
//!    (and by Cascade 0 whenever `EntityTracker` returns false). Zero extra RT or GPU cost.
//! 2. In `GetCascadeShadowMapRes` (`+0x1CE8BB0`), the per-cascade resolution is indexed from the
//!    4×`u32` table at `+0x63DEFF8` (`[Low=1536, Med=1280, High=2048, Ultra=4096]`).
//!    When `LARP_CSM_RES=<N>` (multiple of 256 in `1024..=4096`, e.g. `3072`) is set, the `Ultra`
//!    entry (`+0x63DF004`) is patched to `<N>`, giving a sharper-than-High cascade atlas without
//!    the full 4× pixel cost of `4096`.

const CHECK_AT: usize = 0x98_1410;
const PATCH_AT: usize = 0x98_1413;

/// `test r14d, r14d` (`45 85 f6`) ; `jne +0xfc` (`0f 85 fc 00 00 00`, target `+0x981515`).
const EXPECTED: [u8; 9] = [0x45, 0x85, 0xf6, 0x0f, 0x85, 0xfc, 0x00, 0x00, 0x00];
/// `jmp +0xfd` (`e9 fd 00 00 00`, target `+0x981515`) ; `nop` (`90`).
const JMP_SKIP: [u8; 6] = [0xe9, 0xfd, 0x00, 0x00, 0x00, 0x90];

const RES_TABLE_AT: usize = 0x63D_EFF8;
const RES_ULTRA_AT: usize = RES_TABLE_AT + 12;
/// `[1536, 1280, 2048, 4096]` in little-endian.
const EXPECTED_RES_TABLE: [u8; 16] = [
    0x00, 0x06, 0x00, 0x00, // 1536
    0x00, 0x05, 0x00, 0x00, // 1280
    0x00, 0x08, 0x00, 0x00, // 2048
    0x00, 0x10, 0x00, 0x00, // 4096
];

fn matches(base: usize, size: usize, at: usize, bytes: &[u8]) -> bool {
    if at.checked_add(bytes.len()).is_none_or(|end| end > size) {
        return false;
    }
    // SAFETY: inside the mapped image (checked against its size).
    unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) == bytes }
}

/// Applies optional CSM patches (`LARP_CSM_EXTEND`, `LARP_CSM_RES`) before the title runs.
pub fn install(base: usize, size: usize) {
    let mode = std::env::var("LARP_CSM_EXTEND").unwrap_or_default();
    if matches!(mode.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true") {
        let msg = extend_cascade0(base, size);
        println!("title patch    {msg}");
        tracing::info!("title patch: {msg}");
    }

    if let Ok(raw) = std::env::var("LARP_CSM_RES") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let msg = override_ultra_res(base, size, trimmed);
            println!("title patch    {msg}");
            tracing::info!("title patch: {msg}");
        }
    }
}

fn extend_cascade0(base: usize, size: usize) -> String {
    if !matches(base, size, CHECK_AT, &EXPECTED) {
        return "CSM extend left out: title bytes at +0x981410 did not match (another build?)".into();
    }
    // SAFETY: verified exact 6-byte `jne rel32` instruction at +0x981413; replaced with
    // `jmp rel32; nop` targeting the identical destination (+0x981515) before title threads start.
    if let Err(e) = unsafe { larp_loader::patch(base + PATCH_AT, &EXPECTED[3..], &JMP_SKIP) } {
        return format!("CSM extend: title+{PATCH_AT:#x} not patched: {e}");
    }
    "CSM Cascade 0 EntityTracker 4m shrink disabled (LARP_CSM_EXTEND=1)".into()
}

fn override_ultra_res(base: usize, size: usize, raw: &str) -> String {
    let Ok(res) = raw.parse::<u32>() else {
        return format!("CSM res ignored: LARP_CSM_RES={raw} is not a number");
    };
    if !(1024..=4096).contains(&res) || res % 256 != 0 {
        return format!("CSM res ignored: LARP_CSM_RES={res} must be a multiple of 256 in 1024..=4096");
    }
    if res == 4096 {
        return "CSM Ultra resolution left at stock 4096 (LARP_CSM_RES=4096)".into();
    }
    if !matches(base, size, RES_TABLE_AT, &EXPECTED_RES_TABLE) {
        return "CSM res left out: table at +0x63deff8 did not match (another build?)".into();
    }
    let old_ultra = 4096u32.to_le_bytes();
    let new_ultra = res.to_le_bytes();
    // SAFETY: verified 16-byte CSM resolution table in mapped title image; patching the Ultra
    // u32 slot before title threads start.
    if let Err(e) = unsafe { larp_loader::patch(base + RES_ULTRA_AT, &old_ultra, &new_ultra) } {
        return format!("CSM res: title+{RES_ULTRA_AT:#x} not patched: {e}");
    }
    format!("CSM Ultra resolution set to {res}x{res} per cascade (LARP_CSM_RES={res})")
}
