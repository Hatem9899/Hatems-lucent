//! The Start button's file pocket (`filePocket`): files dragged over the bar turn its picture into a little creature
//! that wants to eat them. Its eyes follow the pointer, its mouth opens as the files come closer, and what is let go on
//! it is swallowed (`storage::pocket`), several files at once if need be. Afterwards the picture is back, with a small
//! count; a drag from the button takes everything out again.
//!
//! The gulp's rhythm (suck, snap, two chews), its springs and its squash come from Coucou's file drop by Louis Raillé
//! (MIT, `upload/sequence.ts`, see CREDITS.md). The creature is Lucent's own: Coucou's character is not under that
//! licence. Everything is drawn with the bar's own quads, and nothing runs while no file is around.

use lucent_render::{Quad, Rgba};

use crate::dock::Measure;
use crate::ui::paint::Painter;
use crate::ui::theme;

/// Seconds from the drop.
const SUCK_START: f32 = 0.08;
const SUCK: f32 = 0.30;
const CLOSE: f32 = 0.09;
const CHEW1: f32 = 0.27;
const CHEW_END: f32 = 0.55;
/// Full and happy, before the picture comes back.
const HAPPY: f32 = 0.55;
/// Sheets drawn for one drop, and the time between two.
const SHEETS: usize = 4;
const STAGGER: f32 = 0.12;
/// The count's little bounce.
const POP: f32 = 0.35;

const INK: Rgba = [0.055, 0.06, 0.07, 1.0];
const WHITE: Rgba = [1.0; 4];

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn seg(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}
fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}
fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}
fn fade(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], c[3] * a]
}

#[derive(Default, Clone, Copy)]
struct Spring {
    v: f32,
    vel: f32,
}

impl Spring {
    /// True while it moves.
    fn step(&mut self, target: f32, response: f32, damping: f32, dt: f32) -> bool {
        let k = (std::f32::consts::TAU / response).powi(2);
        let c = 2.0 * damping * k.sqrt();
        let n = (dt * 240.0).ceil().max(1.0);
        for _ in 0..n as usize {
            self.vel += (k * (target - self.v) - c * self.vel) * dt / n;
            self.v += self.vel * dt / n;
        }
        if (target - self.v).abs() < 0.004 && self.vel.abs() < 0.05 {
            (self.v, self.vel) = (target, 0.0);
            return false;
        }
        true
    }
}

struct Meal {
    /// Seconds since the drop.
    t: f32,
    from: (f32, f32),
    sheets: usize,
}

impl Meal {
    fn suck_end(&self) -> f32 {
        SUCK_START + SUCK + STAGGER * (self.sheets - 1) as f32
    }
    fn chewed(&self) -> f32 {
        self.suck_end() + CHEW_END
    }
}

#[derive(Default)]
pub struct Pocket {
    /// Files are being dragged over the bar: the pointer, and whether it is on the Start button.
    over: Option<((f32, f32), bool)>,
    meal: Option<Meal>,
    /// Its files are on their way out.
    pub out: bool,
    /// What it holds was asked for once.
    pub asked: bool,
    /// Picture (0) to creature (1).
    face: Spring,
    mouth: Spring,
    look: (f32, f32),
    count: usize,
    pop: f32,
}

impl Pocket {
    /// Files over the bar at `p`, or gone. True when it changed.
    pub fn hover(&mut self, at: Option<((f32, f32), bool)>) -> bool {
        let changed = self.over != at;
        self.over = at;
        changed
    }

    /// `files` let go on the button at `p`.
    pub fn eat(&mut self, p: (f32, f32), files: usize) {
        self.over = None;
        self.meal = Some(Meal { t: 0.0, from: p, sheets: files.clamp(1, SHEETS) });
    }

