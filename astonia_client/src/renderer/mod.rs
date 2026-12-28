//! Modern Rust wgpu + WGSL Multi-Pass HDR Shader Renderer for Astonia 3
//!
//! Features:
//!   - True 32-bit RGBA8888 batched rendering -> Rgba16Float HDR target
//!   - Up to 64 real-time colored 2D dynamic point lights (torches, fireballs, lightning, shields)
//!   - Rich moonlit shadow color-preservation curve (no muddy/grayscale dark tiles)
//!   - Animated water ripples, underwater caustics, and pulsing lava glow
//!   - Soft elliptical contact shadows under characters & items
//!   - GPU additive particle system (fireflies, dungeon dust, embers, spell bursts)
//!   - Floating-point sub-pixel camera panning + hardware camera zoom
//!   - Live WGSL shader hot-reload (Ctrl+R)
//!   - Interactive clickable/draggable F12 Remaster & Shader panel + XP/hr & Gold/hr tracker

use std::path::Path;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};

use crate::atlas::{AtlasRegion, SpriteAtlas};
use crate::font::{
    self, DD_BIG, DD_CENTER, DD_FRAME, DD_RIGHT, DD_SHADE, DD_SMALL, DDT, TTF_ATLAS_H, TTF_ATLAS_W,
    TTF_CELL_H, TTF_CELL_W, TTF_COLS, TtfGlyphInfo,
};
use crate::particles::{GpuParticle, GpuParticleSpawner, MAX_GPU_PARTICLES, ParticleSimUniforms};
use crate::upscale::{self, HdApix, PngDiskCache};

