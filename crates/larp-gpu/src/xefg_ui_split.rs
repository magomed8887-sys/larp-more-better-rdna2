//! Temporal static-vs-moving UI splitter for Intel XeSS Frame Generation.
//!
//! XeSS-FG faces an inherent trade-off between its two UI handling modes:
//! - UI interpolation (`UI_COMPOSITION_DISABLED`): world-space icons (`(F) Pick up`,
//!   waypoints) glide at 60 FPS, but static 1px crosshairs ghost/split over moving textures.
//! - UI composition (`UI_COMPOSITION_ENABLED`): static crosshairs are 100% razor-sharp,
//!   but world-space icons pinned to 3D objects stutter at native 30 Hz.
//!
//! This lightweight 2-pass compute filter (~0.08 ms) resolves both at once when the title
//! supplies a separate premultiplied-alpha UI plane (`over`):
//! 1. `MotionGrid`: compares **alpha silhouettes only** (`abs(cur.a - prev.a)`) in 8x8 tiles
//!    with 12-frame temporal hysteresis (ping-ponged 32 KB R8_UNORM grids) so:
//!    - RGB changes inside static HUD (scrolling/rotating minimap, clock, ammo, bars) NEVER
//!      trigger motion.
//!    - Corner HUD safe zones (bottom-left minimap + orbiting perimeter blips, top-right HUD)
//!      always remain pinned to `RES_UI` (zero flicker).
//!    - Moving world-space icons (`(F) Pick up`, bus-stop icon, waypoints) trigger cleanly
//!      and stay continuously classified as moving across slow pans / direction reversals
//!      (~400 ms hysteresis hold, eliminating frame-to-frame strobe blinking).
//! 2. `SplitUi`: dilates the tile mask by +-1 tile (+-8 px, 24x24 px kernel):
//!    - Moving world-space UI pixels are composited into `hudless_out` (`RES_HUDLESS_COLOR`),
//!      so XeSS-FG interpolates them smoothly at full 60 FPS along with the 3D world.
//!    - Static UI pixels (crosshair, minimap, HUD) stay in `ui_static_out` (`RES_UI`),
//!      so XeSS-FG composites them un-warped with zero ghosting and zero flicker.
//!
//! Disable via `LARP_XESS_UI_SPLIT=0`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};

const SLOTS_PER_DISPATCH: u32 = 5; // t0, t1, t2, u0, u1
const RING_DISPATCHES: u32 = 64;
const HEAP_DESCRIPTORS: u32 = SLOTS_PER_DISPATCH * RING_DISPATCHES;
const POOL_SLOTS: usize = 4;

const HLSL_GRID: &str = r#"
cbuffer Params : register(b0) {
    uint width;
    uint height;
    uint grid_w;
    uint grid_h;
};

Texture2D<float4> ui_cur : register(t0);
Texture2D<float4> ui_prev : register(t1);
Texture2D<float>  grid_prev : register(t2);
RWTexture2D<unorm float> grid_out : register(u0);

[numthreads(8, 8, 1)]
void MotionGrid(uint3 tid : SV_DispatchThreadID) {
    if (tid.x >= grid_w || tid.y >= grid_h) {
        return;
    }
    // Keep corner static HUD zones (bottom-left minimap + perimeter blips,
    // top-right weapon/wanted/cash/overlay) permanently in RES_UI so they never flicker.
    float cx = (float(tid.x) + 0.5) / float(grid_w);
    float cy = (float(tid.y) + 0.5) / float(grid_h);
    if ((cx < 0.28 && cy > 0.65) || (cx > 0.72 && cy < 0.22)) {
        grid_out[tid.xy] = 0.0;
        return;
    }

    uint x0 = tid.x * 8u;
    uint y0 = tid.y * 8u;
    uint x1 = min(x0 + 8u, width);
    uint y1 = min(y0 + 8u, height);
    float max_a = 0.0;
    [loop] for (uint y = y0; y < y1; ++y) {
        [loop] for (uint x = x0; x < x1; ++x) {
            float ca = ui_cur.Load(int3(x, y, 0)).a;
            float pa = ui_prev.Load(int3(x, y, 0)).a;
            max_a = max(max_a, abs(ca - pa));
        }
    }
    float prev = grid_prev.Load(int3(tid.xy, 0));
    // Alpha-silhouette motion triggers 1.0; decays over ~12 frames (~400 ms at 30 FPS)
    // so moving world-space prompts never strobe between HUDless and RES_UI.
    grid_out[tid.xy] = (max_a > 0.06) ? 1.0 : max(0.0, prev - 0.08);
}
"#;