    /// One frame: `count` files held, `peek` = the pointer rests on the button, `r` its rect. True while something moves.
    pub fn step(&mut self, dt: f32, count: usize, peek: bool, cursor: (f32, f32), r: [f32; 4]) -> bool {
        // After a rest the first frame's time covers it all.
        let dt = dt.min(0.05);
        // The tests time the animation, also on a PC whose Windows animations are off.
        let still = !cfg!(test) && crate::motion::reduced();
        if let Some(m) = &mut self.meal {
            m.t += dt;
            if m.t >= m.chewed() + HAPPY || still {
                self.meal = None;
            }
        }
        let mut moving = self.meal.is_some();
        // The count goes up once the files are down.
        let down = self.meal.as_ref().is_none_or(|m| m.t >= m.suck_end());
        if count != self.count && (down || count < self.count) {
            self.pop = if count > self.count && !still { POP } else { 0.0 };
            self.count = count;
        }
        if self.pop > 0.0 {
            self.pop = (self.pop - dt).max(0.0);
            moving = true;
        }
        let (face, mouth) = match (&self.meal, self.over) {
            (Some(m), _) => (1.0, if m.t < m.suck_end() { 1.0 } else { 0.0 }),
            (None, Some((_, on))) => (1.0, if on { 1.0 } else { 0.45 }),
            (None, None) if self.out => (1.0, 0.7),
            (None, None) => (if peek && count > 0 { 1.0 } else { 0.0 }, 0.0),
        };
        if still {
            (self.face, self.mouth) = (Spring { v: face, vel: 0.0 }, Spring { v: mouth, vel: 0.0 });
        } else {
            moving |= self.face.step(face, if face > 0.0 { 0.38 } else { 0.28 }, if face > 0.0 { 0.7 } else { 1.0 }, dt);
            // It snaps shut on what it got.
            let snap = self.meal.as_ref().is_some_and(|m| m.t >= m.suck_end());
            moving |= self.mouth.step(mouth, if snap { CLOSE * 1.6 } else { 0.25 }, if snap { 1.0 } else { 0.6 }, dt);
        }
        let at = self.over.map_or(cursor, |o| o.0);
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let want = if self.meal.is_some() { (0.0, if mouth > 0.5 { 0.6 } else { 0.0 }) } else { (((at.0 - cx) / 90.0).clamp(-1.0, 1.0), ((at.1 - cy) / 60.0).clamp(-1.0, 1.0)) };
        if self.face.v > 0.01 {
            let k = 1.0 - (-dt * 22.0).exp();
            let d = (want.0 - self.look.0, want.1 - self.look.1);
            self.look = (self.look.0 + d.0 * k, self.look.1 + d.1 * k);
            moving |= d.0.abs() + d.1.abs() > 0.02;
        }
        moving
    }

    /// The body's stretch (x, y), by Coucou's keyframes.
    fn squash(&self) -> (f32, f32) {
        let Some(m) = &self.meal else { return (1.0, 1.0) };
        let end = m.suck_end();
        let t = m.t - end;
        if m.t < SUCK_START {
            let k = ease_out(seg(m.t, 0.0, SUCK_START));
            (lerp(1.0, 1.06, k), lerp(1.0, 0.92, k))
        } else if t < 0.0 {
            let k = ease_in_out(seg(m.t, SUCK_START, end));
            (lerp(1.06, 0.97, k), lerp(0.92, 1.06, k))
        } else if t < 0.07 {
            let k = ease_out(seg(t, 0.0, 0.07));
            (lerp(0.97, 1.10, k), lerp(1.06, 0.82, k))
        } else if t < 0.20 {
            let k = ease_out(seg(t, 0.07, 0.20));
            (lerp(1.10, 0.95, k), lerp(0.82, 1.10, k))
        } else if t < CHEW1 {
            let k = ease_in_out(seg(t, 0.20, CHEW1));
            (lerp(0.95, 1.0, k), lerp(1.10, 1.0, k))
        } else if t < CHEW_END {
            let k = (((t - CHEW1) % 0.14) / 0.14 * std::f32::consts::PI).sin();
            (1.0 + 0.03 * k, 1.0 - 0.05 * k)
        } else {
            (1.0, 1.0)
        }
    }

    /// Over the Start button's picture: `r` and `radius` its tile, `accent` the theme's colour, `a` its opacity. The count
    /// sits at the bar's side of the tile (`left`).
    pub fn paint(&self, p: &mut Painter, m: &mut dyn Measure, r: [f32; 4], radius: f32, accent: Rgba, a: f32, left: bool) {
        let face = self.face.v.clamp(0.0, 1.08);
        if face > 0.01 {
            self.creature(p, r, radius, accent, a * (face * 1.4).min(1.0), face);
        }
        // Not while it has its mouth open for more.
        let shown = 1.0 - seg(self.mouth.v, 0.1, 0.4);
        if self.count > 0 && shown > 0.0 {
            self.badge(p, m, r, a * shown, left);
        }
    }

