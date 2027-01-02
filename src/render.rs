//! OpenGL ES 3 の描画。部屋は光を頂点色に焼き込んであるので、昼光とランプの2色を混ぜるだけで済む。キャラは claude-chan と同じトゥーン描画
use crate::model::{Image, Model, VSIZE};
use crate::{bake::Lamp, sky::Light, ui::Ui};
use glam::{Mat4, Vec3, vec3};
use glow::HasContext;

const CHAR_VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos; layout(location=1) in vec3 nrm; layout(location=2) in vec2 uv;
layout(location=3) in uvec4 jt; layout(location=4) in vec4 wt; layout(location=5) in uvec4 mt;
layout(std140) uniform Joints { mat4 joints[128]; }; uniform mat4 view, proj; uniform vec4 base[64], shade[64]; uniform vec2 line;
out vec3 vn; out vec2 vuv; flat out vec4 vb; flat out vec4 vs;
void main(){
  mat4 m = joints[jt.x]*wt.x+joints[jt.y]*wt.y+joints[jt.z]*wt.z+joints[jt.w]*wt.w;
  m = view*m; vn = mat3(m)*nrm; vuv = uv; vs = shade[mt.x]; vb = base[mt.x];
  vec3 p = (m*vec4(pos,1.)).xyz + vn/max(length(vn), 1e-6)*line.x*max(float(mt.y)/255.*0.005, line.y)*min(length(vn), 1.);
  gl_Position = proj*vec4(p, 1.);
}"#;
const CHAR_FS: &str = r#"#version 300 es
precision highp float;
in vec3 vn; in vec2 vuv; flat in vec4 vb; flat in vec4 vs; uniform sampler2D tex, iris; uniform vec4 ink; uniform vec3 gaze, tint; out vec4 o;
void main(){
  if(ink.a>.5){ o=vec4(ink.rgb*tint,1.); return; }
  vec3 n=normalize(gl_FrontFacing?vn:-vn); float d=max(dot(n,vec3(-.272,.743,.611)),0.), w=fwidth(d)*.7;
  vec4 c=texture(tex,vuv);
  if(gaze.z>.5){ vec4 i=texture(iris,vuv-gaze.xy); c.rgb=mix(c.rgb,i.rgb,i.a*(1.-c.a)); }
  o=vec4(c.rgb*vb.rgb*mix(vs.rgb,vec3(1.),smoothstep(vb.w-w,vs.w+w,d))*tint,1.);
}"#;
// 部屋: a.rgb/b.rgb は光の強さの平方根 (0〜2)。a.w はそよぎ、b.w は猫の寝息
const ROOM_VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos; layout(location=1) in vec4 a; layout(location=2) in vec4 b;
uniform mat4 vp; uniform vec3 day; uniform float lamp, t; out vec3 c;
void main(){
  vec3 p=pos/9000.; float s=sin(t*.8+p.x*2.+p.z*3.+p.y)+.5*sin(t*1.7+p.y*4.);
  p.xz+=a.w*s*vec2(.012,.008); p.y+=b.w*.014*sin(t*1.5);
  c=2.*(a.rgb*a.rgb*day+b.rgb*b.rgb*lamp); gl_Position=vp*vec4(p,1.);
}"#;
const ROOM_FS: &str = r#"#version 300 es
precision mediump float; in vec3 c; out vec4 o;
void main(){ o=vec4(pow(1.-exp(-1.9*c),vec3(.4545)),1.); }"#;
// 光の粒・湯気・影・時計の針・窓の外。uv.x>8 は空 (部屋をぐるりと囲む1つの景色。どの窓からも続きが見える)、uv が ±1 なら丸くぼかす、0 なら塗りつぶし
const FX_VS: &str = r#"#version 300 es
layout(location=0) in vec3 pos; layout(location=1) in vec2 uv; layout(location=2) in vec4 col; uniform mat4 vp; out vec2 q; out vec4 c;
void main(){ q=uv; c=col; gl_Position=vp*vec4(pos,1.); }"#;
const FX_FS: &str = r#"#version 300 es
precision highp float; in vec2 q; in vec4 c; uniform vec3 top, bot; uniform float night, t; uniform vec2 moon; out vec4 o;
float h(vec2 p){ return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
void main(){
  if(q.x<8.){ float a=c.a*(1.-smoothstep(.1,1.,length(q))); o=vec4(c.rgb*a,a); return; }
  vec2 p=vec2(q.x-20.,q.y); vec3 s=mix(bot,top,smoothstep(.15,1.,p.y));
  vec2 g=p*vec2(22.,30.), i=floor(g); float r=h(i); if(r>.86) s+=night*(1.-smoothstep(.0,.13,length(fract(g)-.5)))*(.6+.4*sin(t*(1.+r)+r*90.));
  float m=length((p-moon)*vec2(1.,1.35)); s+=night*vec3(1.,.93,.75)*((1.-smoothstep(.055,.065,m))+.22*exp(-m*9.));
  float a1=.30+.05*sin(p.x*7.+1.)+.02*sin(p.x*17.), a2=.20+.04*sin(p.x*9.+3.);
  s=mix(s,bot*vec3(.52,.66,.62),1.-smoothstep(a1-.004,a1+.004,p.y)); s=mix(s,bot*vec3(.30,.44,.38),1.-smoothstep(a2-.004,a2+.004,p.y));
  o=vec4(s,1.);
}"#;

// キャラを選ぶ画面の絵 (乗算済みα)
const PICK_FS: &str = r#"#version 300 es
precision mediump float; in vec2 q; in vec4 c; uniform sampler2D tex; out vec4 o; void main(){ o=texture(tex,q)*vec4(c.rgb*c.a,c.a); }"#;

/// 小さな四角形をためて、まとめて1回で描く
#[derive(Default)]
pub struct Fx { v: Vec<u8> }
impl Fx {
    pub fn quad(&mut self, p: [Vec3; 4], uv: [[f32; 2]; 4], c: [f32; 4]) {
        for k in [0, 1, 2, 0, 2, 3] {
            for f in p[k].to_array().into_iter().chain(uv[k]) { self.v.extend(f.to_le_bytes()); }
            self.v.extend(c.map(|c| (c.clamp(0., 1.) * 255.) as u8));
        }
    }
    pub fn disc(&mut self, p: Vec3, x: Vec3, y: Vec3, c: [f32; 4]) { self.quad([p - x - y, p + x - y, p + x + y, p - x + y], [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]], c); }
    pub fn line(&mut self, a: Vec3, b: Vec3, n: Vec3, w: f32, c: [f32; 4]) { let s = (b - a).cross(n).normalize_or_zero() * w; self.quad([a - s, b - s, b + s, a + s], [[0.; 2]; 4], c); }
}

