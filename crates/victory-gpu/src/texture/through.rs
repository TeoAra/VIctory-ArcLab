//! The first half of an alias copy ([`super::alias`]) done by a compute
//! shader instead of `CopyTextureRegion` (`VICTORY_ALIAS_COMPUTE=1`; off by
//! default).
//!
//! What it is for: the title writes some textures as R32_UINT and reads them
//! through views it placed in their memory as R9G9B9E5_SHAREDEXP. The host
//! copies the texels through a buffer: texture to buffer, then buffer to the
//! other texture. On an Intel Arc B580 (driver 32.0.101.9175) the card
//! stopped for 11 to 20 s in the first of those copies (the first command
//! after the alias copy's marker and a barrier, run 20261127-134159), and the
//! device was removed. Here a shader loads every texel of the written texture
//! through a view and stores it in the buffer at the place the copy footprint
//! gives it; the second copy is as before.
//!
//! The pass sets the list's descriptor heap, compute root signature and
//! pipeline to its own. [`taken`] tells the draw being prepared that its
//! heaps, roots and pipeline must be set again (`draw.rs` `State::bind`).
//!
//! shortcut: the views live in a ring of [`VIEWS`] slots of our own heap; a
//! slot is written again after that many conversions, whether or not the list
//! that read it has run. At about 20 such textures a frame, a list would have
//! to wait some 200 frames.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

/// Slots of the ring of views.
const VIEWS: u32 = 4096;

/// Whether the first half of alias copies is done by the shader.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_ALIAS_COMPUTE").is_some_and(|v| v == "1"))
}

thread_local! {
    /// Whether a pass was recorded since the draw being prepared set its
    /// heaps, roots and pipeline.
    static TAKEN: Cell<bool> = const { Cell::new(false) };
    /// While a draw is bound again after a pass: no alias copy is recorded.
    static AGAIN: Cell<bool> = const { Cell::new(false) };
}

/// Whether the list's heaps, compute root signature and pipeline were set to
/// the pass's since the last asking (and forgets it).
pub(crate) fn taken() -> bool {
    TAKEN.replace(false)
}

/// Whether a pass was recorded since the last [`taken`], without forgetting
/// it: a draw being bound stops there (its root parameters would be set on
/// the pass's root signature) and is bound again whole.
pub(crate) fn pending() -> bool {
    TAKEN.get()
}

/// Runs `bind` with alias copies held: the draw being bound again had its
/// views brought up to date by the first binding. (A draw that also writes
/// the source puts it back in its writing state after the copy, which reads
/// as "copy once more" to the second binding: the pass would run again and
/// leave its own heap and pipeline set for the draw, run 20261127-140840.)
pub(crate) fn again<T>(bind: impl FnOnce() -> T) -> T {
    let was = AGAIN.replace(true);
    let done = bind();
    AGAIN.set(was);
    done
}

/// Whether alias copies are held ([`again`]).
pub(crate) fn held() -> bool {
    AGAIN.get()
}

/// Loads texel `(x, y)` of one level of one layer and stores its 32 bits at
/// `offset + y * pitch + x * 4` of the buffer.
const SOURCE: &str = r#"
#define RS "DescriptorTable(SRV(t0)), UAV(u0), RootConstants(num32BitConstants=4, b0)"
Texture2DArray<uint> written : register(t0);
RWByteAddressBuffer rows : register(u0);
cbuffer Part : register(b0) { uint offset; uint pitch; uint width; uint height; };
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    rows.Store(offset + id.y * pitch + id.x * 4u, written.Load(int4(id.x, id.y, 0, 0)));
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above.
unsafe impl Sync for Pass {}

fn pass() -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let host = crate::host::host()?;
        let code = crate::host::compile(SOURCE, windows::core::s!("main"), windows::core::s!("cs_5_1")).ok()?;
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: the code lives through the calls and holds the root
        // signature; plain heap creation and queries.
        let made = unsafe {
            (|| -> windows::core::Result<Pass> {
                let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code)?;
                let pso: ID3D12PipelineState = host.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                })?;
                let views: ID3D12DescriptorHeap = host.device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: VIEWS,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })?;
                Ok(Pass {
                    cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                    gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                    step: host.device.GetDescriptorHandleIncrementSize(kind),
                    root,
                    pso,
                    views,
                    next: AtomicU32::new(0),
                })
            })()
        };
        match made {
            Ok(pass) => {
                tracing::info!("alias copies: the written texture is read into the buffer by a shader (VICTORY_ALIAS_COMPUTE=1)");
                Some(pass)
            }
            Err(e) => {
                tracing::warn!(error = %e, "alias copies: no shader to read the written texture; copied as before");
                None
            }
        }
    })
    .as_ref()
}

