//! GPU side: pipelines, targets and the frame graph. Works with or without a window.
use super::atlas::{Atlas, SIZE, Spr};
use bytemuck::{Pod, Zeroable};
use glam::Vec2;
use wgpu::{
    Adapter, BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource, BlendComponent, BlendFactor,
    BlendOperation, BlendState, Buffer, BufferDescriptor, BufferUsages, Color, ColorTargetState, ColorWrites,
    CommandEncoder, Device, DeviceDescriptor, Extent3d, FilterMode, FragmentState, LoadOp, MapMode,
    Operations, PollType, PrimitiveState, PrimitiveTopology, Queue, RenderPass, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, Sampler, SamplerDescriptor, ShaderModule,
    ShaderModuleDescriptor, ShaderSource, StoreOp, TexelCopyBufferInfo, TexelCopyBufferLayout, Texture,
    TextureDescriptor, TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
    VertexAttribute, VertexBufferLayout, VertexState, VertexStepMode, vertex_attr_array,
};

pub const MAX_RINGS: usize = 16;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Globals {
    pub cam: [f32; 2],
    pub res: [f32; 2],
    pub win: [f32; 2],
    pub sub: [f32; 2],
    pub light_at: [f32; 2],
    pub light_n: [f32; 2],
    pub time: f32,
    pub zoom: f32,
    pub day: f32,
    pub dusk: f32,
    pub hue: [f32; 4],
    pub hush: f32,
    pub hurt: f32,
    pub fade: f32,
    pub climate: f32,
    pub surface: f32,
    pub clock: f32,
    pub ring_n: f32,
    pub flash: f32,
    pub cave: [f32; 4],
    /// Rain 0..1, wind -1..1, fog 0..1, storm 0 or 1.
    pub weather: [f32; 4],
    /// Lightning: screen x as a fraction, seed, strength; then the wind's drift (wind x seconds).
    pub bolt: [f32; 4],
    /// Climate west and east of the camera, world pixel x of the border, blend half-width.
    pub clim: [f32; 4],
    pub rings: [[f32; 4]; MAX_RINGS],
    pub ring_c: [[f32; 4]; MAX_RINGS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Quad {
    rect: [f32; 4],
    uv: [f32; 4],
    color: [u8; 4],
    misc: [f32; 4],
    _pad: [f32; 3],
}

/// A list of sprites in draw order.
#[derive(Default)]
pub struct Batch(pub Vec<Quad>);

#[derive(Clone, Copy)]
pub struct Look {
    pub color: [u8; 4],
    pub rot: f32,
    pub flip: bool,
    pub glow: f32,
    pub white: f32,
}
impl Default for Look {
    fn default() -> Self {
        Look { color: [255; 4], rot: 0.0, flip: false, glow: 0.0, white: 0.0 }
    }
}
impl Look {
    pub fn tint(c: [u8; 3]) -> Self {
        Look { color: [c[0], c[1], c[2], 255], ..Default::default() }
    }
}

impl Batch {
    /// Sprite stretched over a rectangle given by its top-left corner.
    #[inline]
    pub fn rect(&mut self, s: Spr, x: f32, y: f32, w: f32, h: f32, l: Look) {
        self.0.push(Quad {
            rect: [x + w * 0.5, y + h * 0.5, w, h],
            uv: [
                f32::from(s.x),
                f32::from(s.y),
                if l.flip { -f32::from(s.w) } else { f32::from(s.w) },
                f32::from(s.h),
            ],
            color: l.color,
            misc: [l.rot, l.glow, 1.0, l.white],
            _pad: [0.0; 3],
        });
    }
    /// Sprite at native size centred on a point.
    pub fn at(&mut self, s: Spr, c: Vec2, l: Look) {
        let (w, h) = (f32::from(s.w), f32::from(s.h));
        self.rect(s, c.x - w * 0.5, c.y - h * 0.5, w, h, l);
    }
}

struct Targets {
    res: (u32, u32),
    albedo: TextureView,
    normal: TextureView,
    hdr: TextureView,
    bloom: Vec<TextureView>,
    composite_bg: BindGroup,
    down_bg: Vec<BindGroup>,
    final_bg: BindGroup,
}

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub format: TextureFormat,
    globals: Buffer,
    sprite_bg: [BindGroup; 3],
    gbuf: RenderPipeline,
    add: RenderPipeline,
    ui: RenderPipeline,
    composite: RenderPipeline,
    bright: RenderPipeline,
    down: RenderPipeline,
    last: RenderPipeline,
    samp: Sampler,
    light: (Texture, (u32, u32)),
    tiles: Texture,
    targets: Option<Targets>,
    inst: [(Buffer, usize); 3],
}

#[derive(Default)]
pub struct LightMap {
    pub w: u32,
    pub h: u32,
    /// rgba16f
    pub light: Vec<[u16; 4]>,
    pub tiles: Vec<[u8; 4]>,
}

const QUAD_ATTR: [VertexAttribute; 4] =
    vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Float32x4];
