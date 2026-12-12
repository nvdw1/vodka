#[path = "../crates/larp-hle/src/modules/dstorage/scratch.rs"]
#[allow(dead_code)]
mod scratch;
use std::{fs::File, os::windows::fs::FileExt, time::Instant};
fn run(f: &File, size: usize, reuse: bool) -> (u128, u64) {
    let start = Instant::now();
    let mut sum = 0u64;
    for i in 0..(128 << 20) / size {
        let mut read = |b: &mut [u8]| {
            assert_eq!(
                f.seek_read(b, ((i * size) % (32 << 20)) as u64).unwrap(),
                size
            );
            sum += std::hint::black_box(b)[i % size] as u64;
        };
        if reuse {
            read(&mut scratch::Buffer::take(size, false))
        } else {
            read(&mut vec![0; size])
        }
    }
    (start.elapsed().as_micros(), sum)
}
fn main() {
    let f = File::open(std::env::args().nth(1).unwrap()).unwrap();
    for size in [65536, 262144, 1048576] {
        let mut times = [vec![], vec![]];
        for i in 0..12 {
            let mut sums = [0; 2];
            for j in [i % 2, 1 - i % 2] {
                let (t, s) = run(&f, size, j == 1);
                sums[j] = s;
                if i > 0 {
                    times[j].push(t);
                }
            }
            assert_eq!(sums[0], sums[1]);
        }
        for v in &mut times {
            v.sort();
        }
        println!(
            "{} bytes original {} us reuse {} us",
            size, times[0][5], times[1][5]
        );
    }
}
