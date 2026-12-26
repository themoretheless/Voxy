//! Random solids on a coarse grid, so that sides, edges and corners often
//! coincide. The volumes of a union, a cut and a common part must add up.

use voxy_cad::{Axis, Model, Profile, Solid};

struct Random(u64);

impl Random {
    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % end
    }

    fn size(&mut self) -> f64 {
        (self.below(4) + 1) as f64 * 2.0
    }

    fn solid(&mut self) -> Solid {
        let solid = match self.below(6) {
            0..=2 => Solid::block([self.size(), self.size(), self.size()], 0.0),
            3 => Solid::cylinder(self.size() / 2.0, self.size()),
            4 => Solid::cone(self.size() / 2.0, 0.0, self.size()),
            _ => Solid::extrude(
                &Profile::polygon(vec![
                    [0.0, 0.0],
                    [6.0, 0.0],
                    [6.0, 2.0],
                    [2.0, 2.0],
                    [2.0, 6.0],
                    [0.0, 6.0],
                ])
                .unwrap(),
                self.size(),
            ),
        }
        .unwrap();
        let axis = [Axis::X, Axis::Y, Axis::Z][self.below(3) as usize];
        // Mostly quarter turns, sometimes any angle.
        let angle = if self.below(4) == 0 {
            self.below(360) as f64 + 0.37
        } else {
            self.below(4) as f64 * 90.0
        };
        let by = std::array::from_fn(|_| self.below(5) as f64 - 2.0);
        solid.turned(axis, angle).moved(by)
    }
}

fn build(solid: &Solid) -> Model {
    let model = solid.build().unwrap();
    assert!(model.is_closed());
    model
}

#[test]
fn volumes_add_up() {
    let count = std::env::var("VOXY_CAD_ROUNDS").map_or(150, |n| n.parse().unwrap());
    for round in 1..=count {
        let mut random = Random(0x9e37_79b9_7f4a_7c15_u64.wrapping_mul(round));
        let volume = |solid: voxy_cad::Result<Solid>| build(&solid.unwrap()).volume();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let [a, b, c] = std::array::from_fn(|_| random.solid());
            let ab = vec![a.clone(), b.clone()];
            let all = vec![a.clone(), b.clone(), c.clone()];
            let (whole, common) = (volume(Solid::join(ab.clone())), volume(Solid::common(ab)));
            let near = |x: f64, y: f64| assert!((x - y).abs() < 1e-3, "{x} is not {y}");
            let (va, vb) = (volume(Ok(a.clone())), volume(Ok(b.clone())));
            near(whole + common, va + vb);
            near(volume(Ok(a.clone().cut(vec![b.clone()]))), va - common);
            // Three at once, compared with sums over pairs.
            let pair = |x: &Solid, y: &Solid| volume(Solid::common(vec![x.clone(), y.clone()]));
            let vc = volume(Ok(c.clone()));
            let middle = volume(Solid::common(all.clone()));
            let sum = va + vb + vc - common - pair(&a, &c) - pair(&b, &c) + middle;
            near(volume(Solid::join(all)), sum);
            // A nested expression against the same one written differently.
            let left = a.clone().cut(vec![b.clone()]).cut(vec![c.clone()]);
            let right = a.cut(vec![Solid::join(vec![b, c]).unwrap()]);
            near(volume(Ok(left)), volume(Ok(right)));
        }));
        assert!(result.is_ok(), "round {round} failed");
    }
}