const HLSL_SPLIT: &str = r#"
cbuffer Params : register(b0) {
    uint width;
    uint height;
    uint grid_w;
    uint grid_h;
};

Texture2D<float4> scene_in : register(t0);
Texture2D<float4> ui_cur : register(t1);
Texture2D<float>  grid_in : register(t2);

RWTexture2D<float4> hudless_out : register(u0);
RWTexture2D<float4> ui_static_out : register(u1);

[numthreads(16, 16, 1)]
void SplitUi(uint3 tid : SV_DispatchThreadID) {
    if (tid.x >= width || tid.y >= height) {
        return;
    }
    int2 p = int2(tid.xy);
    float4 scene = scene_in.Load(int3(p, 0));
    float4 ui = ui_cur.Load(int3(p, 0));
    if (ui.a <= 0.001) {
        hudless_out[tid.xy] = scene;
        ui_static_out[tid.xy] = float4(0.0, 0.0, 0.0, 0.0);
        return;
    }
    // Keep corner static HUD zones strictly static even near edges.
    float nx = float(tid.x) / float(width);
    float ny = float(tid.y) / float(height);
    if ((nx < 0.28 && ny > 0.65) || (nx > 0.72 && ny < 0.22)) {
        hudless_out[tid.xy] = scene;
        ui_static_out[tid.xy] = ui;
        return;
    }
    int2 g = int2(tid.x >> 3, tid.y >> 3);
    int2 gmax = int2(int(grid_w) - 1, int(grid_h) - 1);
    float moving = 0.0;
    [unroll] for (int dy = -1; dy <= 1; ++dy) {
        [unroll] for (int dx = -1; dx <= 1; ++dx) {
            int2 q = clamp(g + int2(dx, dy), int2(0, 0), gmax);
            moving = max(moving, grid_in.Load(int3(q, 0)));
        }
    }
    if (moving > 0.10) {
        hudless_out[tid.xy] = float4(ui.rgb + (1.0 - ui.a) * scene.rgb, 1.0);
        ui_static_out[tid.xy] = float4(0.0, 0.0, 0.0, 0.0);
    } else {
        hudless_out[tid.xy] = scene;
        ui_static_out[tid.xy] = ui;
    }
}
"#;

pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        !std::env::var("LARP_XESS_UI_SPLIT")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
    })
}

fn supports_uav_format(format: DXGI_FORMAT) -> bool {
    matches!(
        format,
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R16G16B16A16_FLOAT
    )
}

struct Pipeline {
    root: ID3D12RootSignature,
    pso_grid: ID3D12PipelineState,
    pso_split: ID3D12PipelineState,
    heap: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
}

static PIPELINE: OnceLock<Option<Pipeline>> = OnceLock::new();

fn pipeline(device: &ID3D12Device) -> Option<&'static Pipeline> {
    PIPELINE
        .get_or_init(|| match build_pipeline(device) {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::warn!(error = %e, "XeSS UI splitter: compute pipeline could not be built; falling back");
                None
            }
        })
        .as_ref()
}

