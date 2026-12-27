//! Sound files: formats, damage, and reading piece by piece.

use std::fs;
use v2_assets::{
    AssetReader, AssetServer, AssetSource, AudioClip, FilesystemSource, PakReader, PakSource,
    PakWriter, WavHeader, WavStream, encode_wav_adpcm, encode_wav_pcm16, parse_wav,
};

// Mono and stereo, made by another program and decoded by it again.
const FILE_1: [u8; 158] = [
    82, 73, 70, 70, 150, 0, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 20, 0, 0, 0, 17, 0, 1, 0, 64,
    31, 0, 0, 139, 17, 0, 0, 32, 0, 4, 0, 2, 0, 57, 0, 102, 97, 99, 116, 4, 0, 0, 0, 114, 0, 0, 0,
    76, 73, 83, 84, 26, 0, 0, 0, 73, 78, 70, 79, 73, 83, 70, 84, 14, 0, 0, 0, 76, 97, 118, 102, 54,
    51, 46, 49, 54, 46, 49, 48, 48, 0, 100, 97, 116, 97, 64, 0, 0, 0, 0, 0, 0, 0, 119, 119, 119,
    119, 206, 154, 9, 49, 68, 115, 9, 144, 169, 170, 170, 136, 34, 53, 51, 2, 160, 204, 172, 155,
    9, 50, 68, 51, 238, 26, 61, 0, 129, 202, 203, 172, 137, 40, 67, 67, 19, 129, 202, 203, 187,
    154, 48, 99, 67, 18, 128, 185, 189, 171, 154, 48, 68, 67, 34, 128,
];
const DECODED_1: [i16; 114] = [
    0, 11, 41, 104, 240, 533, 1164, 2521, 5431, 26, -6604, -11061, -13492, -15701, -15032, -13207,
    -9333, -4804, 675, 5831, 15876, 11570, 12875, 14061, 10826, 7885, 3428, -624, -4307, -7655,
    -10698, -11251, -11754, -9467, -7389, -3231, 643, 4165, 7367, 9445, 9823, 10166, 8605, 6049,
    2957, -785, -3301, -6503, -7749, -8883, -8540, -6979, -4991, -2667, 144, 2790, 5194, 6894,
    7830, 7546, 6255, 4143, 2155, -169, -2980, -4870, -5900, -6212, -6496, -5205, -3563, -1643,
    164, 2276, 4264, 5038, 5741, 5528, 4558, 2971, 1479, -267, -1909, -3401, -4371, -4899, -4739,
    -3720, -2793, -1229, 263, 2009, 3182, 3821, 4015, 3839, 3359, 2340, 883, -475, -1708, -2509,
    -3237, -3634, -3514, -2748, -1853, -770, 249, 1441, 2242, 2970, 3102, 2982,
];
const FILE_2: [u8; 222] = [
    82, 73, 70, 70, 214, 0, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 20, 0, 0, 0, 17, 0, 2, 0, 64,
    31, 0, 0, 22, 35, 0, 0, 64, 0, 4, 0, 2, 0, 57, 0, 102, 97, 99, 116, 4, 0, 0, 0, 114, 0, 0, 0,
    76, 73, 83, 84, 26, 0, 0, 0, 73, 78, 70, 79, 73, 83, 70, 84, 14, 0, 0, 0, 76, 97, 118, 102, 54,
    51, 46, 49, 54, 46, 49, 48, 48, 0, 100, 97, 116, 97, 128, 0, 0, 0, 0, 0, 0, 0, 189, 65, 0, 0,
    119, 119, 119, 119, 119, 241, 255, 255, 206, 154, 9, 49, 255, 175, 17, 33, 68, 115, 9, 144, 18,
    80, 140, 154, 169, 170, 170, 136, 154, 137, 24, 49, 34, 53, 51, 2, 52, 34, 129, 185, 160, 204,
    172, 155, 189, 172, 154, 16, 9, 50, 68, 51, 83, 51, 35, 1, 238, 26, 61, 0, 19, 26, 58, 0, 129,
    202, 203, 172, 219, 188, 170, 9, 137, 40, 67, 67, 65, 67, 36, 17, 19, 129, 202, 203, 152, 203,
    172, 171, 187, 154, 48, 99, 8, 49, 53, 36, 67, 18, 128, 185, 2, 160, 203, 188, 189, 171, 154,
    48, 171, 8, 65, 52, 68, 67, 34, 128, 36, 17, 152, 188,
];
const DECODED_2: [i16; 228] = [
    0, 16829, 11, 16840, 41, 16870, 104, 16882, 240, 16826, 533, 16703, 1164, 16437, 2521, 15863,
    5431, 14630, 26, 11986, -6604, 6316, -11061, -5841, -13492, -14527, -15701, -9790, -15032,
    -5484, -13207, -1569, -9333, 4363, -4804, 9756, 675, 12697, 5831, 13588, 15876, 22503, 11570,
    11824, 12875, 10389, 14061, 3863, 10826, 304, 7885, -5089, 3428, -8030, -624, -10704, -4307,
    -11514, -7655, -12250, -10698, -10242, -11251, -8417, -11754, -4543, -9467, -14, -7389, 4246,
    -3231, 7013, 643, 9529, 4165, 10901, 7367, 10486, 9445, 9352, 9823, 6948, 10166, 3513, 8605,
    311, 6049, -3431, 2957, -5947, -785, -8234, -3301, -9480, -6503, -9102, -7749, -8072, -8883,
    -5887, -8540, -2763, -6979, 146, -4991, 2792, -2667, 5196, 144, 6757, 2790, 7609, 5194, 7867,
    6894, 6675, 7830, 5033, 7546, 2687, 6255, -124, 4143, -2770, 2155, -4487, -169, -6048, -2980,
    -6900, -4870, -6642, -5900, -5939, -6212, -4019, -6496, -2212, -5205, -100, -3563, 2456, -1643,
    4173, 164, 5109, 2276, 5961, 4264, 5703, 5038, 5000, 5741, 3508, 5528, 1762, 4558, -350, 2971,
    -1770, 1479, -3577, -267, -4750, -1909, -4963, -3401, -4769, -4371, -4241, -4899, -3120, -4739,
    -1518, -3720, -26, -2793, 1720, -1229, 2893, 263, 3959, 2009, 4153, 3182, 4329, 3821, 3528,
    4015, 2509, 3839, 1317, 3359, -125, 2340, -1483, 883, -2716, -475, -3517, -1708, -3662, -2509,
    -3530, -3237, -3170, -3634, -2185, -3514, -993, -2748, 128, -1853, 1439, -770, 2320, 249, 2800,
    1441, 3236, 2242, 3104, 2970, 2744, 3102, 1759, 2982, 832,
];