pub struct Frame<'a> { pub view: Mat4, pub proj: Mat4, pub light: &'a Light, pub time: f32, pub px: f32, /** 空での月の位置 */ pub moon: [f32; 2], /** 描かないと、キャラの絵だけになる */ pub room: bool, pub body: Option<Body<'a>> }
pub struct Body<'a> { pub world: Mat4, pub joints: &'a [Mat4], pub gaze: (f32, f32), pub tint: Vec3 }
type U = Option<glow::UniformLocation>;
pub struct Renderer { gl: glow::Context, prog: [glow::Program; 4], cu: [U; 6], ru: [U; 4], fu: [U; 6], fxvao: glow::VertexArray, fxbo: glow::Buffer, ubo: glow::Buffer, /** 部屋と、編集画面の見本 */ mesh: [Mesh; 2], atlas: Option<glow::Texture>, actor: Option<Actor>, pick: Option<glow::Texture> }
struct Mesh { vao: glow::VertexArray, vbo: glow::Buffer, ibo: glow::Buffer, n: i32 }
/// 編集画面: 絵の大きさ (画素)、拡大率、見本ごとの三角形の範囲
pub struct Over<'a, A> { pub ui: &'a Ui<A>, pub scale: f32, pub parts: &'a [(usize, usize)] }
/// 選ばれているキャラの GPU 側のデータ
struct Actor { vao: glow::VertexArray, vbo: glow::Buffer, ibo: glow::Buffer, tex: Vec<glow::Texture>, face: glow::Texture, ranges: Vec<(glow::Texture, usize, usize)>, outlined: usize, outline: [f32; 3] }

