//! Vector glyphs from frame_font.py. Inter 4.1, SIL OFL 1.1, see LICENSES.
use std::{collections::HashMap, sync::OnceLock};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
type Alphabet = HashMap<char, (f32, Option<Path>)>;
fn alphabet(bold: bool) -> &'static Alphabet {
    static NORMAL: OnceLock<Alphabet> = OnceLock::new();
    static BOLD: OnceLock<Alphabet> = OnceLock::new();
    (if bold { &BOLD } else { &NORMAL }).get_or_init(|| {
        let words = if bold {
            include_str!("../../../assets/inter-bold.txt")
        } else {
            include_str!("../../../assets/inter-medium.txt")
        };
        (' '..='~')
            .chain("°±·–−…σ".chars())
            .zip(words.split_ascii_whitespace())
            .map(|(ch, word)| {
                let mut nums = vec![];
                let (mut v, mut shift) = (0i32, 0);
                for c in word.chars() {
                    let q = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-"
                        .find(c)
                        .unwrap() as i32;
                    v |= (q & 31) << shift;
                    shift += 5;
                    if q & 32 == 0 {
                        nums.push((v >> 1) ^ -(v & 1));
                        v = 0;
                        shift = 0;
                    }
                }
                let mut values = nums.into_iter();
                let mut read = || values.next().unwrap();
                let width = read() as f32;
                let (mut x, mut y) = (0, 0);
                let mut path = PathBuilder::new();
                for _ in 0..read() {
                    let mut pts = vec![];
                    for _ in 0..read() {
                        let dx = read();
                        x += dx >> 1;
                        y += read();
                        pts.push((x as f32, -(y as f32), dx & 1 != 0))
                    }
                    let mut q = vec![];
                    for (j, &p) in pts.iter().enumerate() {
                        let last = pts[(j + pts.len() - 1) % pts.len()];
                        if !last.2 && !p.2 {
                            q.push(((last.0 + p.0) / 2., (last.1 + p.1) / 2., true))
                        }
                        q.push(p)
                    }
                    let start = q.iter().position(|p| p.2).unwrap();
                    q.rotate_left(start);
                    path.move_to(q[0].0, q[0].1);
                    let mut j = 1;
                    while j < q.len() {
                        let p = q[j];
                        if p.2 {
                            path.line_to(p.0, p.1)
                        } else {
                            j += 1;
                            let end = q[j % q.len()];
                            path.quad_to(p.0, p.1, end.0, end.1)
                        }
                        j += 1
                    }
                    path.close();
                }
                (ch, (width, path.finish()))
            })
            .collect()
    })
}
pub const FG: u32 = 0xf2f2f0;
pub const DIM: u32 = 0x96989c;
pub const GRID: u32 = 0x183e4a;
pub const EM: u32 = 0x34d399;
pub const AM: u32 = 0xf2b33d;
pub const CY: u32 = 0x45c8dc;
pub struct Canvas {
    pub pixels: Pixmap,
    pub bits: u8,
}
impl Canvas {
    fn paint(&self, color: u32) -> Paint<'static> {
        let mut paint = Paint::default();
        let c = if self.bits == 0 {
            color
        } else {
            match color {
                DIM if self.bits == 2 => 0x555555,
                GRID if self.bits == 2 => 0xaaaaaa,
                _ => 0,
            }
        };
        paint.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
        paint
    }
    pub fn new(w: u32, h: u32, bits: u8) -> Self {
        let mut pixels = Pixmap::new(w, h).unwrap();
        pixels.fill(if bits == 0 {
            Color::BLACK
        } else {
            Color::WHITE
        });
        Self { pixels, bits }
    }
    pub fn shape(&mut self, p: &Path, color: u32, width: f32) {
        let paint = self.paint(color);
        if width > 0. {
            self.pixels.stroke_path(
                p,
                &paint,
                &Stroke {
                    width,
                    ..Default::default()
                },
                Transform::identity(),
                None,
            )
        } else {
            self.pixels
                .fill_path(p, &paint, FillRule::Winding, Transform::identity(), None)
        }
    }
    pub fn disc(&mut self, x: f32, y: f32, r: f32, c: u32, stroke: f32) {
        if let Some(path) = PathBuilder::from_circle(x, y, r) {
            self.shape(&path, c, stroke)
        }
    }
    pub fn line(&mut self, pts: &[(f32, f32)], color: u32, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let mut p = PathBuilder::new();
        p.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            p.line_to(x, y)
        }
        if let Some(path) = p.finish() {
            self.shape(&path, color, width)
        }
    }
    pub fn text(
        &mut self,
        pos: (f32, f32),
        text: &str,
        size: f32,
        color: u32,
        bold: bool,
        room: f32,
    ) {
        let a = alphabet(bold || self.bits == 1);
        let paint = self.paint(color);
        let (mut x, y) = pos;
        let scale = size / 1024.;
        for ch in text.chars() {
            let (w, path) = a.get(&ch).unwrap_or(&a[&'?']);
            if x + w * scale > pos.0 + room {
                break;
            }
            if let Some(p) = path {
                self.pixels.fill_path(
                    p,
                    &paint,
                    FillRule::Winding,
                    Transform::from_row(scale, 0., 0., scale, x, y),
                    None,
                )
            }
            x += w * scale;
        }
    }
}
