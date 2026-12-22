//! Native extended CSM Cascade 0 shadow distance (`LARP_CSM_EXTEND`, default ON),
//! smooth cascade split progression (`LARP_CSM_SPLITS`, default `15,38,85,158` m),
//! and optional Ultra CSM resolution override (`LARP_CSM_RES=2560|3072|4096`).
//!
//! What the title does (retail build `b99f876b`, image offsets):
//! 1. In `CCascadeShadows::UpdateCascades` (`+0x97DB00`), right after calling `+0x980640`
//!    (`+0x97DC9C`), the title reads 5 split distances `f32[5]` from `+0x84DDB40`
//!    (stock outdoor values: `[0.05, 3.475, 11.305, 39.961, 158.897]` meters).
//!    Detouring `+0x980640` overrides `split[1..=4]` to a smooth progression (default
//!    `[15.0, 38.0, 85.0, 158.0]` m, within stock 158.9 m outer bound) whenever outdoor splits
//!    are active (`split[1] > 0.5 && split[4] > 30.0`), with zero shader recompilation or GPU cost.
//! 2. In `CCascadeShadows` cascade-sphere setup (`+0x981410`), Cascade 0 (`r14d == 0`) enters
//!    `EntityTracker` (`+0x2ee0f0`), collapsing Cascade 0 into a tight ~4 m sphere around the
//!    player. Enabled by default (`LARP_CSM_EXTEND=0` disables).
//! 3. In `GetCascadeShadowMapRes` (`+0x1CE8BB0`), the per-cascade resolution table at `+0x63DEFF8`
//!    is `[Low=1536, Med=1280, High=2048, Ultra=4096]`. `LARP_CSM_RES=<N>` patches the Ultra slot.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

const CHECK_AT: usize = 0x98_1410;
const PATCH_AT: usize = 0x98_1413;

/// `test r14d, r14d` (`45 85 f6`) ; `jne +0xfc` (`0f 85 fc 00 00 00`, target `+0x981515`).
const EXPECTED: [u8; 9] = [0x45, 0x85, 0xf6, 0x0f, 0x85, 0xfc, 0x00, 0x00, 0x00];
/// `jmp +0xfd` (`e9 fd 00 00 00`, target `+0x981515`) ; `nop` (`90`).
const JMP_SKIP: [u8; 6] = [0xe9, 0xfd, 0x00, 0x00, 0x00, 0x90];

/// Pre-split update helper called once per frame at `+0x97DC9C` immediately before reading
/// `split[0..4]` from `+0x84DDB40`.
const CSM_PREP_AT: usize = 0x98_0640;
/// First 16 bytes of `+0x980640` (clean instruction boundary, no RIP-relative operands):
/// `push rsi; push rdi; push rbx; sub rsp, 0x60; vmovaps [rsp+0x50], xmm6; mov rsi, rcx`.
const CSM_PREP_PROLOGUE: [u8; 16] = [
    0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x60, 0xC5, 0xF8, 0x29, 0x74, 0x24, 0x50, 0x48, 0x89, 0xCE,
];
/// `CCascadeShadows` split distances `f32[5]` (`[near, c0, c1, c2, c3]` in meters).
const CSM_SPLITS_AT: usize = 0x84D_DB40;

/// Default smooth cascade splits (meters), staying within stock 158.9 m outer bound:
/// Cascade 0 crisp to 15 m, then gentle progression to 38 m / 85 m / 158 m.
const DEFAULT_SMOOTH_SPLITS: [f32; 4] = [15.0, 38.0, 85.0, 158.0];

const RES_TABLE_AT: usize = 0x63D_EFF8;
const RES_ULTRA_AT: usize = RES_TABLE_AT + 12;
/// `[1536, 1280, 2048, 4096]` in little-endian.
const EXPECTED_RES_TABLE: [u8; 16] = [
    0x00, 0x06, 0x00, 0x00, // 1536
    0x00, 0x05, 0x00, 0x00, // 1280
    0x00, 0x08, 0x00, 0x00, // 2048
    0x00, 0x10, 0x00, 0x00, // 4096
];

static CSM_PREP_ORIG: AtomicUsize = AtomicUsize::new(0);
static CSM_SPLITS_ADDR: AtomicUsize = AtomicUsize::new(0);
static CSM_LOGGED_ONCE: AtomicBool = AtomicBool::new(false);
static TARGET_SPLITS: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();

fn matches(base: usize, size: usize, at: usize, bytes: &[u8]) -> bool {
    if at.checked_add(bytes.len()).is_none_or(|end| end > size) {
        return false;
    }
    // SAFETY: inside the mapped image (checked against its size).
    unsafe { std::slice::from_raw_parts((base + at) as *const u8, bytes.len()) == bytes }
}

fn parse_splits(raw: &str) -> Option<[f32; 4]> {
    let parts: Vec<f32> = raw
        .split(',')
        .map(|s| s.trim().parse::<f32>().ok())
        .collect::<Option<Vec<_>>>()?;
    if parts.len() != 4 {
        return None;
    }
    if parts[0] < 2.0 || parts[1] <= parts[0] || parts[2] <= parts[1] || parts[3] <= parts[2] || parts[3] > 600.0 {
        return None;
    }
    Some([parts[0], parts[1], parts[2], parts[3]])
}

