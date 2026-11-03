//! The cube as triangles: 26 near-black cubie bodies and 54 stickers, the
//! turning layer swung by the turn in progress, seen from an orbiting
//! camera, lit by one light. Also works out which turn a mouse drag on a
//! sticker means.

use crate::cube::{Axis, Cube, Move, V3};
use crate::raster::{Canvas, Mat3, Projection, Tri, Vec3};

const BODY: [f32; 3] = [18.0, 18.0, 22.0];
const BODY_HALF: f32 = 0.49;
const STICKER_HALF: f32 = 0.42;
const STICKER_LIFT: f32 = 0.505;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}

impl Camera {
    pub const HOME: Camera = Camera { yaw: -0.62, pitch: 0.5, zoom: 1.0 };

    pub fn rotation(&self) -> Mat3 {
        Mat3::rot_y(self.yaw).then(Mat3::rot_x(self.pitch))
    }
}

/// A turn on its way: the move and how far it has got, 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Turning {
    pub m: Move,
    pub t: f32,
}

fn v(p: V3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}

fn axis_rot(a: Axis, angle: f32) -> Mat3 {
    match a {
        Axis::X => Mat3::rot_x(angle),
        Axis::Y => Mat3::rot_y(angle),
        Axis::Z => Mat3::rot_z(angle),
    }
}

/// The two unit directions spanning a face with normal `n`.
fn tangents(n: V3) -> (Vec3, Vec3) {
    match (n.x, n.y, n.z) {
        (0, 0, _) => (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)),
        (0, _, 0) => (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
        _ => (Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 0.0, 1.0)),
    }
}

pub struct Scene {
    pub proj: Projection,
    pub view: Mat3,
}

impl Scene {
    /// Sizes the picture to a canvas of `w` x `h` output pixels whose pixels
    /// are `y_scale` times as wide as tall.
    pub fn new(cam: &Camera, w: usize, h: usize, y_scale: f32) -> Scene {
        let dist = 9.0;
        // the cube's corners reach about 2.6 from the centre: fit that
        let radius = 2.6;
        let fit = (w as f32).min(h as f32 / y_scale) * 0.46;
        let focal = fit * (dist - radius) / radius * cam.zoom;
        Scene { proj: Projection { dist, focal, cx: w as f32 / 2.0, cy: h as f32 / 2.0, y_scale }, view: cam.rotation() }
    }

    fn light(&self, normal_view: Vec3, rgb: [f32; 3]) -> [f32; 3] {
        let l = Vec3::new(-0.35, 0.55, 0.75).norm();
        let k = 0.5 + 0.55 * normal_view.dot(l).max(0.0);
        [rgb[0] * k, rgb[1] * k, rgb[2] * k]
    }

    /// Two triangles for a square at `centre` spanning `a` and `b` (half
    /// sizes included), facing `normal`; skipped when it faces away.
    fn quad(&self, out: &mut Vec<Tri>, centre: Vec3, a: Vec3, b: Vec3, normal: Vec3, rgb: [f32; 3], pick: u16) {
        let n = self.view.mul(normal);
        let c = self.view.mul(centre);
        // facing the camera, which sits at (0, 0, dist) in view space
        if n.dot(Vec3::new(0.0, 0.0, self.proj.dist).sub(c)) <= 0.0 {
            return;
        }
        let (a, b) = (self.view.mul(a), self.view.mul(b));
        let p = [c.sub(a).sub(b), c.add(a).sub(b), c.add(a).add(b), c.sub(a).add(b)];
        let rgb = self.light(n, rgb);
        out.push(Tri { v: [p[0], p[1], p[2]], rgb, pick });
        out.push(Tri { v: [p[0], p[2], p[3]], rgb, pick });
    }

    pub fn triangles(&self, cube: &Cube, turning: Option<Turning>) -> Vec<Tri> {
        let swing = |p: V3| -> Mat3 {
            match turning {
                Some(tu) if tu.m.includes(p) => {
                    let e = tu.t * tu.t * (3.0 - 2.0 * tu.t);
                    axis_rot(tu.m.axis, tu.m.quarters as f32 * e * std::f32::consts::FRAC_PI_2)
                }
                _ => Mat3::IDENTITY,
            }
        };
        let mut out = Vec::with_capacity(26 * 12 + 54 * 2);
        for x in -1..=1i8 {
            for y in -1..=1i8 {
                for z in -1..=1i8 {
                    let p = V3::new(x, y, z);
                    if p == V3::new(0, 0, 0) {
                        continue;
                    }
                    let r = swing(p);
                    let centre = r.mul(v(p));
                    for axis in Axis::ALL {
                        for sign in [-1i8, 1] {
                            let n = V3::new(0, 0, 0);
                            let n = match axis {
                                Axis::X => V3 { x: sign, ..n },
                                Axis::Y => V3 { y: sign, ..n },
                                Axis::Z => V3 { z: sign, ..n },
                            };
                            let (a, b) = tangents(n);
                            let nn = r.mul(v(n));
                            self.quad(&mut out, centre.add(nn.scale(BODY_HALF)), r.mul(a.scale(BODY_HALF)), r.mul(b.scale(BODY_HALF)), nn, BODY, 0);
                        }
                    }
                }
            }
        }
        for (i, s) in cube.stickers.iter().enumerate() {
            let r = swing(s.pos);
            let n = r.mul(v(s.normal));
            let centre = r.mul(v(s.pos)).add(n.scale(STICKER_LIFT));
            let (a, b) = tangents(s.normal);
            self.quad(&mut out, centre, r.mul(a.scale(STICKER_HALF)), r.mul(b.scale(STICKER_HALF)), n, s.colour.rgb(), i as u16 + 1);
        }
        out
    }