/// Whether the pass can do the first half for a texture of this
/// description: two-dimensional, 32-bit unsigned texels, one sample.
pub(crate) fn fits(d: &D3D12_RESOURCE_DESC) -> bool {
    const R32_UINT: i32 = 42;
    d.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D && d.Format.0 == R32_UINT && d.SampleDesc.Count == 1
}

/// Records into `list` the loads of every part of `from` into `buffer`, laid
/// out as `rows` (one footprint per part, by subresource index), `from` in a
/// state shaders other than pixel shaders read and `buffer` in the unordered
/// access state. False if the pass could not be made: nothing is recorded.
pub(crate) fn record(
    list: &crate::host::HostList,
    from: &ID3D12Resource,
    buffer: &ID3D12Resource,
    rows: &[D3D12_PLACED_SUBRESOURCE_FOOTPRINT],
) -> bool {
    let (Some(host), Some(pass)) = (crate::host::host(), pass()) else {
        return false;
    };
    // SAFETY: a live texture.
    let d = unsafe { from.GetDesc() };
    let mips = u32::from(d.MipLevels).max(1);
    // SAFETY: an open list; our own heap and pipeline; live resources.
    unsafe {
        let l = &list.list;
        l.SetDescriptorHeaps(&[Some(pass.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.pso);
        l.SetComputeRootUnorderedAccessView(1, buffer.GetGPUVirtualAddress());
        for (index, row) in rows.iter().enumerate() {
            let (mip, slice) = (index as u32 % mips, index as u32 / mips);
            let slot = pass.next.fetch_add(1, Ordering::Relaxed) % VIEWS;
            let view = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: d.Format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                        MostDetailedMip: mip,
                        MipLevels: 1,
                        FirstArraySlice: slice,
                        ArraySize: 1,
                        ..Default::default()
                    },
                },
            };
            host.device.CreateShaderResourceView(
                from,
                Some(&view),
                D3D12_CPU_DESCRIPTOR_HANDLE { ptr: pass.cpu + (slot * pass.step) as usize },
            );
            l.SetComputeRootDescriptorTable(0, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: pass.gpu + u64::from(slot * pass.step) });
            let f = row.Footprint;
            let part = [row.Offset as u32, f.RowPitch, f.Width, f.Height];
            l.SetComputeRoot32BitConstants(2, 4, part.as_ptr().cast(), 0);
            l.Dispatch(f.Width.div_ceil(8), f.Height.div_ceil(8), 1);
        }
    }
    list.keep(&pass.views);
    TAKEN.set(true);
    COUNT.fetch_add(1, Ordering::Relaxed);
    if COUNT.load(Ordering::Relaxed) == 1 {
        tracing::info!(texture = ?from.as_raw(), parts = rows.len(), "alias copies: the first texture read by the shader");
    }
    true
}

/// Textures read by the pass since the start.
static COUNT: AtomicU32 = AtomicU32::new(0);

// ---------------------------------------------------------------------------
// R9G9B9E5 as floats (`VICTORY_ALIAS_FLOAT=1`; off by default).
//
// With the first half done by the shader the B580 stopped in the second, the
// copy of the buffer into the R9G9B9E5 texture (two runs, both about 52 s in).
// So no copy at all: the views the title placed as R9G9B9E5 show a texture of
// our own in R16G16B16A16_FLOAT (`descriptor/host.rs` `make_twinned`), and a
// shader decodes the written R32_UINT texels into it. Shaders sample floats
// either way. R16 floats hold R9G9B9E5's range (up to 65408) and 11 of its
// 9 bits of mantissa.
//
// The float texture rests readable by shaders (both kinds); the pass takes it
// to unordered access and back within the list.