extern "system" fn csm_prep_detour(ctx: *mut c_void) {
    type Original = extern "system" fn(*mut c_void);
    let orig_addr = CSM_PREP_ORIG.load(Ordering::Acquire);
    if orig_addr != 0 {
        // SAFETY: installed detour saved the original function with this exact Windows x64 ABI.
        let original: Original = unsafe { std::mem::transmute(orig_addr) };
        original(ctx);
    }

    let splits_addr = CSM_SPLITS_ADDR.load(Ordering::Relaxed);
    let Some(&target) = TARGET_SPLITS.get() else {
        return;
    };
    if splits_addr == 0 {
        return;
    }

    // SAFETY: `splits_addr` points to the title's live 5-float cascade split table in `.data`,
    // executed synchronously on the render update thread right before reading those splits.
    unsafe {
        let ptr = splits_addr as *mut f32;
        let near = ptr.read();
        let s0 = ptr.add(1).read();
        let s1 = ptr.add(2).read();
        let s2 = ptr.add(3).read();
        let s3 = ptr.add(4).read();
        // Only override normal outdoor gameplay splits (preserve special interior/cutscene modes).
        if near >= 0.0 && s0 > 0.5 && s3 > 30.0 {
            ptr.add(1).write(target[0]);
            ptr.add(2).write(target[1]);
            ptr.add(3).write(target[2]);
            ptr.add(4).write(target[3]);
            if !CSM_LOGGED_ONCE.swap(true, Ordering::Relaxed) {
                tracing::info!(
                    stock = ?[near, s0, s1, s2, s3],
                    active = ?[near, target[0], target[1], target[2], target[3]],
                    "CSM cascade splits active (meters)"
                );
                println!(
                    "title patch    CSM splits (m): stock [{:.2}, {:.2}, {:.2}, {:.2}, {:.2}] -> active [{:.2}, {:.2}, {:.2}, {:.2}, {:.2}]",
                    near, s0, s1, s2, s3, near, target[0], target[1], target[2], target[3]
                );
            }
        }
    }
}

/// Applies native CSM patches (`LARP_CSM_EXTEND` default ON, `LARP_CSM_SPLITS` default `15,38,85,158`,
/// `LARP_CSM_RES` optional) before the title runs.
pub fn install(base: usize, size: usize) {
    let extend_on = !matches!(
        std::env::var("LARP_CSM_EXTEND").unwrap_or_default().trim().to_ascii_lowercase().as_str(),
        "0" | "off" | "false" | "no" | "stock"
    );
    if extend_on {
        let msg = extend_cascade0(base, size);
        println!("title patch    {msg}");
        tracing::info!("title patch: {msg}");
    }

    let splits_env = std::env::var("LARP_CSM_SPLITS").ok();
    let wanted_splits: Option<[f32; 4]> = match splits_env.as_deref().map(str::trim) {
        Some("") | None => extend_on.then_some(DEFAULT_SMOOTH_SPLITS),
        Some(v) if matches!(v.to_ascii_lowercase().as_str(), "0" | "off" | "stock" | "default" | "false" | "no") => None,
        Some(v) => match parse_splits(v) {
            Some(parsed) => Some(parsed),
            None => {
                let msg = format!("CSM splits ignored: LARP_CSM_SPLITS={v} (expected 4 ascending meters, e.g. 15,38,85,158)");
                println!("title patch    {msg}");
                tracing::warn!("title patch: {msg}");
                extend_on.then_some(DEFAULT_SMOOTH_SPLITS)
            }
        },
    };
    if let Some(splits) = wanted_splits {
        let msg = install_split_detour(base, size, splits);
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

fn install_split_detour(base: usize, size: usize, splits: [f32; 4]) -> String {
    if !matches(base, size, CSM_PREP_AT, &CSM_PREP_PROLOGUE) {
        return "CSM splits left out: prologue at +0x980640 did not match (another build?)".into();
    }
    if CSM_SPLITS_AT + 20 > size {
        return "CSM splits left out: split table offset out of image range".into();
    }
    let _ = TARGET_SPLITS.set(splits);
    CSM_SPLITS_ADDR.store(base + CSM_SPLITS_AT, Ordering::Relaxed);
    // SAFETY: verified exact 16-byte prologue at +0x980640 with no RIP-relative operands,
    // installed before any title threads start.
    match unsafe {
        larp_loader::detour(
            base + CSM_PREP_AT,
            &CSM_PREP_PROLOGUE,
            &[],
            csm_prep_detour as *const () as usize,
            &CSM_PREP_ORIG,
        )
    } {
        Ok(()) => format!(
            "CSM smooth cascade splits armed: C0={:.1}m C1={:.1}m C2={:.1}m C3={:.1}m (LARP_CSM_SPLITS)",
            splits[0], splits[1], splits[2], splits[3]
        ),
        Err(e) => format!("CSM splits detour failed at +{CSM_PREP_AT:#x}: {e}"),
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
    "CSM Cascade 0 EntityTracker 4m shrink disabled (native default; LARP_CSM_EXTEND=0 to disable)".into()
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