impl Renderer {
    /// es: OpenGL ES で動かす。false なら、ふつうの OpenGL 3.3
    pub fn new(gl: glow::Context, es: bool) -> Self {
        unsafe {
            let program = |vs: &str, fs: &str| {
                let p = gl.create_program().unwrap();
                for (ty, src) in [(glow::VERTEX_SHADER, vs), (glow::FRAGMENT_SHADER, fs)] {
                    let s = gl.create_shader(ty).unwrap(); gl.shader_source(s, &if es { src.to_string() } else { src.replacen("#version 300 es", "#version 330 core", 1) }); gl.compile_shader(s);
                    assert!(gl.get_shader_compile_status(s), "{}", gl.get_shader_info_log(s)); gl.attach_shader(p, s); gl.delete_shader(s);
                }
                gl.link_program(p); assert!(gl.get_program_link_status(p), "{}", gl.get_program_info_log(p)); p
            };
            let prog = [program(CHAR_VS, CHAR_FS), program(ROOM_VS, ROOM_FS), program(FX_VS, FX_FS), program(FX_VS, PICK_FS)];
            let loc = |p: usize, n: &str| gl.get_uniform_location(prog[p], n);
            let buffer = |ty, data: &[u8]| { let b = gl.create_buffer().unwrap(); gl.bind_buffer(ty, Some(b)); gl.buffer_data_u8_slice(ty, data, glow::STATIC_DRAW); b };
            let mesh = [(); 2].map(|_| { let vao = gl.create_vertex_array().unwrap(); gl.bind_vertex_array(Some(vao)); let (vbo, ibo) = (buffer(glow::ARRAY_BUFFER, &[]), buffer(glow::ELEMENT_ARRAY_BUFFER, &[]));
            gl.vertex_attrib_pointer_f32(0, 3, glow::SHORT, false, 16, 0); gl.vertex_attrib_pointer_f32(1, 4, glow::UNSIGNED_BYTE, true, 16, 8); gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 16, 12);
            for i in 0..3 { gl.enable_vertex_attrib_array(i); } Mesh { vao, vbo, ibo, n: 0 } });
            let fxvao = gl.create_vertex_array().unwrap(); gl.bind_vertex_array(Some(fxvao)); let fxbo = buffer(glow::ARRAY_BUFFER, &[]);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, 24, 0); gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 24, 12); gl.vertex_attrib_pointer_f32(2, 4, glow::UNSIGNED_BYTE, true, 24, 20);
            for i in 0..3 { gl.enable_vertex_attrib_array(i); }
            gl.use_program(Some(prog[0])); gl.uniform_1_i32(loc(0, "iris").as_ref(), 1);
            let ubo = gl.create_buffer().unwrap(); gl.bind_buffer(glow::UNIFORM_BUFFER, Some(ubo)); gl.buffer_data_size(glow::UNIFORM_BUFFER, 128 * 64, glow::DYNAMIC_DRAW);
            gl.uniform_block_binding(prog[0], gl.get_uniform_block_index(prog[0], "Joints").unwrap(), 0); gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(ubo));
            gl.enable(glow::DEPTH_TEST); gl.depth_func(glow::LEQUAL); gl.clear_color(0., 0., 0., 0.); gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            let cu = ["view", "proj", "line", "ink", "gaze", "tint"].map(|n| loc(0, n)); let ru = ["vp", "day", "lamp", "t"].map(|n| loc(1, n)); let fu = ["vp", "top", "bot", "night", "t", "moon"].map(|n| loc(2, n));
            Renderer { prog, cu, ru, fu, fxvao, fxbo, ubo, mesh, atlas: None, actor: None, pick: None, gl }
        }
    }

    /// 部屋 (0) か見本 (1) の形を入れ替える
    pub fn set_mesh(&mut self, which: usize, room: &[u8]) {
        let num = |o: usize| u32::from_le_bytes(room[o..o + 4].try_into().unwrap()) as usize;
        assert!(&room[..4] == b"ROOM"); let (nv, ni) = (num(4), num(8)); let split = 12 + nv * 16; assert!(room.len() == split + ni * 4); let m = &mut self.mesh[which]; m.n = ni as i32;
        unsafe { self.gl.bind_vertex_array(Some(m.vao)); for (ty, b, d) in [(glow::ARRAY_BUFFER, m.vbo, &room[12..split]), (glow::ELEMENT_ARRAY_BUFFER, m.ibo, &room[split..])] { self.gl.bind_buffer(ty, Some(b)); self.gl.buffer_data_u8_slice(ty, d, glow::STATIC_DRAW); } }
    }
    /// キャラを入れ替える。前のキャラの分は GPU からも消す
    pub fn set_actor(&mut self, m: Option<&Model>) {
        let gl = &self.gl;
        unsafe {
            if let Some(a) = self.actor.take() { gl.delete_vertex_array(a.vao); gl.delete_buffer(a.vbo); gl.delete_buffer(a.ibo); for t in a.tex { gl.delete_texture(t); } }
            let Some(m) = m else { return }; assert!(m.joint_count() <= 128);
            let vao = gl.create_vertex_array().unwrap(); gl.bind_vertex_array(Some(vao)); let st = VSIZE as i32;
            let vbo = gl.create_buffer().unwrap(); gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo)); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &m.vertices, glow::DYNAMIC_DRAW);
            let ib: Vec<u8> = m.indices.iter().flat_map(|i| i.to_le_bytes()).collect(); let ibo = gl.create_buffer().unwrap(); gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo)); gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &ib, glow::STATIC_DRAW);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, st, 0); gl.vertex_attrib_pointer_f32(1, 3, glow::BYTE, true, st, 12); gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, st, 16);
            gl.vertex_attrib_pointer_i32(3, 4, glow::UNSIGNED_BYTE, st, 24); gl.vertex_attrib_pointer_f32(4, 4, glow::UNSIGNED_BYTE, true, st, 28); gl.vertex_attrib_pointer_i32(5, 4, glow::UNSIGNED_BYTE, st, 32);
            for i in 0..6 { gl.enable_vertex_attrib_array(i); }
            gl.use_program(Some(self.prog[0])); let loc = |n: &str| gl.get_uniform_location(self.prog[0], n);
            gl.uniform_4_f32_slice(loc("base").as_ref(), m.base.as_flattened()); gl.uniform_4_f32_slice(loc("shade").as_ref(), m.shade.as_flattened());
            let mut tex: Vec<_> = m.textures.iter().map(|im| Self::texture(gl, im)).collect(); let face = tex[m.eyes.0];
            let white = Self::texture(gl, &Image { w: 1, h: 1, rgba: vec![255; 4] }); let ranges = m.ranges.iter().map(|&(t, a, n)| (t.map_or(white, |t| tex[t]), a, n)).collect();
            gl.active_texture(glow::TEXTURE1); let iris = Self::texture(gl, &m.eyes.1); gl.active_texture(glow::TEXTURE0); tex.extend([white, iris]);
            self.actor = Some(Actor { vao, vbo, ibo, tex, face, ranges, outlined: m.outlined, outline: m.outline });
        }
    }
    /// 編集画面の文字の絵。使わない間は None で消す
    pub fn set_atlas(&mut self, im: Option<&Image>) { unsafe { if let Some(t) = self.atlas.take() { self.gl.delete_texture(t); } self.atlas = im.map(|im| Self::texture(&self.gl, im)); } }
    pub fn has_atlas(&self) -> bool { self.atlas.is_some() }
    /// キャラを選ぶ画面の絵。閉じたら None で消す
    pub fn set_pick(&mut self, im: Option<&Image>) {
        unsafe { if let Some(t) = self.pick.take() { self.gl.delete_texture(t); } self.pick = im.map(|im| Self::texture(&self.gl, im)); }
    }

    unsafe fn texture(gl: &glow::Context, im: &Image) -> glow::Texture { unsafe {
        let t = gl.create_texture().unwrap(); gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA as i32, im.w as i32, im.h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&im.rgba)));
        gl.generate_mipmap(glow::TEXTURE_2D);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
        t
    } }

    pub fn update_vertices(&self, m: &Model, r: std::ops::Range<usize>) {
        let Some(a) = &self.actor else { return };
        unsafe { self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(a.vbo)); self.gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, (m.skip + r.start) as i32, &m.vertices[r]); }
    }

    /// back: キャラより奥 (窓の外など、不透明) / front: 半透明
    /// 部屋は左の w まで。全体の幅 full の残りは編集画面が使う
    pub fn draw<A>(&self, w: i32, full: i32, h: i32, f: &Frame, back: &Fx, front: &Fx, cards: &Fx, over: Option<Over<A>>) {
        let gl = &self.gl; let vp = (f.proj * f.view).to_cols_array(); let l = f.light;
        let fx = |x: &Fx, blend: bool| unsafe {
            if x.v.is_empty() { return }
            gl.use_program(Some(self.prog[2])); gl.bind_vertex_array(Some(self.fxvao));
            gl.uniform_matrix_4_f32_slice(self.fu[0].as_ref(), false, &vp); gl.uniform_3_f32_slice(self.fu[1].as_ref(), &l.top.to_array()); gl.uniform_3_f32_slice(self.fu[2].as_ref(), &l.bot.to_array());
            gl.uniform_1_f32(self.fu[3].as_ref(), l.night); gl.uniform_1_f32(self.fu[4].as_ref(), f.time); gl.uniform_2_f32(self.fu[5].as_ref(), f.moon[0], f.moon[1]);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.fxbo)); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &x.v, glow::STREAM_DRAW);
            if blend { gl.enable(glow::BLEND); gl.depth_mask(false); }
            gl.draw_arrays(glow::TRIANGLES, 0, (x.v.len() / 24) as i32);
            if blend { gl.disable(glow::BLEND); gl.depth_mask(true); }
        };
        unsafe {
            gl.viewport(0, 0, w, h); gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::CULL_FACE);
            if let (Some(b), Some(a)) = (&f.body, &self.actor) {
                gl.disable(glow::CULL_FACE); gl.use_program(Some(self.prog[0])); gl.bind_vertex_array(Some(a.vao));
                let j: Vec<u8> = b.joints.iter().flat_map(|m| m.to_cols_array()).flat_map(f32::to_le_bytes).collect();
                gl.bind_buffer(glow::UNIFORM_BUFFER, Some(self.ubo)); gl.buffer_sub_data_u8_slice(glow::UNIFORM_BUFFER, 0, &j);
                let u = &self.cu;
                gl.uniform_matrix_4_f32_slice(u[0].as_ref(), false, &(f.view * b.world).to_cols_array()); gl.uniform_matrix_4_f32_slice(u[1].as_ref(), false, &f.proj.to_cols_array());
                gl.uniform_2_f32(u[2].as_ref(), 0., 0.); gl.uniform_4_f32(u[3].as_ref(), 0., 0., 0., 0.); gl.uniform_3_f32_slice(u[5].as_ref(), &b.tint.to_array());
                let draw = |first: usize, n: usize| gl.draw_elements(glow::TRIANGLES, n as i32, glow::UNSIGNED_INT, first as i32 * 4);
                for &(t, first, n) in &a.ranges { gl.uniform_3_f32(u[4].as_ref(), b.gaze.0 * 0.018, -b.gaze.1 * 0.015, (t == a.face) as u8 as f32); gl.bind_texture(glow::TEXTURE_2D, Some(t)); draw(first, n); }
                let [r, g, b] = a.outline; gl.uniform_2_f32(u[2].as_ref(), 1., 0.55 * f.px); gl.uniform_4_f32(u[3].as_ref(), r, g, b, 1.);
                gl.enable(glow::CULL_FACE); gl.cull_face(glow::FRONT); draw(0, a.outlined);
            }
            gl.cull_face(glow::BACK);
            if f.room { // 裏の面は描かない
                gl.use_program(Some(self.prog[1])); gl.bind_vertex_array(Some(self.mesh[0].vao)); let u = &self.ru;
                gl.uniform_matrix_4_f32_slice(u[0].as_ref(), false, &vp); gl.uniform_3_f32_slice(u[1].as_ref(), &l.day.to_array()); gl.uniform_1_f32(u[2].as_ref(), l.lamp); gl.uniform_1_f32(u[3].as_ref(), f.time);
                gl.draw_elements(glow::TRIANGLES, self.mesh[0].n, glow::UNSIGNED_INT, 0);
            }
            gl.disable(glow::CULL_FACE);
        }
        if f.room { fx(back, false); fx(front, true); }
        if let Some(t) = self.pick { unsafe {
            gl.use_program(Some(self.prog[3])); gl.bind_vertex_array(Some(self.fxvao)); gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.prog[3], "vp").as_ref(), false, &Mat4::IDENTITY.to_cols_array());
            gl.bind_texture(glow::TEXTURE_2D, Some(t)); gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.fxbo)); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &cards.v, glow::STREAM_DRAW);
            gl.disable(glow::DEPTH_TEST); gl.enable(glow::BLEND); gl.draw_arrays(glow::TRIANGLES, 0, (cards.v.len() / 24) as i32); gl.disable(glow::BLEND); gl.enable(glow::DEPTH_TEST);
        } }
        if let (Some(o), Some(_)) = (over, self.atlas) { self.overlay(full, h, &o); }
    }
    fn overlay<A>(&self, w: i32, h: i32, o: &Over<A>) {
        let gl = &self.gl; let s = o.scale; let ortho = Mat4::from_cols_array(&[2. * s / w as f32, 0., 0., 0., 0., -2. * s / h as f32, 0., 0., 0., 0., 1., 0., -1., 1., 0., 1.]).to_cols_array();
        let flat = |x: &Fx| unsafe {
            if x.v.is_empty() { return } gl.viewport(0, 0, w, h); gl.use_program(Some(self.prog[3])); gl.bind_vertex_array(Some(self.fxvao)); gl.uniform_matrix_4_f32_slice(gl.get_uniform_location(self.prog[3], "vp").as_ref(), false, &ortho);
            gl.bind_texture(glow::TEXTURE_2D, self.atlas); gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.fxbo)); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &x.v, glow::STREAM_DRAW);
            gl.disable(glow::DEPTH_TEST); gl.enable(glow::BLEND); gl.draw_arrays(glow::TRIANGLES, 0, (x.v.len() / 24) as i32); gl.disable(glow::BLEND); gl.enable(glow::DEPTH_TEST);
        };
        flat(&o.ui.under);
        unsafe {
            if !o.ui.thumbs.is_empty() {
                gl.use_program(Some(self.prog[1])); gl.bind_vertex_array(Some(self.mesh[1].vao)); gl.enable(glow::CULL_FACE); gl.cull_face(glow::BACK); gl.enable(glow::SCISSOR_TEST); gl.uniform_3_f32(self.ru[1].as_ref(), 1., 1., 1.); gl.uniform_1_f32(self.ru[2].as_ref(), 0.7); gl.uniform_1_f32(self.ru[3].as_ref(), 0.);
                let px = |r: [f32; 4]| [(r[0] * s).round() as i32, h - ((r[1] + r[3]) * s).round() as i32, (r[2] * s).round() as i32, (r[3] * s).round() as i32];
                for t in &o.ui.thumbs { let (r, c) = (px(t.rect), px(t.clip)); let (a, b) = (r[1].max(c[1]), (r[1] + r[3]).min(c[1] + c[3])); let Some(&(first, n)) = o.parts.get(t.part) else { continue }; if b <= a { continue }
                    gl.viewport(r[0], r[1], r[2], r[3]); gl.scissor(r[0], a, r[2], b - a); gl.clear(glow::DEPTH_BUFFER_BIT); gl.uniform_matrix_4_f32_slice(self.ru[0].as_ref(), false, &t.vp.to_cols_array()); gl.draw_elements(glow::TRIANGLES, n as i32, glow::UNSIGNED_INT, first as i32 * 4); }
                gl.disable(glow::SCISSOR_TEST); gl.disable(glow::CULL_FACE);
            }
        }
        flat(&o.ui.over);
    }
}

