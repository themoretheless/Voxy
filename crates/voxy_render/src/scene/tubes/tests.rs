use super::*;
use crate::{SceneMesh, SceneProjection, SceneRenderer};

fn indices(strands: &[&[u32]], n: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for stations in strands {
        for fibre in 0..n {
            for span in stations.windows(2) {
                let first = 3 + (span[0] * n + fibre) * 4;
                let last = 3 + (span[1] * n + fibre) * 4;
                for i in 0..4 {
                    let j = (i + 1) % 4;
                    out.extend([
                        first + i,
                        first + j,
                        last + j,
                        first + i,
                        last + j,
                        last + i,
                    ]);
                }
            }
        }
    }
    out
}
fn fixture() -> FiberSurfaceInput {
    let frames: [FiberSurfaceFrame; 7] = std::array::from_fn(|i| FiberSurfaceFrame {
        position_arc: [
            if i < 4 { 0. } else { 0.8 },
            (i as f32 - 3.) * 0.05,
            0.,
            if i < 4 {
                i as f32 / 3.
            } else {
                (i - 4) as f32 / 2.
            },
        ],
        u_red: [1., 0., 0., 1.],
        v_green: [0., 1., 0., 1.],
        w_blue: [0., 0., 1., 1.],
    });
    let mut offsets = vec![[0., 0., 0., 1.]; 3 * frames.len()];
    offsets[3 + 2][0] = 0.03;
    FiberSurfaceInput::new(&frames, 3, &offsets, 0.0001, 0.4).unwrap()
}
#[test]
fn refuse_cross_guide_or_malformed_topology() {
    let input = fixture();
    let guides = source_guides(input.frames()).unwrap();
    let matches = |s: &[u32]| expand::matches_source(&guides, 3, 3, s);
    let mut full = indices(&[&[0, 1, 2, 3], &[4, 5, 6]], 3);
    assert!(matches(&full));
    full[1] += 4;
    assert!(!matches(&full));
    assert!(!matches(&indices(&[&[0, 1, 2, 4], &[4, 5, 6]], 3)));
    let mut frames = input.frames().to_vec();
    frames[3].position_arc[3] = 0.99;
    assert!(source_guides(&frames).is_none());
    assert!(source_guides(&frames[..3]).is_none());
}
#[test]
#[ignore = "requires a compute-capable adapter"]
fn tube_gpu_rebuilds_order_after_pose_and_camera_changes() {
    let instance = crate::GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let input = fixture();
    let full = indices(&[&[0, 1, 2, 3], &[4, 5, 6]], 3);
    let v = SceneMesh::quad([0.5; 4]).vertices()[0];
    let mesh = SceneMesh::new(vec![v; 3 + input.vertex_count() as usize], full.clone()).unwrap();
    let mut geometry = renderer
        .upload_mesh_buffer_batch(
            &device,
            &mesh,
            &[mesh.indices()],
            [
                wgpu::BufferUsages::empty(),
                wgpu::BufferUsages::empty(),
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            ],
            &[],
        )
        .unwrap()
        .geometries
        .remove(0);
    geometry.update_index_partition(&queue, &full).unwrap();
    let mut view = pollster::block_on(SceneTubeView::new(
        &device,
        &mut geometry,
        &input,
        3,
        Mat4::IDENTITY,
    ))
    .unwrap();
    assert!(view.links.is_some());
    let mut check = |view: &mut SceneTubeView, span: f32, x: f32, expected: &[u32]| {
        let camera = SceneCamera {
            eye: Vec3::new(x, 0., 1.),
            target: Vec3::new(x, 0., 0.),
            up: Vec3::Y,
            projection: SceneProjection::Orthographic {
                left: -span,
                right: span,
                bottom: -span,
                top: span,
                near: 0.01,
                far: 10.,
            },
        };
        let visible = view
            .select(&queue, &mut geometry, camera, Mat4::IDENTITY, [500; 2])
            .unwrap();
        assert_eq!(visible, !expected.is_empty());
        if !visible {
            return;
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        view.encode(&mut encoder);
        queue.submit([encoder.finish()]);
        assert_eq!(geometry.index_count() as usize, expected.len());
        let (tx, rx) = std::sync::mpsc::channel();
        wgpu::util::DownloadBuffer::read_buffer(
            &device,
            &queue,
            &geometry.indices.slice(..),
            move |r| tx.send(r).unwrap(),
        );
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = rx.recv().unwrap().unwrap();
        assert_eq!(
            &bytes[..std::mem::size_of_val(expected)],
            bytemuck::cast_slice::<_, u8>(expected)
        );
    };
    // Vary the zoom and pan with no new pose. One outlying follower keeps
    // the first guide from collapsing to a single link.
    check(&mut view, 0.4, 0., &indices(&[&[0, 1, 2, 3]], 3));
    check(&mut view, 1., 0., &indices(&[&[0, 1, 2, 3], &[4, 6]], 3));
    check(&mut view, 20., 0., &indices(&[&[0, 3], &[4, 6]], 3));
    check(&mut view, 1., 10., &[]);
    let mut frames = input.frames().to_vec();
    frames[5].position_arc[0] += 0.12;
    view.refresh(&frames, Mat4::IDENTITY).unwrap();
    check(&mut view, 1., 0., &full);
    // Returning to a CPU partition, including the empty one, must not
    // mistake a missing mirror for a matching empty cache entry.
    geometry.update_index_partition(&queue, &[]).unwrap();
    assert_eq!(geometry.index_count(), 0);
    assert!(pollster::block_on(scope.pop()).is_none());
}