fn stream(bytes: Vec<u8>) -> WavStream {
    WavStream::new(AssetReader::from_bytes(bytes)).unwrap()
}

fn wave(frames: usize, channels: u16) -> AudioClip {
    let sample = |i: usize| (i as f32 * 0.05).sin() * 0.7;
    AudioClip {
        sample_rate: 22_050,
        channels,
        samples: (0..frames * channels as usize).map(sample).collect(),
    }
}

#[test]
fn adpcm_decodes_reference_vector() {
    for (file, expected) in [(&FILE_1[..], &DECODED_1[..]), (&FILE_2, &DECODED_2)] {
        let clip = parse_wav(file).unwrap();
        let samples: Vec<i16> = clip.samples.iter().map(|x| (x * 32768.0) as i16).collect();
        assert_eq!(samples, expected);
    }
}

#[test]
fn adpcm_is_small_and_close() {
    for channels in [1, 2] {
        let clip = wave(5_000, channels);
        let file = encode_wav_adpcm(&clip);
        assert!(file.len() < 5_000 * channels as usize * 2 / 3);
        let decoded = parse_wav(&file).unwrap();
        assert_eq!(decoded.samples.len(), clip.samples.len());
        for (a, b) in decoded.samples.iter().zip(&clip.samples) {
            assert!((a - b).abs() < 0.03, "{a} {b}");
        }
    }
}