    pub fn draw(&self, canvas: &mut Canvas, cube: &Cube, turning: Option<Turning>) {
        canvas.clear([20.0, 24.0, 28.0], [6.0, 8.0, 10.0]);
        for t in self.triangles(cube, turning) {
            canvas.draw(&self.proj, &t);
        }
    }

    /// The turn a drag of (dx, dy) output pixels means, starting on sticker
    /// `index`: the layer through that sticker, about whichever axis along
    /// the face moves the sticker most nearly the way the drag went.
    pub fn drag_turn(&self, cube: &Cube, index: usize, dx: f32, dy: f32) -> Option<Move> {
        let s = cube.stickers.get(index)?;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-3 {
            return None;
        }
        let at = v(s.pos).add(v(s.normal).scale(0.5));
        let mut best: Option<(f32, Move)> = None;
        for axis in Axis::ALL {
            if s.normal.get(axis) != 0 {
                continue;
            }
            // a +90 degree turn about `axis` moves the sticker along the
            // face, in the direction axis x normal (only the motion along the
            // face: a corner sticker also swings toward or away from the
            // viewer, which seen from above looks like up or down and would
            // pick the wrong layer)
            let vel = v(axis.unit()).cross(v(s.normal));
            let (sx, sy) = self.proj.screen_dir(self.view.mul(at), self.view.mul(vel));
            let sl = (sx * sx + sy * sy).sqrt();
            if sl < 1e-4 {
                continue;
            }
            let along = (sx * dx + sy * dy) / (sl * len);
            let layer = s.pos.get(axis);
            let mut layers = [false; 3];
            layers[(layer + 1) as usize] = true;
            let m = Move { axis, layers, quarters: if along >= 0.0 { 1 } else { -1 } };
            if best.is_none_or(|(b, _)| along.abs() > b) {
                best = Some((along.abs(), m));
            }
        }
        best.filter(|(score, _)| *score > 0.5).map(|(_, m)| m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        Scene::new(&Camera { yaw: 0.0, pitch: 0.0, zoom: 1.0 }, 100, 100, 1.0)
    }

    /// The index of the sticker at `pos` facing `normal`.
    fn sticker(cube: &Cube, pos: V3, normal: V3) -> usize {
        cube.stickers.iter().position(|s| s.pos == pos && s.normal == normal).unwrap()
    }

    #[test]
    fn dragging_the_front_right_column_up_is_r() {
        let cube = Cube::solved();
        let i = sticker(&cube, V3::new(1, 0, 1), V3::new(0, 0, 1));
        let m = scene().drag_turn(&cube, i, 0.0, -10.0).unwrap();
        assert_eq!(m.name(), "R");
    }

    #[test]
    fn dragging_the_front_top_row_left_is_u() {
        let cube = Cube::solved();
        let i = sticker(&cube, V3::new(0, 1, 1), V3::new(0, 0, 1));
        let m = scene().drag_turn(&cube, i, -10.0, 0.0).unwrap();
        assert_eq!(m.name(), "U");
    }

    #[test]
    fn dragging_the_middle_column_down_is_m() {
        let cube = Cube::solved();
        let i = sticker(&cube, V3::new(0, 0, 1), V3::new(0, 0, 1));
        let m = scene().drag_turn(&cube, i, 0.0, 10.0).unwrap();
        assert_eq!(m.name(), "M");
    }

    #[test]
    fn dragging_a_corner_up_turns_its_column_from_any_view() {
        // the front's bottom-left corner, dragged up, is L' (the left column
        // goes up), with the camera above and to the side as at the start
        let cube = Cube::solved();
        let sc = Scene::new(&Camera::HOME, 100, 100, 1.0);
        let i = sticker(&cube, V3::new(-1, -1, 1), V3::new(0, 0, 1));
        // up the screen along the face's left edge, as it is drawn
        let up = sc.proj.screen_dir(sc.view.mul(Vec3::new(-1.0, -1.0, 1.5)), sc.view.mul(Vec3::new(0.0, 1.0, 0.0)));
        let m = sc.drag_turn(&cube, i, up.0 * 100.0, up.1 * 100.0).unwrap();
        assert_eq!(m.name(), "L'");
    }

    #[test]
    fn the_front_centre_is_what_the_mouse_finds_in_the_middle() {
        let cube = Cube::solved();
        let sc = scene();
        let mut c = Canvas::new(100, 100);
        sc.draw(&mut c, &cube, None);
        let i = sticker(&cube, V3::new(0, 0, 1), V3::new(0, 0, 1));
        assert_eq!(c.pick_at(50, 50), i as u16 + 1);
        assert_eq!(c.pick_at(1, 1), 0);
    }
}