fn build_pipeline(device: &ID3D12Device) -> windows::core::Result<Pipeline> {
    use windows::core::s;
    let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
    let ranges = [
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 3,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 0,
        },
        D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
            NumDescriptors: 2,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: 3,
        },
    ];
    let params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 4,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: ranges.len() as u32,
                    pDescriptorRanges: ranges.as_ptr(),
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
    ];
    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: params.as_ptr(),
        NumStaticSamplers: 0,
        pStaticSamplers: std::ptr::null(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };
    let cs_grid = crate::host::compile(HLSL_GRID, s!("MotionGrid"), s!("cs_5_1"))?;
    let cs_split = crate::host::compile(HLSL_SPLIT, s!("SplitUi"), s!("cs_5_1"))?;
    // SAFETY: live device, root signature desc, and compiled shader bytecodes.
    unsafe {
        let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
        D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
        let blob = blob.ok_or_else(windows::core::Error::empty)?;
        let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
        let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
        let make_pso = |code: &[u8]| -> windows::core::Result<ID3D12PipelineState> {
            let pso_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: code.as_ptr().cast(),
                    BytecodeLength: code.len(),
                },
                ..Default::default()
            };
            let res = device.CreateComputePipelineState(&pso_desc);
            std::mem::forget(pso_desc.pRootSignature);
            res
        };
        let pso_grid = make_pso(&cs_grid)?;
        let pso_split = make_pso(&cs_split)?;
        let heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: kind,
            NumDescriptors: HEAP_DESCRIPTORS,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        })?;
        Ok(Pipeline {
            cpu: heap.GetCPUDescriptorHandleForHeapStart().ptr,
            gpu: heap.GetGPUDescriptorHandleForHeapStart().ptr,
            step: device.GetDescriptorHandleIncrementSize(kind),
            root,
            pso_grid,
            pso_split,
            heap,
            next: AtomicU32::new(0),
        })
    }
}

struct State {
    size: [u32; 2],
    format: i32,
    scene_copy: ID3D12Resource,
    ui_prev: ID3D12Resource,
    /// Ping-pong motion grids (both rest in `NON_PIXEL_SHADER_RESOURCE`).
    grids: [ID3D12Resource; 2],
    grid_idx: usize,
    hudless_pool: Vec<Arc<ID3D12Resource>>,
    ui_static_pool: Vec<Arc<ID3D12Resource>>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn make_tex(
    device: &ID3D12Device,
    size: [u32; 2],
    format: DXGI_FORMAT,
    flags: D3D12_RESOURCE_FLAGS,
    initial: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        CreationNodeMask: 1,
        VisibleNodeMask: 1,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: flags,
        ..Default::default()
    };
    let mut res: Option<ID3D12Resource> = None;
    // SAFETY: live device and valid 2D texture descriptor.
    unsafe {
        device
            .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, initial, None, &mut res)
            .ok()?;
    }
    res
}

fn pick_or_make(
    device: &ID3D12Device,
    pool: &mut Vec<Arc<ID3D12Resource>>,
    size: [u32; 2],
    format: DXGI_FORMAT,
) -> Option<Arc<ID3D12Resource>> {
    if let Some(free) = pool.iter().find(|s| Arc::strong_count(s) == 1) {
        return Some(Arc::clone(free));
    }
    if pool.len() >= POOL_SLOTS {
        return None;
    }
    let tex = make_tex(
        device,
        size,
        format,
        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        D3D12_RESOURCE_STATE_COPY_SOURCE,
    )?;
    let arc = Arc::new(tex);
    pool.push(Arc::clone(&arc));
    Some(arc)
}

pub(crate) fn clear_pools() {
    let old = STATE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(s) = old {
        crate::host::retire((s.scene_copy, s.ui_prev, s.grids, s.hudless_pool, s.ui_static_pool));
    }
}