    fn creature(&self, p: &mut Painter, r: [f32; 4], radius: f32, accent: Rgba, a: f32, face: f32) {
        let h = r[3];
        let (sx, sy) = self.squash();
        let grow = lerp(0.82, 1.0, face);
        let (sx, sy) = (sx * grow, sy * grow);
        let (cx, base) = (r[0] + r[2] / 2.0, r[1] + h);
        // Everything squashes on its feet: centre x from the middle, centre y up from the bottom.
        let at = |x: f32, y: f32, w: f32, hh: f32| [cx + (x - w / 2.0) * sx, base - (y + hh / 2.0) * sy, w * sx, hh * sy];
        let quad = |b: [f32; 4], c: Rgba| Quad::new(b[0], b[1], b[2], b[3], c).opacity(a);
        let body = at(0.0, h / 2.0, r[2], h);
        // The theme's colour, never so dark or so light that the face is lost on it.
        let skin = [accent[0].clamp(0.3, 0.86), accent[1].clamp(0.3, 0.86), accent[2].clamp(0.3, 0.86), 1.0];
        p.quad(quad(body, skin).ramp(0.0, [0.0, 0.5, 1.0], [theme::lighten(skin, 0.14), skin, theme::lighten(skin, -0.12)]).radius(radius.min(body[2].min(body[3]) / 2.0)).border(1.0, [1.0, 1.0, 1.0, 0.28]));

        let open = self.mouth.v.clamp(0.0, 1.1);
        let happy = self.meal.as_ref().is_some_and(|m| m.t >= m.suck_end());
        let chew = self.meal.as_ref().filter(|m| m.t >= m.suck_end() + CHEW1 && m.t < m.chewed()).map_or(0.0, |m| ((m.t - m.suck_end() - CHEW1) / 0.14 * std::f32::consts::PI).sin());

        // Mouth: a small smile, then most of the face.
        let wide = r[2].min(h * 2.1);
        let mw = lerp(wide * 0.2, wide * 0.6, open) * (1.0 + 0.25 * chew);
        let mh = lerp(h * 0.075, h * 0.56, open);
        let my = lerp(h * 0.28, h * 0.35, open);
        let mouth = at(chew * h * 0.04, my, mw, mh);
        if open < 0.08 && chew == 0.0 {
            // Shut: a smile, the lower part of a ring.
            let d = h * 0.34;
            let ring = at(0.0, my + d * 0.36, d, d);
            p.clipped([ring[0], ring[1] + ring[3] * 0.62, ring[2], ring[3] * 0.38 + 1.0], |p| p.quad(quad(ring, [0.0; 4]).radius(ring[2] / 2.0).border((h * 0.065).max(1.5), INK)));
        } else {
            p.quad(quad(mouth, INK).radius((mouth[3] / 2.0).min(h * 0.17)));
        }
        let teeth = seg(open, 0.25, 0.6);
        if teeth > 0.0 {
            p.clipped(mouth, |p| {
                let tongue = at(0.0, my - mh * 0.42, mw * 0.56, mh * 0.5);
                p.quad(quad(tongue, [0.96, 0.42, 0.47, 1.0]).radius(tongue[3] / 2.0));
                let tw = mw * 0.15;
                for i in [-1.5f32, -0.5, 0.5, 1.5] {
                    // Half of each is over the lip: only the rounded end shows.
                    let t = at(i * tw * 1.12, my + mh / 2.0, tw, h * 0.26 * teeth);
                    p.quad(quad(t, WHITE).radius(tw * 0.32));
                }
            });
        }

        // Eyes: up and apart as the mouth opens.
        let e = h * lerp(0.33, 0.29, open);
        let ey = lerp(h * 0.60, h * 0.79, open);
        let ex = lerp((r[2] * 0.2).min(h * 0.36), (r[2] * 0.26).min(h * 0.5), open);
        for side in [-1.0, 1.0] {
            if happy {
                // Two arcs: the upper half of a ring.
                let ring = at(side * ex, ey - e * 0.12, e * 0.82, e * 0.82);
                p.clipped([ring[0] - 1.0, ring[1] - 1.0, ring[2] + 2.0, ring[3] * 0.56 + 1.0], |p| p.quad(quad(ring, [0.0; 4]).radius(ring[2] / 2.0).border((e * 0.2).max(1.5), INK)));
                let cheek = at(side * (ex + e * 0.95), ey - e * 1.0, e * 0.7, e * 0.36);
                p.quad(quad(cheek, [1.0, 0.45, 0.5, 0.55]).radius(cheek[3] / 2.0).soft(2.0));
            } else {
                let white = at(side * ex, ey, e, e);
                p.quad(quad(white, WHITE).radius(white[2].min(white[3]) / 2.0));
                let d = e * lerp(0.5, 0.6, open);
                let pupil = at(side * ex + self.look.0 * e * 0.2, ey - self.look.1 * e * 0.2, d, d);
                p.quad(quad(pupil, INK).radius(pupil[2].min(pupil[3]) / 2.0));
                let shine = at(side * ex + self.look.0 * e * 0.2 + d * 0.16, ey - self.look.1 * e * 0.2 + d * 0.18, d * 0.3, d * 0.3);
                p.quad(quad(shine, WHITE).radius(shine[2] / 2.0));
            }
        }
        self.sheets(p, h, mouth, skin, a);
    }