/// 画面に出さずに描く先。bind してから描き、read で取り出す
pub struct Canvas { ms: glow::Framebuffer, rs: glow::Framebuffer, rbs: Vec<glow::Renderbuffer>, size: (i32, i32) }
impl Canvas {
    pub fn new(r: &Renderer, w: i32, h: i32) -> Canvas {
        let gl = &r.gl; let mut rbs = vec![];
        let mut fb = |samples| unsafe {
            let f = gl.create_framebuffer().unwrap(); gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
            for (fmt, at) in [(glow::RGBA8, glow::COLOR_ATTACHMENT0), (glow::DEPTH_COMPONENT24, glow::DEPTH_ATTACHMENT)] {
                if samples == 0 && at == glow::DEPTH_ATTACHMENT { continue } let b = gl.create_renderbuffer().unwrap(); gl.bind_renderbuffer(glow::RENDERBUFFER, Some(b)); gl.renderbuffer_storage_multisample(glow::RENDERBUFFER, samples, fmt, w, h);
                gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, at, glow::RENDERBUFFER, Some(b)); rbs.push(b);
            }
            f
        };
        let (ms, rs) = (fb(4), fb(0)); Canvas { ms, rs, rbs, size: (w, h) }
    }
    pub fn bind(&self, r: &Renderer) { unsafe { r.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.ms)); } }
    /// 下の行から順に、乗算済みαの RGBA (bgra なら BGRA) で取り出す
    pub fn read(&self, r: &Renderer, px: &mut [u8], bgra: bool) {
        let (gl, (w, h)) = (&r.gl, self.size); assert_eq!(px.len(), (w * h * 4) as usize);
        unsafe {
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.ms)); gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(self.rs)); gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, glow::COLOR_BUFFER_BIT, glow::NEAREST); gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(self.rs));
            gl.read_pixels(0, 0, w, h, if bgra { glow::BGRA } else { glow::RGBA }, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(px))); let e = gl.get_error(); assert_eq!(e, glow::NO_ERROR);
        }
    }
    pub fn free(self, r: &Renderer) { unsafe { r.gl.delete_framebuffer(self.ms); r.gl.delete_framebuffer(self.rs); for b in self.rbs { r.gl.delete_renderbuffer(b); } } }
}

/// キャラの立つ場所の明るさ。ランプの近くほど、その色に照らされる
pub fn tint(l: &Light, lamps: &[Lamp], p: Vec3) -> Vec3 {
    let near: Vec3 = lamps.iter().filter(|a| a.power > 2. && a.at.y < 2.4).map(|a| a.color * (0.045 * a.power / (0.5 + p.distance_squared(a.at)))).sum();
    (l.body + near.min(Vec3::splat(0.4)) * l.lamp * (1. - l.body.x * 0.75)).min(vec3(1.06, 1.03, 1.))
}