const HDR: TextureFormat = TextureFormat::Rgba16Float;
const ALBEDO: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const NORMAL: TextureFormat = TextureFormat::Rgba8Unorm;

fn tex(d: &Device, w: u32, h: u32, format: TextureFormat, usage: TextureUsages) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
fn view(t: &Texture) -> TextureView {
    t.create_view(&TextureViewDescriptor::default())
}
fn upload(q: &Queue, t: &Texture, w: u32, h: u32, bpp: u32, data: &[u8]) {
    q.write_texture(
        t.as_image_copy(),
        data,
        TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: None },
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}
fn group(d: &Device, p: &RenderPipeline, res: &[BindingResource], slots: &[u32]) -> BindGroup {
    let entries: Vec<BindGroupEntry> =
        res.iter().zip(slots).map(|(r, s)| BindGroupEntry { binding: *s, resource: r.clone() }).collect();
    d.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &p.get_bind_group_layout(0),
        entries: &entries,
    })
}

impl Gpu {
    pub fn new(adapter: &Adapter, format: TextureFormat, atlas: &Atlas) -> Self {
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default())).expect("GPU device");
        let common = include_str!("shaders/common.wgsl");
        let module = |src: &str| {
            device.create_shader_module(ShaderModuleDescriptor {
                label: None,
                source: ShaderSource::Wgsl(format!("{common}\n{src}").into()),
            })
        };
        let sprite = module(include_str!("shaders/sprite.wgsl"));
        let comp = module(concat!(
            include_str!("shaders/backdrop.wgsl"),
            "\n",
            include_str!("shaders/deep.wgsl"),
            "\n",
            include_str!("shaders/composite.wgsl")
        ));
        let post = module(include_str!("shaders/post.wgsl"));
        let quads = [Some(VertexBufferLayout {
            array_stride: size_of::<Quad>() as u64,
            step_mode: VertexStepMode::Instance,
            attributes: &QUAD_ATTR,
        })];
        let pipe = |m: &ShaderModule,
                    vs: &str,
                    fs: &str,
                    strip: bool,
                    targets: &[(TextureFormat, Option<BlendState>)]| {
            let targets: Vec<_> = targets
                .iter()
                .map(|(f, b)| Some(ColorTargetState { format: *f, blend: *b, write_mask: ColorWrites::ALL }))
                .collect();
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs),
                layout: None,
                vertex: VertexState {
                    module: m,
                    entry_point: Some(vs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: if strip { &quads } else { &[] },
                },
                primitive: PrimitiveState {
                    topology: if strip {
                        PrimitiveTopology::TriangleStrip
                    } else {
                        PrimitiveTopology::TriangleList
                    },
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(FragmentState {
                    module: m,
                    entry_point: Some(fs),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let one = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        let gbuf = pipe(&sprite, "vs_world", "fs_gbuf", true, &[(ALBEDO, None), (NORMAL, None)]);
        let add =
            pipe(&sprite, "vs_world", "fs_add", true, &[(HDR, Some(BlendState { color: one, alpha: one }))]);
        let ui = pipe(&sprite, "vs_ui", "fs_ui", true, &[(format, Some(BlendState::ALPHA_BLENDING))]);
        let composite = pipe(&comp, "vs", "fs", false, &[(HDR, None)]);
        let bright = pipe(&post, "vs", "fs_bright", false, &[(HDR, None)]);
        let down = pipe(&post, "vs", "fs_down", false, &[(HDR, None)]);
        let last = pipe(&post, "vs", "fs_final", false, &[(format, None)]);

        let globals = device.create_buffer(&BufferDescriptor {
            label: None,
            size: size_of::<Globals>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (s, rows) = (SIZE as u32, atlas.rows() as u32);
        let bind = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let at = tex(&device, s, rows, ALBEDO, bind);
        upload(&queue, &at, s, rows, 4, &atlas.color);
        let nt = tex(&device, s, rows, NORMAL, bind);
        upload(&queue, &nt, s, rows, 4, &atlas.normal);
        let (av, nv) = (view(&at), view(&nt));
        let sprite_bg = [
            group(
                &device,
                &gbuf,
                &[
                    globals.as_entire_binding(),
                    BindingResource::TextureView(&av),
                    BindingResource::TextureView(&nv),
                ],
                &[0, 1, 2],
            ),
            group(&device, &add, &[globals.as_entire_binding(), BindingResource::TextureView(&av)], &[0, 1]),
            group(&device, &ui, &[globals.as_entire_binding(), BindingResource::TextureView(&av)], &[0, 1]),
        ];
        let samp = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let inst = std::array::from_fn(|_| (Self::inst_buffer(&device, 4096), 4096));
        let light = (tex(&device, 1, 1, HDR, bind), (0, 0));
        let tiles = tex(&device, 1, 1, NORMAL, bind);
        Gpu {
            device,
            queue,
            format,
            globals,
            sprite_bg,
            gbuf,
            add,
            ui,
            composite,
            bright,
            down,
            last,
            samp,
            light,
            tiles,
            targets: None,
            inst,
        }
    }

    fn inst_buffer(d: &Device, n: usize) -> Buffer {
        d.create_buffer(&BufferDescriptor {
            label: None,
            size: (n * size_of::<Quad>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn make_targets(&self, w: u32, h: u32) -> Targets {
        let d = &self.device;
        let rt = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        let albedo = view(&tex(d, w, h, ALBEDO, rt));
        let normal = view(&tex(d, w, h, NORMAL, rt));
        let hdr = view(&tex(d, w, h, HDR, rt));
        let bloom: Vec<_> = (1..=4).map(|i| view(&tex(d, w >> i, h >> i, HDR, rt))).collect();
        let lv = view(&self.light.0);
        let tv = view(&self.tiles);
        let t = BindingResource::TextureView;
        let composite_bg = group(
            d,
            &self.composite,
            &[
                self.globals.as_entire_binding(),
                t(&albedo),
                t(&normal),
                t(&lv),
                t(&tv),
                BindingResource::Sampler(&self.samp),
            ],
            &[0, 1, 2, 3, 4, 5],
        );
        let down_bg = (0..4)
            .map(|i| {
                let (p, src) = if i == 0 { (&self.bright, &hdr) } else { (&self.down, &bloom[i - 1]) };
                group(d, p, &[BindingResource::Sampler(&self.samp), t(src)], &[1, 2])
            })
            .collect();
        let final_bg = group(
            d,
            &self.last,
            &[
                self.globals.as_entire_binding(),
                BindingResource::Sampler(&self.samp),
                t(&hdr),
                t(&bloom[0]),
                t(&bloom[1]),
                t(&bloom[2]),
                t(&bloom[3]),
            ],
            &[0, 1, 2, 3, 4, 5, 6],
        );
        Targets { res: (w, h), albedo, normal, hdr, bloom, composite_bg, down_bg, final_bg }
    }

    /// Draws one frame. `world` and `glow` are in world pixels, `ui` in output pixels.
    pub fn frame(&mut self, g: &Globals, map: &LightMap, batches: [&Batch; 3], out: &TextureView) {
        let bind = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        if self.light.1 != (map.w, map.h) {
            self.light = (tex(&self.device, map.w, map.h, HDR, bind), (map.w, map.h));
            self.tiles = tex(&self.device, map.w, map.h, NORMAL, bind);
            self.targets = None;
        }
        let res = (g.res[0] as u32, g.res[1] as u32);
        if self.targets.as_ref().is_none_or(|t| t.res != res) {
            self.targets = Some(self.make_targets(res.0, res.1));
        }
        upload(&self.queue, &self.light.0, map.w, map.h, 8, bytemuck::cast_slice(&map.light));
        upload(&self.queue, &self.tiles, map.w, map.h, 4, bytemuck::cast_slice(&map.tiles));
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(g));
        for (i, b) in batches.iter().enumerate() {
            if b.0.len() > self.inst[i].1 {
                let n = b.0.len().next_power_of_two();
                self.inst[i] = (Self::inst_buffer(&self.device, n), n);
            }
            if !b.0.is_empty() {
                self.queue.write_buffer(&self.inst[i].0, 0, bytemuck::cast_slice(&b.0));
            }
        }
        let Some(t) = &self.targets else { return };
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let pass =
            |enc: &mut CommandEncoder, views: &[(&TextureView, bool)], draw: &dyn Fn(&mut RenderPass)| {
                let att: Vec<_> = views
                    .iter()
                    .map(|(v, clear)| {
                        Some(RenderPassColorAttachment {
                            view: v,
                            depth_slice: None,
                            resolve_target: None,
                            ops: Operations {
                                load: if *clear { LoadOp::Clear(Color::TRANSPARENT) } else { LoadOp::Load },
                                store: StoreOp::Store,
                            },
                        })
                    })
                    .collect();
                let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                    label: None,
                    color_attachments: &att,
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                draw(&mut p);
            };
        let sprites = |p: &mut RenderPass, pipe: &RenderPipeline, i: usize| {
            if !batches[i].0.is_empty() {
                p.set_pipeline(pipe);
                p.set_bind_group(0, &self.sprite_bg[i], &[]);
                p.set_vertex_buffer(0, self.inst[i].0.slice(..));
                p.draw(0..4, 0..batches[i].0.len() as u32);
            }
        };
        let full = |p: &mut RenderPass, pipe: &RenderPipeline, bg: &BindGroup| {
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };
        pass(&mut enc, &[(&t.albedo, true), (&t.normal, true)], &|p| sprites(p, &self.gbuf, 0));
        pass(&mut enc, &[(&t.hdr, true)], &|p| {
            full(p, &self.composite, &t.composite_bg);
            sprites(p, &self.add, 1);
        });
        for i in 0..4 {
            let pipe = if i == 0 { &self.bright } else { &self.down };
            pass(&mut enc, &[(&t.bloom[i], true)], &|p| full(p, pipe, &t.down_bg[i]));
        }
        pass(&mut enc, &[(out, true)], &|p| {
            full(p, &self.last, &t.final_bg);
            sprites(p, &self.ui, 2);
        });
        self.queue.submit([enc.finish()]);
    }

    /// An off-screen output of the given size, for screenshots.
    pub fn offscreen(&self, w: u32, h: u32) -> Texture {
        tex(&self.device, w, h, self.format, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC)
    }
    /// Waits until the GPU has drawn everything submitted so far.
    pub fn finish(&self) {
        self.device.poll(PollType::Wait { submission_index: None, timeout: None }).expect("poll");
    }
    /// Reads an off-screen texture back as tightly packed RGBA.
    pub fn read(&self, t: &Texture) -> Vec<u8> {
        let (w, h) = (t.width(), t.height());
        let row = (w * 4).next_multiple_of(256);
        let buf = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        enc.copy_texture_to_buffer(
            t.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buf,
                layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            t.size(),
        );
        self.queue.submit([enc.finish()]);
        buf.slice(..).map_async(MapMode::Read, |r| r.expect("map"));
        self.device.poll(PollType::Wait { submission_index: None, timeout: None }).expect("poll");
        let data = buf.slice(..).get_mapped_range().expect("mapped");
        let bytes: Vec<u8> = data.to_vec();
        bytes.chunks(row as usize).flat_map(|r| r[..(w * 4) as usize].to_vec()).collect()
    }
}