/// Splits `ui_cur` (in `D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE`) against the previous
/// frame's UI and composites moving world-space UI into `hudless_out` while keeping static
/// HUD in `ui_static_out`. `scene_src` must be in `D3D12_RESOURCE_STATE_COPY_SOURCE`.
/// Both returned textures are left in `D3D12_RESOURCE_STATE_COPY_SOURCE`.
pub(crate) fn split(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    scene_src: &ID3D12Resource,
    ui_cur: &ID3D12Resource,
    size: [u32; 2],
    format: DXGI_FORMAT,
) -> Option<(Arc<ID3D12Resource>, Arc<ID3D12Resource>)> {
    if !enabled() || !supports_uav_format(format) || size[0] == 0 || size[1] == 0 {
        return None;
    }
    let pipe = pipeline(device)?;
    let grid_w = size[0].div_ceil(8);
    let grid_h = size[1].div_ceil(8);

    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_ref().is_none_or(|s| s.size != size || s.format != format.0) {
        if let Some(old) = guard.take() {
            crate::host::retire((old.scene_copy, old.ui_prev, old.grids, old.hudless_pool, old.ui_static_pool));
        }
        let scene_copy = make_tex(
            device,
            size,
            format,
            D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )?;
        let ui_prev = make_tex(
            device,
            size,
            format,
            D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )?;
        let grid0 = make_tex(
            device,
            [grid_w, grid_h],
            DXGI_FORMAT_R8_UNORM,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )?;
        let grid1 = make_tex(
            device,
            [grid_w, grid_h],
            DXGI_FORMAT_R8_UNORM,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )?;
        *guard = Some(State {
            size,
            format: format.0,
            scene_copy,
            ui_prev,
            grids: [grid0, grid1],
            grid_idx: 0,
            hudless_pool: Vec::new(),
            ui_static_pool: Vec::new(),
        });
    }
    let st = guard.as_mut()?;
    let hudless_out = pick_or_make(device, &mut st.hudless_pool, size, format)?;
    let ui_static_out = pick_or_make(device, &mut st.ui_static_pool, size, format)?;

    let prev_idx = st.grid_idx;
    let cur_idx = 1 - prev_idx;
    st.grid_idx = cur_idx;
    let grid_prev = &st.grids[prev_idx];
    let grid_cur = &st.grids[cur_idx];

    let slot1 = (pipe.next.fetch_add(1, Ordering::Relaxed) % RING_DISPATCHES) * SLOTS_PER_DISPATCH;
    let slot2 = (pipe.next.fetch_add(1, Ordering::Relaxed) % RING_DISPATCHES) * SLOTS_PER_DISPATCH;
    let cpu_at = |idx: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pipe.cpu + (idx * pipe.step) as usize };
    let gpu_at = |idx: u32| D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pipe.gpu + u64::from(idx * pipe.step) };

    let srv_desc = |fmt: DXGI_FORMAT| D3D12_SHADER_RESOURCE_VIEW_DESC {
        Format: fmt,
        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
        },
    };
    let uav_desc = |fmt: DXGI_FORMAT| D3D12_UNORDERED_ACCESS_VIEW_DESC {
        Format: fmt,
        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
            Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 },
        },
    };

    let srv_color = srv_desc(format);
    let srv_grid = srv_desc(DXGI_FORMAT_R8_UNORM);
    let uav_color = uav_desc(format);
    let uav_grid = uav_desc(DXGI_FORMAT_R8_UNORM);
    let constants = [size[0], size[1], grid_w, grid_h];

    // SAFETY: live device, open recording command list, valid descriptors and resource transitions.
    unsafe {
        // 1. Copy `scene_src` -> `scene_copy` and transition `grid_cur` -> UAV (`grid_prev` rests in SRV).
        list.ResourceBarrier(&[
            crate::host::transition(
                &st.scene_copy,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_COPY_DEST,
            ),
            crate::host::transition(
                grid_cur,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            ),
        ]);
        list.CopyResource(&st.scene_copy, scene_src);
        list.ResourceBarrier(&[crate::host::transition(
            &st.scene_copy,
            D3D12_RESOURCE_STATE_COPY_DEST,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )]);

        // Pass 1 descriptors: t0=ui_cur, t1=ui_prev, t2=grid_prev, u0=grid_cur, u1=ui_static_out(unused)
        device.CreateShaderResourceView(ui_cur, Some(&srv_color), cpu_at(slot1));
        device.CreateShaderResourceView(&st.ui_prev, Some(&srv_color), cpu_at(slot1 + 1));
        device.CreateShaderResourceView(grid_prev, Some(&srv_grid), cpu_at(slot1 + 2));
        device.CreateUnorderedAccessView(grid_cur, None, Some(&uav_grid), cpu_at(slot1 + 3));
        device.CreateUnorderedAccessView(&*ui_static_out, None, Some(&uav_color), cpu_at(slot1 + 4));

        // Pass 2 descriptors: t0=scene_copy, t1=ui_cur, t2=grid_cur, u0=hudless_out, u1=ui_static_out
        device.CreateShaderResourceView(&st.scene_copy, Some(&srv_color), cpu_at(slot2));
        device.CreateShaderResourceView(ui_cur, Some(&srv_color), cpu_at(slot2 + 1));
        device.CreateShaderResourceView(grid_cur, Some(&srv_grid), cpu_at(slot2 + 2));
        device.CreateUnorderedAccessView(&*hudless_out, None, Some(&uav_color), cpu_at(slot2 + 3));
        device.CreateUnorderedAccessView(&*ui_static_out, None, Some(&uav_color), cpu_at(slot2 + 4));

        list.SetDescriptorHeaps(&[Some(pipe.heap.clone())]);
        list.SetComputeRootSignature(&pipe.root);
        list.SetComputeRoot32BitConstants(0, 4, constants.as_ptr().cast(), 0);

        // Pass 1: 8x8 tile alpha-only temporal diff + 12-frame hysteresis -> grid_cur
        list.SetPipelineState(&pipe.pso_grid);
        list.SetComputeRootDescriptorTable(1, gpu_at(slot1));
        list.Dispatch(grid_w.div_ceil(8), grid_h.div_ceil(8), 1);

        // Barrier: grid_cur UAV -> SRV; outputs COPY_SOURCE -> UAV
        list.ResourceBarrier(&[
            crate::host::transition(
                grid_cur,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            ),
            crate::host::transition(
                &hudless_out,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            ),
            crate::host::transition(
                &ui_static_out,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            ),
        ]);

        // Pass 2: Split UI into moving (blended into hudless_out) and static (ui_static_out)
        list.SetPipelineState(&pipe.pso_split);
        list.SetComputeRootDescriptorTable(1, gpu_at(slot2));
        list.Dispatch(size[0].div_ceil(16), size[1].div_ceil(16), 1);

        // Save ui_cur -> ui_prev for next frame; transition outputs UAV -> COPY_SOURCE
        list.ResourceBarrier(&[
            crate::host::transition(
                &hudless_out,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            ),
            crate::host::transition(
                &ui_static_out,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            ),
            crate::host::transition(
                ui_cur,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            ),
            crate::host::transition(
                &st.ui_prev,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                D3D12_RESOURCE_STATE_COPY_DEST,
            ),
        ]);
        list.CopyResource(&st.ui_prev, ui_cur);
        list.ResourceBarrier(&[
            crate::host::transition(
                &st.ui_prev,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            ),
            crate::host::transition(
                ui_cur,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            ),
        ]);
    }
    Some((hudless_out, ui_static_out))
}

#[cfg(test)]
mod tests {
    use super::{HLSL_GRID, HLSL_SPLIT};
    use windows::core::s;

    #[test]
    fn shaders_compile() {
        assert!(crate::host::compile(HLSL_GRID, s!("MotionGrid"), s!("cs_5_1")).is_ok());
        assert!(crate::host::compile(HLSL_SPLIT, s!("SplitUi"), s!("cs_5_1")).is_ok());
    }
}
