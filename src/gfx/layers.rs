//! GPU side of the far country: the strips, and one picture for each far layer (see `backdrop.rs`).
use super::backdrop::{Backdrop, CLOUDS, Painted, SHEETS, Sheet};
use super::renderer::{HDR, NORMAL, array_view, group, tex_array, upload_layer};
use super::vista::{H, LAYERS, W};
use wgpu::{
    BindGroup, BindingResource, Buffer, BufferDescriptor, BufferUsages, Device, Queue, RenderPass,
    RenderPipeline, Texture, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
    TextureViewDimension,
};

/// The strips of one country, or the clouds, with what it takes to draw from them.
struct Strips {
    ink: Texture,
    form: Texture,
    bind: BindGroup,
}

/// The pictures of the layers, one behind the other in one texture.
struct Stack {
    res: (u32, u32),
    all: TextureView,
    each: Vec<TextureView>,
}

pub struct Layers {
    pub sheet: Buffer,
    open: RenderPipeline,
    deep: RenderPipeline,
    deep_bind: BindGroup,
    /// For the sky, which needs no strips.
    blank: Strips,
    strips: [Option<Strips>; SHEETS],
    stack: Stack,
}

const COLOR: TextureFormat = TextureFormat::Rgba8UnormSrgb;

fn strips(d: &Device, p: &RenderPipeline, globals: &Buffer, sheet: &Buffer, size: (u32, u32, u32)) -> Strips {
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let ink = tex_array(d, size, COLOR, usage);
    let form = tex_array(d, size, NORMAL, usage);
    let (a, b) = (array_view(&ink), array_view(&form));
    let t = BindingResource::TextureView;
    let res = [globals.as_entire_binding(), sheet.as_entire_binding(), t(&a), t(&b)];
    let bind = group(d, p, &res, &[0, 1, 2, 3]);
    Strips { ink, form, bind }
}
fn stack(d: &Device, res: (u32, u32), n: u32) -> Stack {
    let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    let t = tex_array(d, (res.0, res.1, n), HDR, usage);
    let one = |i| {
        t.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2),
            base_array_layer: i,
            array_layer_count: Some(1),
            ..Default::default()
        })
    };
    Stack { res, all: array_view(&t), each: (0..n).map(one).collect() }
}

impl Layers {
    pub fn new(d: &Device, globals: &Buffer, open: RenderPipeline, deep: RenderPipeline) -> Self {
        let sheet = d.create_buffer(&BufferDescriptor {
            label: None,
            size: size_of::<Sheet>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let deep_bind = group(d, &deep, &[globals.as_entire_binding(), sheet.as_entire_binding()], &[0, 1]);
        let blank = strips(d, &open, globals, &sheet, (1, 1, 1));
        let stack = stack(d, (1, 1), 1);
        Layers { sheet, open, deep, deep_bind, blank, strips: [None, None, None], stack }
    }

    /// Takes over what this frame needs: the list of layers, fresh strips and room for the pictures. True when
    /// the room is new, so that whoever looks into it has to look again.
    pub fn load(
        &mut self,
        d: &Device,
        q: &Queue,
        globals: &Buffer,
        b: &mut Backdrop,
        res: (u32, u32),
    ) -> bool {
        q.write_buffer(&self.sheet, 0, bytemuck::bytes_of(&b.sheet));
        for Painted { sheet, layer, strip, .. } in b.fresh.drain(..) {
            let deep = if sheet == SHEETS - 1 { CLOUDS } else { LAYERS };
            let s = self.strips[sheet].get_or_insert_with(|| {
                strips(d, &self.open, globals, &self.sheet, (W as u32, H as u32, deep as u32))
            });
            upload_layer(q, &s.ink, layer as u32, bytemuck::cast_slice(&strip.color));
            upload_layer(q, &s.form, layer as u32, bytemuck::cast_slice(&strip.form));
        }
        let (n, had) = (b.uses.len(), self.stack.each.len());
        let new = self.stack.res != res || had < n;
        if new {
            self.stack = stack(d, res, had.max(n).next_multiple_of(4) as u32);
        }
        new
    }
    /// All pictures of layers, for the last pass.
    pub fn all(&self) -> &TextureView {
        &self.stack.all
    }
    /// Where layer `i` is drawn to.
    pub fn picture(&self, i: usize) -> &TextureView {
        &self.stack.each[i]
    }
    pub fn draw(&self, p: &mut RenderPass, b: &Backdrop, i: usize) {
        let below = i >= b.sheet.open_count();
        // Only as many rows as there is something on.
        let (w, h) = self.stack.res;
        let [from, to] = b.sheet.rows(i);
        let (from, to) = (from.floor().max(0.0) as u32, (to.ceil().max(0.0) as u32).min(h));
        if from >= to {
            return;
        }
        p.set_scissor_rect(0, from, w, to - from);
        p.set_pipeline(if below { &self.deep } else { &self.open });
        let of = |s: usize| self.strips[s].as_ref().unwrap_or(&self.blank);
        let bind = if below { &self.deep_bind } else { &b.uses[i].map_or(&self.blank, of).bind };
        p.set_bind_group(0, bind, &[]);
        p.draw(0..3, i as u32..i as u32 + 1);
    }
}
