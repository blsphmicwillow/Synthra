//! How fast the engine renders the demo song, as a multiple of real time:
//! `cargo run --release --example render_speed --no-default-features`.
use openbeats_app::model::ProjectFile;
use openbeats_app::render::{render, Range, SAMPLE_RATE};

fn main() {
    let project = ProjectFile::parse(include_str!("../tests/fixtures/demo.synthra"))
        .unwrap()
        .project;
    let start = std::time::Instant::now();
    let pcm = render(&project, Range::Song, |_| true).unwrap();
    let took = start.elapsed().as_secs_f64();
    let audio = pcm.len() as f64 / 2.0 / SAMPLE_RATE as f64;
    // A fingerprint of every sample, so engine changes can be checked as
    // bit-identical.
    let hash = pcm.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| {
        (h ^ x.to_bits() as u64).wrapping_mul(0x0100_0000_01b3)
    });
    println!("output fingerprint {hash:016x}");
    println!(
        "{audio:.1} s of audio in {took:.3} s: {:.0}x real time, {:.2}% of one core",
        audio / took,
        took / audio * 100.0
    );
}