    /// The files going down: each sheet narrows and slides into the mouth, cut at its lower lip.
    fn sheets(&self, p: &mut Painter, h: f32, mouth: [f32; 4], skin: Rgba, a: f32) {
        let Some(m) = self.meal.as_ref().filter(|m| m.t < m.suck_end()) else { return };
        let (mx, my) = (mouth[0] + mouth[2] / 2.0, mouth[1] + mouth[3] * 0.75);
        let throat = [mx - 400.0, my - 400.0, 800.0, 400.0];
        for i in (0..m.sheets).rev() {
            let k = seg(m.t - STAGGER * i as f32, SUCK_START, SUCK_START + SUCK);
            if k >= 1.0 {
                continue;
            }
            let spread = (i as f32 - (m.sheets - 1) as f32 / 2.0) * h * 0.22;
            let size = lerp(1.0, 0.45, k * k * k);
            let (w, hh) = (h * 0.46 * size, h * 0.58 * size);
            let x = lerp(m.from.0 + spread, mx, ease_out(k));
            // Its lower edge meets the mouth, then all of it goes under.
            let y = lerp(m.from.1 - h * 0.15, my + hh * 0.6, ease_in_out(k));
            p.clipped(throat, |p| {
                let q = |x: f32, y: f32, w: f32, h: f32, c: Rgba| Quad::new(x, y, w, h, c).opacity(a);
                p.quad(q(x - w / 2.0 - 1.0, y - hh / 2.0, w + 2.0, hh + 2.0, [0.0, 0.0, 0.0, 0.35]).radius(3.0).soft(3.0));
                p.quad(q(x - w / 2.0, y - hh / 2.0, w, hh, [0.97, 0.97, 0.98, 1.0]).radius(w * 0.14));
                for (row, part) in [(0.26, 0.62), (0.46, 0.62), (0.66, 0.4)] {
                    p.quad(q(x - w * 0.31, y - hh / 2.0 + hh * row, w * part, (hh * 0.08).max(1.0), fade(skin, 0.8)).radius(1.0));
                }
            });
            // Crumbs pulled in with it.
            for c in 0..3 {
                let ck = seg(k, c as f32 * 0.1, 0.75 + c as f32 * 0.1);
                if ck <= 0.0 || ck >= 1.0 {
                    continue;
                }
                let turn = c as f32 * 2.1 + i as f32 + 0.6;
                let (px, py) = (lerp(m.from.0 + turn.cos() * h * 0.5, mx, ck.powf(0.7)), lerp(m.from.1 + turn.sin() * h * 0.4, my, ck.powf(0.7)));
                let d = h * 0.09 * (1.0 - ck * 0.5);
                p.quad(Quad::new(px - d / 2.0, py - d / 2.0, d, d, fade(WHITE, 1.0 - ck)).radius(d / 2.0).opacity(a));
            }
        }
    }