const MAX_POINT_LIGHTS: usize = 64;
const MAX_DISTORTIONS: usize = 12;
const RT_GRID_W: u32 = crate::net::server_map::MAPDX as u32;
const RT_GRID_H: u32 = crate::net::server_map::MAPDY as u32;
const RT_GI_W: u32 = 146;
const RT_GI_H: u32 = 146;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PointLightGpu {
    pos_radius: [f32; 4], // xy = px in HDR target, z = radius px, w = intensity
    color_pad: [f32; 4],  // rgb = tint, w = pad
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SceneUniforms {
    screen_size: [f32; 2],
    time_sec: f32,
    light_count: u32,
    ambient_tint: [f32; 4], // rgb = night tint, w = point_light_strength
    extra: [f32; 4],        // x = bloom_emissive, y = water_fx, z = rt_gi_strength, w = frame_idx
    vp_rect: [f32; 4],      // dst_x, dst_y, dst_w, dst_h
    cam_iso: [f32; 4],      // log_w, log_h, world_x_offset + cam_sub_x, cam_sub_y
    cam_zoom: [f32; 4],     // zoom, pivot_x, pivot_y, 0.0
    map_origin: [f32; 4],   // mapoffx+mapaddx, mapoffy+mapaddy, rt_grid_w, rt_grid_h
    rt_reproj: [f32; 4],    // tile_dx, tile_dy, rt_ao_strength, rt_shadow_strength
    env_sun: [f32; 4],      // sun_dir_x, sun_dir_y, sun_strength, is_indoor
    sun_color: [f32; 4],    // rgb = directional sun/moon tint, w = hour (0..24)
    fx_ctrl: [f32; 4],      // normal_strength, fog_strength, gpu_upscale_str, debug_view_mode
    world_cam: [f32; 4],    // cam_world_x, cam_world_y, shake_px_x, shake_px_y
    lights: [PointLightGpu; MAX_POINT_LIGHTS],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct DistortionZoneGpu {
    pos_rad_prog: [f32; 4], // xy = uv, z = radius uv-x, w = progress 0..1
    str_kind: [f32; 4],     // x = strength, y = kind (0=shockwave, 1=heat), z = aspect, w = pad
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct WorldPostParams {
    texel_time: [f32; 4], // texel_x, texel_y, time_sec, dist_count
    dof_cfg: [f32; 4],    // dof_strength, focal_y, focal_band, debug_mode
    status_fx: [f32; 4],  // low_hp_pulse, freeze_frost, tod_warmth, tod_night
    vp_rect: [f32; 4],    // dst_x, dst_y, dst_w, dst_h
    cam_iso: [f32; 4],    // log_w, log_h, world_x_offset + cam_sub_x, cam_sub_y
    cam_zoom: [f32; 4],   // zoom, pivot_x, pivot_y, is_indoor
    map_origin: [f32; 4], // map_ox, map_oy, rt_grid_w, rt_grid_h
    distortions: [DistortionZoneGpu; MAX_DISTORTIONS],
}

#[derive(Copy, Clone)]
struct ActiveShockwave {
    wx: f32,
    wy: f32,
    radius_logical: f32,
    start_sec: f32,
    duration: f32,
    strength: f32,
}

#[derive(Copy, Clone)]
struct MinimapDot {
    gx: i32,
    gy: i32,
    kind: u8, // 0=player, 1=friendly/npc, 2=hostile, 3=item/loot, 4=portal
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct QuadVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    params: [f32; 4], // x=emissive, y=mode, z=highlight_kind, w=is_world
}

impl QuadVertex {
    const ATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Float32x2,
        2 => Float32x4,
        3 => Float32x4,
    ];

    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<QuadVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PostParams {
    texel_size: [f32; 2],
    direction: [f32; 2],
    bloom_intensity: f32,
    cas_sharpness: f32,
    vignette_strength: f32,
    bloom_threshold: f32,
    extra_flags: [f32; 4], // x = kawase_offset, y = debug_mode, z = hdr_mode, w = time_sec
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum BlendKind {
    Alpha,
    Opaque,
    Additive,
    Refract,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Mesh3DDrawGpu {
    foot_ppm: [f32; 4],
    yaw_depth_joint: [f32; 4],
    base_tint: [f32; 4],
    emissive_sink: [f32; 4],
    pbr_flags: [f32; 4],
}

#[derive(Copy, Clone, Debug)]
pub(crate) struct HitFlashState {
    pub last_hp: u8,
    pub flash_start: f32,
    pub last_seen: f32,
}

/// Update per-entity 3D combat hit-flash state and return quadratic flash intensity `0.0..=1.0`.
pub(crate) fn update_entity_hit_flash(
    map: &mut std::collections::HashMap<u32, HitFlashState>,
    entity_id: u32,
    health: u8,
    is_corpse: bool,
    now_sec: f32,
) -> f32 {
    const FLASH_DUR_SEC: f32 = 0.16;
    if is_corpse || entity_id == 0 {
        return 0.0;
    }
    let st = map.entry(entity_id).or_insert(HitFlashState {
        last_hp: health,
        flash_start: -10.0,
        last_seen: now_sec,
    });
    if health < st.last_hp && st.last_hp > 0 {
        st.flash_start = now_sec;
    }
    st.last_hp = health;
    st.last_seen = now_sec;
    let elapsed = now_sec - st.flash_start;
    if (0.0..FLASH_DUR_SEC).contains(&elapsed) {
        let u = 1.0 - elapsed / FLASH_DUR_SEC;
        u * u
    } else {
        0.0
    }
}

struct Mesh3DCall {
    model_slot: usize,
    first_draw_idx: u32,
    scissor: [u32; 4],
}

struct GpuModel3D {
    asset: crate::model3d::Model3DAsset,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    textures: Vec<GpuTex>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum TexKey {
    White,
    Atlas(usize),
    Sprite(usize),
    CharSheet(usize),
    Mesh3D(usize),
    TtfFont(usize),
    LoginFont(usize),
    LoginBg,
    LoginBanner,
    UiActionBar,
    UiLoginPanel,
    UiCrestAstonia,
    UiRadarFrame,
    UiTopStrip,
    UiChatFrame,
    UiButtonCrimson,
    UiButtonIron,
    UiMoveTarget,
    UiBarFrame,
    UiDrawerPanel,
    UiGlobeFrame,
    UiClassWarrior,
    UiClassWarriorFemale,
    UiClassMage,
    UiClassMageFemale,
    UiClassSeyan,
    UiWarningCrest,
    UiCardBezel,
    UiSlotWell,
    UiPortraitFrame,
    UiTeleportMap,
    SpellIcon(usize),
    BuffIcon(usize),
    HudIcon(usize),
    FkeyIcon(usize),
    Minimap,
}

pub(crate) const BUFF_ICON_POTION: usize = 0;
pub(crate) const BUFF_ICON_RAGE: usize = 1;
pub(crate) const BUFF_ICON_BURN: usize = 2;
pub(crate) const BUFF_ICON_POISON: usize = 3;

pub(crate) const HUD_ICON_QUEST_SEAL: usize = 0;
pub(crate) const HUD_ICON_COMPANION: usize = 1;
pub(crate) const HUD_ICON_GOLD_COIN: usize = 2;
pub(crate) const HUD_ICON_COMPASS: usize = 3;

struct DrawBatch {
    tex_key: TexKey,
    blend: BlendKind,
    scissor: [u32; 4],
    start_vert: u32,
    vert_count: u32,
}

struct GpuTex {
    tex: wgpu::Texture,
    _view: wgpu::TextureView,
    bg_linear: wgpu::BindGroup,
    bg_nearest: wgpu::BindGroup,
}

struct SpriteSlot {
    atlas: Option<AtlasRegion>,
    tex: Option<GpuTex>,
    sprite_id: i32,
    built_hd: i32,
    is_hd_square: bool,
    used_hd_png: bool,
}

impl Default for SpriteSlot {
    fn default() -> Self {
        Self {
            atlas: None,
            tex: None,
            sprite_id: -1,
            built_hd: -1,
            is_hd_square: false,
            used_hd_png: false,
        }
    }
}

struct TtfSlot {
    tex: Option<GpuTex>,
    raster_px: i32,
    logical_h: f32,
    cap_top_logical: f32,
    cap_h_logical: f32,
    glyphs: [TtfGlyphInfo; 128],
}

impl Default for TtfSlot {
    fn default() -> Self {
        Self {
            tex: None,
            raster_px: 24,
            logical_h: 10.5,
            cap_top_logical: 2.1,
            cap_h_logical: 7.1,
            glyphs: [TtfGlyphInfo::default(); 128],
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Default)]
enum PopupKind {
    #[default]
    Banner,
    Damage,
    Heal,
    Gold,
    Exp,
}

#[derive(Clone, Default)]
struct Popup {
    active: bool,
    kind: PopupKind,
    text: String,
    r: u8,
    g: u8,
    b: u8,
    x: f32,
    y: f32,
    start_ms: u32,
    dur_ms: u32,
}

#[derive(Clone, Debug)]
struct SpeechBubble {
    speaker: String,
    text: String,
    start_ms: u32,
    dur_ms: u32,
}

struct OffscreenTargets {
    width: u32,
    height: u32,
    mip_sizes: [(u32, u32); 4],
    hdr_tex: wgpu::Texture,
    hdr_view: wgpu::TextureView,
    _hdr_depth_tex: wgpu::Texture,
    hdr_depth_view: wgpu::TextureView,
    world_snap_tex: wgpu::Texture,
    world_snap_view: wgpu::TextureView,
    _bloom_tex: [wgpu::Texture; 4],
    bloom_view: [wgpu::TextureView; 4],
    _frosted_tex: wgpu::Texture,
    frosted_view: wgpu::TextureView,
    bg_extract: wgpu::BindGroup,
    bg_down: [wgpu::BindGroup; 3],
    bg_up: [wgpu::BindGroup; 3],
    bg_frost: wgpu::BindGroup,
    bg_world_post_a: wgpu::BindGroup,
    bg_world_post_b: wgpu::BindGroup,
    bg_composite: wgpu::BindGroup,
    u_extract: wgpu::Buffer,
    u_down: [wgpu::Buffer; 3],
    u_up: [wgpu::Buffer; 3],
    u_frost: wgpu::Buffer,
    u_world_post: wgpu::Buffer,
    u_composite: wgpu::Buffer,
}

struct Pipelines {
    cs_particles: wgpu::ComputePipeline,
    gpu_particles: wgpu::RenderPipeline,
    rt_gi: wgpu::RenderPipeline,
    alpha: wgpu::RenderPipeline,
    opaque: wgpu::RenderPipeline,
    additive: wgpu::RenderPipeline,
    world_alpha: wgpu::RenderPipeline,
    world_opaque: wgpu::RenderPipeline,
    world_additive: wgpu::RenderPipeline,
    mesh3d: wgpu::RenderPipeline,
    water_reflect: wgpu::RenderPipeline,
    volumetric_fog: wgpu::RenderPipeline,
    world_post: wgpu::RenderPipeline,
    bloom_extract: wgpu::RenderPipeline,
    kawase_down: wgpu::RenderPipeline,
    kawase_up: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
}

/// Interactive F12 tuning parameters (controlled by hotkeys & tabbed mouse sliders)
pub struct RenderTuning {
    pub bloom_intensity: f32, // 0.0..1.0 (default 0.28)
    pub cas_sharpness: f32,   // 0.0..1.0 (default 0.48)
    pub light_strength: f32,  // 0.0..2.0 (default 1.0)
    pub night_tint: f32,      // 0.0..1.0 (default 0.65 -> rich moonlit indigo)
    pub water_fx: bool,
    pub water_reflections: bool,
    pub particles_enabled: bool,
    pub shadows_enabled: bool,
    pub rtgi_enabled: bool, // 2.5D GPU Ray-Traced Shadows + Multi-Bounce Path-Traced GI
    pub sun_shadows: bool,  // 24h rotating directional sun & moon shadows + grading
    pub normal_strength: f32, // 0.0..1.0 (2.5D Sobel auto-normal maps & specular)
    pub fog_strength: f32,  // 0.0..1.0 (Volumetric ground fog & light shafts)
    pub dof_strength: f32,  // 0.0..1.0 (Tilt-Shift HD-2D Depth-of-Field diorama blur)
    pub weather_mode: u32,  // 0=Clear, 1=Rain, 2=Snow, 3=Volcanic Ash
    pub weather_intensity: f32, // 0.0..1.0
    pub distortion_fx: bool, // Shockwave refraction, heat haze & camera shake
    pub gpu_upscale: f32,   // 0.0..1.0 (WGSL real-time edge-aware sprite upscaler)
    pub show_minimap: bool, // Live GPU corner minimap / radar
    pub native_unit_bars: bool, // Crisp native-res world HP/Shield/Mana/Cast bars
    pub frosted_ui: bool,   // Frosted-glass backdrop blur on F12 panel & minimap
    pub hdr_output: bool,   // True HDR10 / scRGB swapchain output (when supported)
    pub photo_mode: bool,   // Hide HUD & boost Tilt-Shift DoF for screenshots
    pub debug_view: u32,    // 0=Normal, 1=RT-GI, 2=RT-AO, 3=Occluders, 4=Normals, 5=Bloom
    pub audio_occlusion: bool, // 3D ray-traced audio wall occlusion via t_rt_grid
    pub f12_tab: usize,     // 0=Lighting & RT, 1=VFX & Post, 2=UI & Debug, 3=World Rates
    // Server world rates synced via /rates set <key> <val>
    pub rate_exp: u32,            // 1..=1000 (default 1 = vanilla)
    pub rate_gold: u32,           // 1..=1000 (default 1 = vanilla)
    pub rate_military: u32,       // 1..=1000 (default 1 = vanilla)
    pub rate_speed: u32,          // 0..=1000 (default 0 = vanilla)
    pub rate_skill_max: u32,      // 100..=1000 (default 500 = cheat QoL default kept)
    pub rate_auto_vip: bool,      // default true (cheat QoL default kept)
    pub rate_no_fog_of_war: bool, // default true (QoL: full courtyard visibility)
}

impl Default for RenderTuning {
    fn default() -> Self {
        Self {
            bloom_intensity: 0.28,
            cas_sharpness: 0.48,
            light_strength: 1.0,
            night_tint: 0.65,
            water_fx: true,
            water_reflections: true,
            particles_enabled: true,
            shadows_enabled: true,
            rtgi_enabled: true,
            sun_shadows: true,
            normal_strength: 0.62,
            fog_strength: 0.38,
            dof_strength: 0.48,
            weather_mode: 0,
            weather_intensity: 0.75,
            distortion_fx: true,
            gpu_upscale: 0.0,
            show_minimap: true,
            native_unit_bars: true,
            frosted_ui: true,
            hdr_output: false,
            photo_mode: false,
            debug_view: 0,
            audio_occlusion: true,
            f12_tab: 0,
            rate_exp: 1,
            rate_gold: 1,
            rate_military: 1,
            rate_speed: 0,
            rate_skill_max: 500,
            rate_auto_vip: true,
            rate_no_fog_of_war: true,
        }
    }
}

#[derive(Clone, Debug)]
pub struct WorldUnitPlate {
    pub lx: f32,
    pub ly: f32,
    pub name: String,
    pub level: i32,
    pub pk_sign: String,
    pub clan: u8,
    pub is_self: bool,
    pub is_friendly: bool,
    pub is_companion: bool,
    pub is_hovered: bool,
    pub is_locked: bool,
    pub hp_pct: f32,
    pub shield_pct: f32,
    pub mana_pct: f32,
    pub cast_pct: f32,
    pub highlight_all: bool,
}

#[derive(Clone, Debug)]
struct WorldLabel {
    lx: f32,
    ly: f32,
    text: String,
    kind: i32, // 1=Loot(Gold), 2=Enemy(Crimson), 3=NPC/Ally(Cyan), 4=Use(Emerald), 5=TargetLock(Gold pulsing)
}

#[derive(Clone, Debug, Default)]
struct TargetFrameState {
    active: bool,
    name: String,
    level: i32,
    hp_pct: f32,
    shield_pct: f32,
    kind: i32,
    locked: bool,
}

#[derive(Clone, Debug)]
pub struct HotkeySlotInfo {
    pub key_label: String,
    pub name: String,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct SpellBarSlot {
    pub opcode: u8,
    pub key_hint: String,
    pub short_name: String,
    pub name: String,
    pub school: String,
    pub mana_cost: i32,
    pub desc: String,
    pub icon_idx: usize,
    pub tooltip: String,
    pub can_afford: bool,
    pub active: bool,
    pub accent: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct PlayerCastState {
    pub spell_name: String,
    pub icon_idx: Option<usize>,
    pub progress: f32,
    pub remaining_sec: f32,
    pub accent: [f32; 4],
}

#[derive(Clone, Debug, Default)]
struct ModernHudState {
    hp: i32,
    max_hp: i32,
    mana: i32,
    max_mana: i32,
    shield: i32,
    max_shield: i32,
    endurance: i32,
    max_endurance: i32,
    rage: i32,
    level: i32,
    exp_pct: f32,
    rank_name: String,
    gold: i32,
    _mirror: i32,
    clock_text: String,
    pspeed: i32,
    bless_pct: f32,
    bless_sec: i32,
    freeze_pct: f32,
    freeze_sec: i32,
    potion_pct: f32,
    potion_sec: i32,
    burn_pct: f32,
    burn_sec: i32,
    poison_pct: f32,
    poison_sec: i32,
    con_cnt: i32,
    _con_name: String,
    cmdline: String,
    fkey_items: [i32; 4],
    fkey_sprites: [i32; 4],
    hotkey_title: String,
    hotkey_slots: Vec<HotkeySlotInfo>,
}

pub struct WgpuRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    sdr_format: wgpu::TextureFormat,
    hdr_format_opt: Option<wgpu::TextureFormat>,
    pub backend_name: String,
    pub adapter_name: String,

    tex_bgl: wgpu::BindGroupLayout,
    scene_bgl: wgpu::BindGroupLayout,
    rt_gi_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    world_post_bgl: wgpu::BindGroupLayout,
    comp_bgl: wgpu::BindGroupLayout,
    part_cs_bgl: wgpu::BindGroupLayout,
    part_draw_bgl: wgpu::BindGroupLayout,
    mesh3d_bgl: wgpu::BindGroupLayout,

    sampler_linear: wgpu::Sampler,
    sampler_nearest: wgpu::Sampler,

    pipes: Pipelines,
    white_tex: GpuTex,
    minimap_tex: GpuTex,
    minimap_rgba: Vec<u8>,
    minimap_dirty: bool,
    targets: OffscreenTargets,

    u_scene: wgpu::Buffer,
    bg_scene_a: wgpu::BindGroup,
    bg_scene_b: wgpu::BindGroup,
    bg_water_a: wgpu::BindGroup,
    bg_water_b: wgpu::BindGroup,

    // GPU Compute Particles & Roof-Aware Weather resources
    part_buf: wgpu::Buffer,
    u_part_sim: wgpu::Buffer,
    bg_part_cs: wgpu::BindGroup,
    bg_part_draw: wgpu::BindGroup,
    particles: GpuParticleSpawner,
    last_particle_time: Instant,

    // 2.5D GPU Ray-Tracing / Path-Traced Multi-Bounce GI resources
    rt_grid_tex: wgpu::Texture,
    rt_grid_view: wgpu::TextureView,
    _rt_gi_a_tex: wgpu::Texture,
    rt_gi_a_view: wgpu::TextureView,
    _rt_gi_b_tex: wgpu::Texture,
    rt_gi_b_view: wgpu::TextureView,
    bg_rt_gi_from_a: wgpu::BindGroup,
    bg_rt_gi_from_b: wgpu::BindGroup,
    rt_grid_base: Vec<u8>,
    rt_grid_cpu: Vec<u8>,
    rt_dynamic_stamps: Vec<(usize, u8, u8, u8)>,
    rt_dynamic_stamps_prev: Vec<(usize, u8, u8, u8)>,
    rt_grid_dirty: bool,
    rt_ping: usize,
    rt_frame_idx: u32,
    rt_map_ox: f32,
    rt_map_oy: f32,
    rt_prev_origin_x: i32,
    rt_prev_origin_y: i32,
    rt_origin_init: bool,
    rt_tile_dx: f32,
    rt_tile_dy: f32,

    vbuf: wgpu::Buffer,
    vbuf_cap: usize,
    water_vbuf: wgpu::Buffer,
    water_vbuf_cap: usize,

    atlas: SpriteAtlas,
    sprites: Vec<SpriteSlot>,
    png_cache: PngDiskCache,
    char_sheets: crate::char_sheet::CharSheetCache,
    char_sheet_tex: Vec<GpuTex>,
    models3d_scanned: bool,
    model3d_paths: std::collections::HashMap<i32, std::path::PathBuf>,
    models3d: std::collections::HashMap<i32, Option<usize>>,
    item_models3d: std::collections::HashMap<u8, Option<usize>>,
    gpu_models3d: Vec<GpuModel3D>,
    model3d_loader: crate::model3d::Model3DAsyncLoader,
    entity_anim: crate::model3d::EntityAnimTracker,
    entity_hit_flash: std::collections::HashMap<u32, HitFlashState>,
    mesh3d_draw_buf: wgpu::Buffer,
    mesh3d_draw_cap: usize,
    mesh3d_joint_buf: wgpu::Buffer,
    mesh3d_joint_cap: usize,
    bg_mesh3d: wgpu::BindGroup,
    mesh3d_draws: Vec<Mesh3DDrawGpu>,
    mesh3d_joints: Vec<crate::model3d::Mat4>,
    mesh3d_calls: Vec<Mesh3DCall>,
    mesh3d_char_count: u32,
    ttf_fonts: [TtfSlot; 4],
    login_fonts: [TtfSlot; 2],
    login_bg: Option<GpuTex>,
    login_banner: Option<GpuTex>,
    ui_action_bar: Option<GpuTex>,
    ui_login_panel: Option<GpuTex>,
    ui_crest_astonia: Option<GpuTex>,
    ui_radar_frame: Option<GpuTex>,
    ui_top_strip: Option<GpuTex>,
    ui_chat_frame: Option<GpuTex>,
    ui_button_crimson: Option<GpuTex>,
    ui_button_iron: Option<GpuTex>,
    ui_move_target: Option<GpuTex>,
    ui_bar_frame: Option<GpuTex>,
    ui_drawer_panel: Option<GpuTex>,
    ui_globe_frame: Option<GpuTex>,
    ui_class_warrior: Option<GpuTex>,
    ui_class_warrior_female: Option<GpuTex>,
    ui_class_mage: Option<GpuTex>,
    ui_class_mage_female: Option<GpuTex>,
    ui_class_seyan: Option<GpuTex>,
    ui_warning_crest: Option<GpuTex>,
    ui_card_bezel: Option<GpuTex>,
    ui_slot_well: Option<GpuTex>,
    ui_portrait_frame: Option<GpuTex>,
    ui_teleport_map: Option<GpuTex>,
    spell_icons: [Option<GpuTex>; 9],
    buff_icons: [Option<GpuTex>; 4],
    hud_icons: [Option<GpuTex>; 4],
    fkey_tex: [(i32, Option<GpuTex>); 4],
    ttf_fonts_ready: bool,
    login_assets_ready: bool,

    // Viewport, camera zoom & floating-point sub-pixel panning
    dst_x: i32,
    dst_y: i32,
    dst_w: i32,
    dst_h: i32,
    log_w: i32,
    log_h: i32,
    in_world_pass: bool,
    world_x_offset: i32,
    world_y_offset: i32,
    cam_sub_x: f32,
    cam_sub_y: f32,
    cam_world_x: f32,
    cam_world_y: f32,
    world_batch_end: usize,
    photo_overlay_batch_start: usize,

    // Dynamic world lights, environment, status, highlights, shockwaves & shake
    frame_lights: Vec<PointLightGpu>,
    is_indoor: bool,
    is_night: bool,
    env_hour: i32,
    player_hp_pct: f32,
    player_frozen: bool,
    next_highlight_kind: i32,
    next_sprite_sub_x: f32,
    next_sprite_sub_y: f32,
    next_ui_icon_box: Option<(f32, f32, f32)>,
    pending_shot: Option<String>,
    shockwaves: Vec<ActiveShockwave>,
    frame_heat_zones: Vec<(f32, f32, f32, f32)>, // (uv_x, uv_y, rad_uv, strength)
    shake_mag: f32,
    minimap_dots: Vec<MinimapDot>,

    // Per-frame batch buffers (world+HUD and water reflections)
    verts: Vec<QuadVertex>,
    batches: Vec<DrawBatch>,
    water_verts: Vec<QuadVertex>,
    water_batches: Vec<DrawBatch>,
    last_batch_count: usize,

    // Timing, popups, FPS & RPG session telemetry
    start_time: Instant,
    popups: Vec<Popup>,
    cur_fps: f32,
    fps_frames: u32,
    fps_last_ms: u32,

    // Interactive F12 panel tuning & drag state
    pub tuning: RenderTuning,
    dragging_slider: Option<usize>,
    panel_mouse_captured: bool,
    rebind_action: Option<usize>,
    hover_mx: f32,
    hover_my: f32,

    // World labels (Alt highlight / Tab lock), Top-Center Target Frame & Modern ARPG HUD
    world_labels: Vec<WorldLabel>,
    world_unit_plates: Vec<WorldUnitPlate>,
    speech_bubbles: Vec<SpeechBubble>,
    target_frame: TargetFrameState,
    hud_state: ModernHudState,
    hud_chat_lines: Vec<(String, [f32; 4])>,
    hud_last_chat_sig: u64,
    hud_last_chat_time: Instant,
    hud_pending_action: i32,
    hud_mouse_captured: bool,
    in_game_frame: bool,
    bag_sort_rect: Option<[f32; 4]>,
    bag_loot_rect: Option<[f32; 4]>,
    shop_sell_junk_rect: Option<[f32; 4]>,
    shop_buyback_rect: Option<[f32; 4]>,
    auto_loot_mode: u8,
    is_admin: bool,
    actions_tab: usize,
    pending_slash_cmd: Option<(String, bool)>,
    spell_bar: Vec<SpellBarSlot>,
    player_cast: Option<PlayerCastState>,
    pending_spell_cast: Option<(u8, bool)>,
    armed_spell: Option<u8>,
    citem_batch_start: Option<usize>,
    citem_batch_range: Option<(usize, usize)>,
    zone_map_open: bool,
    player_coords: (i32, i32),
    quest_tracker_collapsed: bool,
    active_quests: Vec<(String, String)>,
    info_card: Option<ui::cards::InfoCard>,
    companion: ui::companion::CompanionUiState,
    disconnect_overlay: Option<(bool, String)>,
}

/// Detect animated water/lava sprites by verified Astonia 3 tileset IDs (from ice.pre / final_lava.pre / sprite.c)
#[inline]
fn classify_env_sprite(sprite_id: i32, underwater: bool) -> f32 {
    if underwater {
        return 4.0;
    }
    // Verified Astonia 3 water ground tiles: wasser_uferseite, wasser_normal, wasser_tief
    if (21720..=21728).contains(&sprite_id)
        || (21730..=21738).contains(&sprite_id)
        || (21740..=21748).contains(&sprite_id)
    {
        return 3.0;
    }
    // Verified Astonia 3 molten lava ground tiles (sprite.c / final_lava.pre / light.c)
    if (14353..=14368).contains(&sprite_id) || (12163..=12166).contains(&sprite_id) {
        return 5.0;
    }
    0.0
}

mod init;
mod scene;
pub(crate) mod ui;

#[cfg(test)]
mod tests;
