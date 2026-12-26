//! Compiled by benchmark_linear.py against both snapshots of the same solver.
use std::{hint::black_box, time::Instant};

macro_rules! runner {
    ($name:ident, $physics:ident) => {
        fn $name(case: &str, batch: usize) -> (f64, Vec<u64>) {
            use $physics::{
                capsule_3d::CapsuleBody3D,
                linear_3d::{Bodies, Compound, Statics, step},
                rigid_2d::{Body2D, StaticBox2D, step_bodies_2d_ccd},
                rigid_3d::{Body3D, StaticBox3D},
                sphere_3d::SphereBody3D,
            };
            let mut boxes = vec![];
            let mut spheres = vec![];
            let mut pills = vec![];
            let mut flat = vec![];
            let mut groups = vec![];
            let mut fixed =
                vec![StaticBox3D::new([0., -0.5, 0.], [16., 0.5, 10.], 0., 0.).unwrap()];
            let ground = [StaticBox2D::new([0., -0.5], [16., 0.5], 0., 0.).unwrap()];
            let mut gravity = [0., -9.81, 0.];
            let ticks = match case {
                "fall" => {
                    // Same units, surfaces, gravity and ticks as test_dynamics_desktop.objects.
                    boxes.push(Body3D::new([-2., 3., 0.], [0.5; 3], 1., 0., 0.5).unwrap());
                    spheres.push(SphereBody3D::new([0., 3., 0.], 0.5, 1., 0., 0.5).unwrap());
                    pills.push(CapsuleBody3D::new([2., 3., 0.], 0.25, 0.5, 1., 0., 0.5).unwrap());
                    flat.push(Body2D::new([4., 3.], [0.5; 2], 1., 0., 0.5).unwrap());
                    100
                }
                "scatter" => {
                    for i in 0..512 {
                        let p = [1.5 * f64::from(i % 32), 8., 1.5 * f64::from(i / 32)];
                        let mut ball = SphereBody3D::new(p, 0.25, 1., 0., 0.5).unwrap();
                        ball.velocity[0] = 2.;
                        spheres.push(ball);
                    }
                    8
                }
                "slide" => {
                    for i in 0..256 {
                        let p = [f64::from(i % 16) - 8., 0.25, f64::from(i / 16) - 8.];
                        let mut b = Body3D::new(p, [0.25; 3], 1., 0., 0.).unwrap();
                        b.velocity[0] = 0.75;
                        boxes.push(b);
                    }
                    8
                }
                "compound" => {
                    for i in 0..8 {
                        let c = [0., 1. + f64::from(i) * 0.125, 0.];
                        boxes.push(
                            Body3D::new([c[0] - 0.375, c[1], 0.], [0.25; 3], 0.5, 0., 0.5).unwrap(),
                        );
                        boxes.push(
                            Body3D::new([c[0] + 0.375, c[1], 0.], [0.25; 3], 0.5, 0., 0.5).unwrap(),
                        );
                        // Separate lanes, two contacts per owner.
                        for b in boxes.iter_mut().rev().take(2) {
                            b.center[2] = f64::from(i) - 4.;
                        }
                    }
                    64
                }
                "bounce" => {
                    gravity = [0.; 3];
                    fixed = [-2., 2.]
                        .map(|x| StaticBox3D::new([x, 0., 0.], [0.5, 10., 10.], 1., 0.).unwrap())
                        .to_vec();
                    for y in [-4., -2., 0., 2., 4.] {
                        let mut b = SphereBody3D::new([0., y, 0.], 0.5, 1., 1., 0.).unwrap();
                        b.velocity[0] = 120.;
                        spheres.push(b);
                    }
                    24
                }
                "stack" => {
                    for i in 0..5 {
                        boxes.push(
                            Body3D::new(
                                [0., 0.5 + f64::from(i), 0.],
                                [0.5; 3],
                                1. + 0.1 * f64::from(i),
                                0.,
                                0.6,
                            )
                            .unwrap(),
                        );
                    }
                    boxes[4].velocity[0] = 0.1;
                    spheres.push(SphereBody3D::new([0., 5.5, 0.], 0.5, 0.25, 0., 0.4).unwrap());
                    64
                }
                _ => unreachable!(),
            };
            let pairs: Vec<_> = (0..8).map(|i| [2 * i, 2 * i + 1]).collect();
            if case == "compound" {
                for indices in &pairs {
                    groups.push(Compound {
                        parts: indices,
                        offsets: &[[-0.375, 0., 0.], [0.375, 0., 0.]],
                    });
                }
            }
            let mut sample = (boxes.clone(), spheres.clone(), pills.clone(), flat.clone());
            let mut trace = Vec::new();
            let mut run = |capture: bool| {
                let (x, y, z, w) = &mut sample;
                x.clone_from(&boxes);
                y.clone_from(&spheres);
                z.clone_from(&pills);
                w.clone_from(&flat);
                for _ in 0..ticks {
                    step(
                        Bodies {
                            boxes: x,
                            spheres: y,
                            capsules: z,
                            compounds: &groups,
                        },
                        Statics {
                            boxes: &fixed,
                            ..Statics::default()
                        },
                        gravity,
                        1. / 60.,
                        8,
                    )
                    .unwrap();
                    if !w.is_empty() {
                        step_bodies_2d_ccd(w, &ground, [0., -9.81], 1. / 60., 8).unwrap();
                    }
                    if capture {
                        macro_rules! save {
                            ($values:expr) => {
                                for b in $values.iter() {
                                    trace.extend(b.center.map(f64::to_bits));
                                    trace.extend(b.velocity.map(f64::to_bits));
                                    trace.push(u64::from(b.sleeping));
                                }
                            };
                        }
                        save!(x);
                        save!(y);
                        save!(z);
                        save!(w);
                    }
                    black_box((&x, &y, &z, &w));
                }
            };
            let start = Instant::now();
            for _ in 0..batch {
                run(false);
            }
            let elapsed = start.elapsed().as_secs_f64();
            run(true);
            (elapsed, trace)
        }
    };
}

runner!(base, before);
runner!(new, after);

fn main() {
    let scale: usize = std::env::args().nth(2).unwrap().parse().unwrap();
    let pairs: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    for (case, batch) in [
        ("fall", 48),
        ("scatter", 2),
        ("compound", 8),
        ("bounce", 24),
        ("slide", 2),
        ("stack", 12),
    ] {
        let batch = batch * scale;
        let reference = base(case, 1).1;
        let data = reference
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        std::fs::write(format!("{case}.bin"), data).unwrap();
        for n in 0..pairs + 2 {
            let (a, b) = if n % 2 == 0 {
                (base(case, batch), new(case, batch))
            } else {
                let b = new(case, batch);
                (base(case, batch), b)
            };
            assert_eq!(a.1, reference);
            assert_eq!(b.1, reference);
            println!("{case}\t{n}\t{:.9}\t{:.9}\t{batch}", a.0, b.0);
        }
    }
}