    fn badge(&self, p: &mut Painter, m: &mut dyn Measure, r: [f32; 4], a: f32, left: bool) {
        let n = if self.count > 99 { "99+".to_string() } else { self.count.to_string() };
        let k = 1.0 + 0.35 * (self.pop / POP * std::f32::consts::PI).sin();
        let d = (r[3] * 0.4).clamp(13.0, 22.0);
        let font = d * 0.66;
        let w = (p.measure(m, &n, font, 700, false) + d * 0.5).max(d);
        let inset = (r[3] * 0.07).max(2.0);
        let x = if left { r[0] + inset } else { r[0] + r[2] - inset - w };
        let y = r[1] + inset;
        p.quad(Quad::new(x, y, w, d, [0.04, 0.045, 0.055, 0.86]).radius(d / 2.0).border(1.0, [1.0, 1.0, 1.0, 0.45]).scaled(k).opacity(a));
        let tw = p.measure(m, &n, font, 700, false);
        p.text(m, &n, font, 700, false, x + (w - tw) / 2.0, y + d / 2.0, false, fade(WHITE, a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: [f32; 4] = [100.0, 10.0, 110.0, 40.0];
    const DT: f32 = 1.0 / 60.0;

    /// Steps until it rests; how long it took.
    fn settle(k: &mut Pocket, count: usize) -> f32 {
        let mut t = 0.0;
        while k.step(DT, count, false, (0.0, 0.0), R) {
            t += DT;
            assert!(t < 5.0, "it never rests: the bar would redraw for ever");
        }
        t
    }

    #[test]
    fn nothing_moves_until_files_come_near_and_it_rests_again() {
        let mut k = Pocket::default();
        assert!(!k.step(DT, 0, false, (0.0, 0.0), R), "no file: not one frame");
        assert!(k.hover(Some(((60.0, 30.0), false))));
        settle(&mut k, 0);
        let ajar = k.mouth.v;
        assert!(k.face.v == 1.0 && ajar > 0.2 && ajar < 1.0, "over the bar it shows up, mouth ajar");
        k.hover(Some(((150.0, 30.0), true)));
        settle(&mut k, 0);
        assert_eq!(k.mouth.v, 1.0, "on the button it opens wide");
        k.hover(None);
        settle(&mut k, 0);
        assert_eq!((k.face.v, k.mouth.v), (0.0, 0.0), "gone elsewhere: the picture is back");
    }

    #[test]
    fn it_swallows_then_counts_then_gives_the_picture_back() {
        let mut k = Pocket::default();
        k.hover(Some(((150.0, 30.0), true)));
        settle(&mut k, 0);
        k.eat((150.0, 30.0), 12);
        assert_eq!(k.meal.as_ref().unwrap().sheets, SHEETS, "a big drop is not a long show");
        k.step(DT, 12, false, (0.0, 0.0), R);
        assert_eq!(k.count, 0, "the count waits for the gulp");
        let t = settle(&mut k, 12);
        assert!(t > 1.0 && t < 2.6, "{t}");
        assert_eq!((k.count, k.face.v, k.mouth.v), (12, 0.0, 0.0));
        // Emptied: at once.
        k.step(DT, 0, false, (0.0, 0.0), R);
        assert_eq!(k.count, 0);
    }

    /// The whole meal as SVG frames, to look at: `LUCENT_POCKET_SVG=<file> cargo test -p lucent-app pocket_film -- --ignored`.
    #[test]
    #[ignore]
    fn pocket_film() {
        struct M;
        impl Measure for M {
            fn measure(&mut self, t: &str, s: lucent_render::TextStyle) -> [f32; 2] {
                [t.len() as f32 * s.size * 0.6, s.size * 1.2]
            }
            fn has_icons(&self) -> bool {
                true
            }
        }
        let Ok(path) = std::env::var("LUCENT_POCKET_SVG") else { return };
        let css = |c: Rgba| format!("rgba({:.0},{:.0},{:.0},{:.3})", c[0] * 255.0, c[1] * 255.0, c[2] * 255.0, c[3]);
        let mut out = String::new();
        let mut shot = |k: &Pocket, r: [f32; 4], accent: Rgba, name: &str, at: usize| {
            let mut p = Painter::new(3.0, (320.0, 80.0));
            p.quad(Quad::new(r[0] - 12.0, r[1] - 5.0, r[2] + 24.0, r[3] + 10.0, [0.12, 0.14, 0.2, 1.0]).radius(25.0));
            p.quad(Quad::new(r[0], r[1], r[2], r[3], [0.25, 0.25, 0.5, 1.0]).radius(17.0));
            k.paint(&mut p, &mut M, r, 17.0, accent, 1.0, true);
            let (ox, oy) = ((at % 4) * 330 * 2, (at / 4) * 110 * 2);
            out += &format!("<svg x='{ox}' y='{oy}' width='640' height='200' viewBox='150 0 640 200'><text x='160' y='196' fill='#999' font-size='16'>{name}</text>");
            for (i, q) in p.quads.iter().enumerate() {
                let [x, y, w, h] = q.rect;
                let id = format!("{at}-{i}");
                let rr = q.shape[0].min(w / 2.0).min(h / 2.0).max(0.0);
                let c = q.clip;
                out += &format!("<clipPath id='c{id}'><rect x='{}' y='{}' width='{}' height='{}'/></clipPath><linearGradient id='g{id}' x1='0' y1='0' x2='0' y2='1'>", c[0].max(-999.0), c[1].max(-999.0), (c[2].min(4e3) - c[0].max(-999.0)).max(0.0), (c[3].min(4e3) - c[1].max(-999.0)).max(0.0));
                for s in 0..3 {
                    out += &format!("<stop offset='{}' stop-color='{}'/>", q.stops[s + 1], css(q.fill[s]));
                }
                let b = q.shape[1];
                out += &format!("</linearGradient><g clip-path='url(#c{id})'><rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{rr}' fill='url(#g{id})' opacity='{}' style='filter:blur({}px)'/>", q.shape[3], q.shape[2] / 2.0);
                if b > 0.0 {
                    out += &format!("<rect x='{}' y='{}' width='{}' height='{}' rx='{}' fill='none' stroke='{}' stroke-width='{b}' opacity='{}'/>", x + b / 2.0, y + b / 2.0, (w - b).max(0.0), (h - b).max(0.0), (rr - b / 2.0).max(0.0), css(q.edge[0]), q.shape[3]);
                }
                out += "</g>";
            }
            for t in &p.texts {
                out += &format!("<text x='{}' y='{}' fill='{}' font-size='{}' font-weight='700' font-family='Segoe UI'>{}</text>", t.x, t.y + t.style.size, css(t.color), t.style.size, t.text);
            }
            out += "</svg>";
        };
        let blue = [0.04, 0.52, 1.0, 1.0];
        let r = [100.0, 18.0, 116.0, 42.0];
        let mut k = Pocket::default();
        let mut at = 0;
        let mut add = |k: &Pocket, r, c, n: &str| {
            shot(k, r, c, n, at);
            at += 1;
        };
        k.hover(Some(((40.0, 30.0), false)));
        for _ in 0..4 { k.step(DT, 0, false, (0.0, 0.0), r); }
        add(&k, r, blue, "turning");
        settle(&mut k, 0);
        add(&k, r, blue, "near");
        k.hover(Some(((170.0, 30.0), true)));
        settle(&mut k, 0);
        add(&k, r, blue, "over");
        k.eat((170.0, 34.0), 3);
        for i in 0..120 {
            k.step(DT, 3, false, (0.0, 0.0), r);
            if [6, 14, 20, 28, 34, 38, 42, 48, 56, 70, 96, 104, 119].contains(&i) { add(&k, r, blue, &format!("{:.2}s", i as f32 * DT)); }
        }
        for (c, r, n) in [([0.95, 0.75, 0.2, 1.0], [100.0, 18.0, 42.0, 42.0], "square"), ([0.05, 0.05, 0.06, 1.0], [80.0, 18.0, 160.0, 42.0], "dark"), ([1.0; 4], [100.0, 18.0, 90.0, 42.0], "light"), ([0.9, 0.2, 0.3, 1.0], [100.0, 22.0, 70.0, 30.0], "small")] {
            let mut k = Pocket::default();
            k.hover(Some(((150.0, 30.0), true)));
            settle(&mut k, 0);
            add(&k, r, c, n);
        }
        std::fs::write(path, format!("<svg xmlns='http://www.w3.org/2000/svg' width='1320' height='620' viewBox='0 0 2640 1240'><rect width='2640' height='1240' fill='#444'/>{out}</svg>")).unwrap();
    }

    #[test]
    fn resting_the_pointer_on_a_full_pocket_shows_who_has_the_files() {
        let mut k = Pocket::default();
        for _ in 0..60 {
            k.step(DT, 0, true, (150.0, 30.0), R);
        }
        assert_eq!(k.face.v, 0.0, "empty: the picture stays");
        for _ in 0..90 {
            k.step(DT, 2, true, (150.0, 30.0), R);
        }
        assert_eq!(k.face.v, 1.0);
    }
}
