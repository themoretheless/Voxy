//! Self-written asset pipeline: generational `Handle<T>`, `.pak` archives with CRC-32,
//! readers for `.obj`, `.gltf`, `.png`, `.jpg` and `.wav` (long sounds are read while they play),
//! and `AssetServer` with mtime hot-reload.

mod bones;
mod gltf;
mod handle;
mod image;
mod import;
mod inflate;
mod jpeg;
mod model;
mod obj;
mod pak;
mod png;
mod reader;
mod server;
mod wav;

pub use bones::{Bone, BoundModel, BoundVertex, MAX_BONES};
pub use gltf::{parse_gltf, resolve_uri};
pub use handle::{AssetStorage, Handle};
pub use image::{ImageData, decode_image};
pub use import::{ImportSettings, import_key};
pub use model::*;
pub use obj::parse_obj;
pub use pak::{PakReader, PakWriter, crc32, replace_file};
pub use reader::AssetReader;
pub use server::*;
pub use wav::{AudioClip, WavHeader, encode_wav_adpcm, encode_wav_pcm16, parse_wav};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pak_roundtrip_and_crc_corruption_detection() {
        let mut writer = PakWriter::new();
        writer.add_bytes("scene.v2.json", b"{\"version\":1}".to_vec());
        writer.add_bytes("meshes/tri.obj", b"v 0 0 0\n".to_vec());
        let bytes = writer.write_to_vec();

        let reader = PakReader::from_bytes(bytes.clone()).unwrap();
        assert_eq!(reader.list(), vec!["meshes/tri.obj", "scene.v2.json"]);
        assert_eq!(reader.get("scene.v2.json").unwrap(), b"{\"version\":1}");

        // Flip one payload byte -> CRC mismatch must be detected.
        let mut corrupted = bytes;
        let last = corrupted.len() - 1;
        corrupted[last] ^= 0xFF;
        let bad = PakReader::from_bytes(corrupted).unwrap();
        assert!(bad.get("scene.v2.json").is_err());
    }

    #[test]
    fn obj_parser_handles_quad_fan_and_normals() {
        let src = "\
            v 0 0 0\n\
            v 1 0 0\n\
            v 1 1 0\n\
            v 0 1 0\n\
            vn 0 0 1\n\
            f 1/1/1 2/2/1 3/3/1 4/4/1\n\
        ";
        let mesh = parse_obj(src).unwrap();
        assert_eq!(mesh.indices.len(), 6);
        assert_eq!(mesh.positions.len(), 4);
        assert_eq!(mesh.normals[0], [0.0, 0.0, 1.0]);

        // Negative indices + auto flat normal fallback.
        let src2 = "v 0 0 0\nv 2 0 0\nv 0 2 0\nf -3 -2 -1\n";
        let mesh2 = parse_obj(src2).unwrap();
        assert_eq!(mesh2.indices.len(), 3);
        assert_eq!(mesh2.normals[0], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn wav_pcm16_roundtrip() {
        let orig = AudioClip {
            sample_rate: 44100,
            channels: 1,
            samples: vec![0.0, 0.5, -0.5, 0.25],
        };
        let bytes = encode_wav_pcm16(&orig);
        let decoded = parse_wav(&bytes).unwrap();
        assert_eq!(decoded.sample_rate, 44100);
        assert_eq!(decoded.channels, 1);
        assert_eq!(decoded.samples.len(), 4);
        assert!((decoded.samples[1] - 0.5).abs() < 0.002);
    }

    #[test]
    fn asset_server_loads_from_pak_and_handles_generations() {
        let mut writer = PakWriter::new();
        writer.add_bytes("tri.obj", b"v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n".to_vec());
        let reader = PakReader::from_bytes(writer.write_to_vec()).unwrap();
        let mut server = AssetServer::new(Box::new(PakSource::from_reader(reader)));
        let h = server.load_model("tri.obj").unwrap();
        let model = server.models.get(h).unwrap();
        assert_eq!(model.parts[0].mesh.indices.len(), 3);
        assert!(server.models.remove(h).is_some());
        assert!(server.models.get(h).is_none());
    }
}