#[test]
fn pieces_make_up_the_whole() {
    for file in [
        encode_wav_pcm16(&wave(5_000, 1)),
        encode_wav_adpcm(&wave(5_000, 2)),
    ] {
        let sound = stream(file);
        let whole = sound.load().unwrap();
        for size in [1, 700, 9_000] {
            let mut pieces = Vec::new();
            while pieces.len() < whole.samples.len() {
                let at = pieces.len() / whole.channels as usize;
                let piece = sound.decode(at, size).unwrap();
                assert!(!piece.is_empty());
                pieces.extend(piece);
            }
            assert!(pieces == whole.samples, "{size}");
        }
    }
}

#[test]
fn bad_header_is_an_error() {
    let good = encode_wav_adpcm(&wave(3_000, 1));
    let read = |bytes: Vec<u8>| WavHeader::read(&AssetReader::from_bytes(bytes));
    assert!(read(good.clone()).is_ok());
    for len in 0..good.len().min(60) {
        assert!(read(good[..len].to_vec()).is_err(), "{len}");
    }
    // Each number of the header set to nonsense must not bring anybody down.
    for at in 0..60 {
        for value in [0, 1, 0x7F, 0xFF] {
            let mut bad = good.clone();
            bad[at] = value;
            if let Ok(sound) = WavStream::new(AssetReader::from_bytes(bad)) {
                let _ = sound.decode(0, 100);
            }
        }
    }
    // Asking for more than there is, or behind the end, takes no memory for it.
    let short = WavStream::new(AssetReader::from_bytes(good.clone())).unwrap();
    assert_eq!(short.decode(0, usize::MAX).unwrap().len(), 3_000);
    assert!(short.decode(3_000, 10).unwrap().is_empty());
    assert!(short.decode(9_000, 10).unwrap().is_empty());
    let mut unknown = good;
    unknown[20] = 0x55;
    assert!(
        read(unknown).unwrap_err().contains("85"),
        "names the format"
    );
}

#[test]
fn an_archive_is_read_from_the_disk_when_needed() {
    let path = std::env::temp_dir().join(format!("voxy_v2_sounds_{}.pak", std::process::id()));
    let file = encode_wav_pcm16(&wave(50_000, 1));
    let mut writer = PakWriter::new();
    writer.add_bytes("assets/long.wav", file.clone());
    writer.add_bytes("other", vec![7; 100]);
    writer.write_to_file(&path).unwrap();

    let reader = PakReader::open(&path).unwrap();
    reader.verify().unwrap();
    let source = PakSource::with_prefix(reader, "assets/");
    assert!(source.read_bytes("long.wav").unwrap() == file);
    assert!(source.open("other").is_err());
    let sound = WavStream::new(source.open("long.wav").unwrap()).unwrap();
    let expected = parse_wav(&file).unwrap().samples;
    // Another build of the game takes its place while the sound plays.
    writer.add_bytes("assets/long.wav", vec![0; 10]);
    writer.write_to_file(&path).unwrap();
    assert!(sound.decode(20_000, 500).unwrap() == expected[20_000..20_500]);

    // One wrong byte anywhere is noticed by those who ask.
    let mut bytes = fs::read(&path).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    fs::write(&path, &bytes).unwrap();
    let damaged = PakReader::open(&path).unwrap();
    assert!(damaged.verify().is_err());
    fs::remove_file(&path).unwrap();
}

#[test]
fn a_file_goes_before_what_the_game_makes() {
    let dir = std::env::temp_dir().join(format!("voxy_v2_made_{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut server = AssetServer::new(Box::new(FilesystemSource::new(&dir)));
    server
        .generated
        .insert("a.wav", || encode_wav_pcm16(&wave(10, 1)));
    assert_eq!(server.open_wav("a.wav").unwrap().header.frames, 10);
    assert!(server.open_wav("b.wav").is_err());
    assert!(server.forget_changed().is_empty());
    fs::write(dir.join("a.wav"), encode_wav_pcm16(&wave(20, 1))).unwrap();
    assert_eq!(server.forget_changed(), ["a.wav"]);
    assert_eq!(server.open_wav("a.wav").unwrap().header.frames, 20);
    fs::remove_dir_all(&dir).unwrap();
}