/// Whether R9G9B9E5 views of alias textures show a float texture of ours.
pub(crate) fn float_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_ALIAS_FLOAT").is_some_and(|v| v == "1"))
}

const R9G9B9E5_SHAREDEXP: i32 = 67;
const R16G16B16A16_FLOAT: i32 = 10;

/// The float textures by the host texture of the R9G9B9E5 view (which they
/// hold, so that its address is not another's).
#[allow(clippy::type_complexity)]
static FLOATS: std::sync::Mutex<Vec<(ID3D12Resource, ID3D12Resource)>> = std::sync::Mutex::new(Vec::new());

/// The format R9G9B9E5 views of an alias texture are made in.
pub(crate) fn float_format() -> windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT {
    windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT(R16G16B16A16_FLOAT)
}

/// The float texture that stands for `placed`, an R9G9B9E5 host texture
/// (made the first time): same size, levels and layers. None for another
/// format, or if it could not be made.
pub(crate) fn float_of(placed: &ID3D12Resource) -> Option<ID3D12Resource> {
    // SAFETY: a live texture.
    let d = unsafe { placed.GetDesc() };
    if d.Format.0 != R9G9B9E5_SHAREDEXP || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || d.SampleDesc.Count != 1 {
        return None;
    }
    let mut floats = FLOATS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, f)) = floats.iter().find(|(p, _)| p.as_raw() == placed.as_raw()) {
        return Some(f.clone());
    }
    let host = crate::host::host()?;
    let desc = D3D12_RESOURCE_DESC {
        Format: float_format(),
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Alignment: 0,
        ..d
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a texture of our own.
    let asked = unsafe {
        host.device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE,
            None,
            &mut made,
        )
    };
    let Some(made) = asked.ok().and(made) else {
        tracing::warn!(width = d.Width, height = d.Height, "alias copies: no float texture for an R9G9B9E5 view");
        return None;
    };
    crate::host::name(&made, || format!("R9G9B9E5 as floats {}x{}x{} mips {}", d.Width, d.Height, d.DepthOrArraySize, d.MipLevels));
    // (The texture is used by lists from now on; it is made resident with its heap.)
    let _ = crate::host::mapped(&host.device);
    floats.push((placed.clone(), made.clone()));
    if floats.len() == 1 || floats.len().is_multiple_of(16) {
        tracing::info!(count = floats.len(), "alias copies: R9G9B9E5 views show float textures of ours (VICTORY_ALIAS_FLOAT=1)");
    }
    Some(made)
}

/// Decodes texel `(x, y)` of one level of one layer, R9G9B9E5 bits in a
/// uint, into floats.
const FLOAT_SOURCE: &str = r#"
#define RS "DescriptorTable(SRV(t0), UAV(u0)), RootConstants(num32BitConstants=2, b0)"
Texture2DArray<uint> written : register(t0);
RWTexture2DArray<float4> light : register(u0);
cbuffer Part : register(b0) { uint width; uint height; };
[RootSignature(RS)]
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    uint v = written.Load(int4(id.x, id.y, 0, 0));
    float scale = exp2(float(int(v >> 27) - 24));
    float3 rgb = float3(v & 511u, (v >> 9) & 511u, (v >> 18) & 511u) * scale;
    light[uint3(id.xy, 0)] = float4(rgb, 1.0);
}
"#;

struct FloatPass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for FloatPass {}
// SAFETY: as above.
unsafe impl Sync for FloatPass {}

fn float_pass() -> Option<&'static FloatPass> {
    static PASS: OnceLock<Option<FloatPass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let host = crate::host::host()?;
        let code = crate::host::compile(FLOAT_SOURCE, windows::core::s!("main"), windows::core::s!("cs_5_1")).ok()?;
        // SAFETY: the code lives through the calls and holds the root signature.
        let made = unsafe {
            (|| -> windows::core::Result<FloatPass> {
                let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code)?;
                let pso: ID3D12PipelineState = host.device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })?;
                Ok(FloatPass { root, pso })
            })()
        };
        made.inspect_err(|e| tracing::warn!(error = %e, "alias copies: no shader to decode R9G9B9E5")).ok()
    })
    .as_ref()
}

/// Records into `list` the decoding of every level and layer of `from` (in a
/// state shaders other than pixel shaders read) into `float`. False if the
/// pass could not be made: nothing is recorded.
pub(crate) fn record_float(list: &crate::host::HostList, from: &ID3D12Resource, float: &ID3D12Resource) -> bool {
    let (Some(host), Some(pass), Some(views)) = (crate::host::host(), float_pass(), pass()) else {
        return false;
    };
    // SAFETY: a live texture.
    let d = unsafe { from.GetDesc() };
    let (mips, layers) = (u32::from(d.MipLevels).max(1), u32::from(d.DepthOrArraySize).max(1));
    let shown = D3D12_RESOURCE_STATE_ALL_SHADER_RESOURCE;
    let unordered = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
    // SAFETY: an open list; our own heap and pipeline; live resources.
    unsafe {
        let l = &list.list;
        l.ResourceBarrier(&[crate::host::transition(float, shown, unordered)]);
        l.SetDescriptorHeaps(&[Some(views.views.clone())]);
        l.SetComputeRootSignature(&pass.root);
        l.SetPipelineState(&pass.pso);
        for slice in 0..layers {
            for mip in 0..mips {
                // Two slots side by side: the view of the written level, the
                // float level.
                let slot = views.next.fetch_add(2, Ordering::Relaxed) % (VIEWS - 1);
                let at = |k: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: views.cpu + ((slot + k) * views.step) as usize };
                host.device.CreateShaderResourceView(
                    from,
                    Some(&D3D12_SHADER_RESOURCE_VIEW_DESC {
                        Format: d.Format,
                        ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2DARRAY,
                        Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                        Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                            Texture2DArray: D3D12_TEX2D_ARRAY_SRV {
                                MostDetailedMip: mip,
                                MipLevels: 1,
                                FirstArraySlice: slice,
                                ArraySize: 1,
                                ..Default::default()
                            },
                        },
                    }),
                    at(0),
                );
                host.device.CreateUnorderedAccessView(
                    float,
                    None,
                    Some(&D3D12_UNORDERED_ACCESS_VIEW_DESC {
                        Format: float_format(),
                        ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2DARRAY,
                        Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                            Texture2DArray: D3D12_TEX2D_ARRAY_UAV { MipSlice: mip, FirstArraySlice: slice, ArraySize: 1, PlaneSlice: 0 },
                        },
                    }),
                    at(1),
                );
                l.SetComputeRootDescriptorTable(0, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: views.gpu + u64::from(slot * views.step) });
                let (w, h) = (((d.Width >> mip) as u32).max(1), (d.Height >> mip).max(1));
                let size = [w, h];
                l.SetComputeRoot32BitConstants(1, 2, size.as_ptr().cast(), 0);
                l.Dispatch(w.div_ceil(8), h.div_ceil(8), 1);
            }
        }
        l.ResourceBarrier(&[crate::host::transition(float, unordered, shown)]);
    }
    list.keep(&views.views);
    list.keep(float);
    TAKEN.set(true);
    true
}

#[cfg(test)]
mod float_tests {
    #[test]
    fn the_decoder_compiles() {
        crate::host::compile(super::FLOAT_SOURCE, windows::core::s!("main"), windows::core::s!("cs_5_1")).expect("compiles");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_two_dimensional_r32_uint_textures_fit() {
        let d = |dim, format, count| D3D12_RESOURCE_DESC {
            Dimension: dim,
            Format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT(format),
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: count, Quality: 0 },
            ..Default::default()
        };
        assert!(fits(&d(D3D12_RESOURCE_DIMENSION_TEXTURE2D, 42, 1)));
        assert!(!fits(&d(D3D12_RESOURCE_DIMENSION_TEXTURE3D, 42, 1)));
        assert!(!fits(&d(D3D12_RESOURCE_DIMENSION_TEXTURE2D, 41, 1)));
        assert!(!fits(&d(D3D12_RESOURCE_DIMENSION_TEXTURE2D, 42, 4)));
    }

    #[test]
    fn the_shader_compiles() {
        crate::host::compile(SOURCE, windows::core::s!("main"), windows::core::s!("cs_5_1")).expect("compiles");
    }
}
