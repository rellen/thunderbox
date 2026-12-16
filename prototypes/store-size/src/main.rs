//! A prototype that measures how many bytes the samples of the data source
//! sysinfo take in each of several file formats.
//!
//! ADR 0182 in `docs/contributor/adr` states the question that this program
//! measures. The program does these steps:
//!
//! 1. It starts the data source with its defaults, so the store takes one
//!    sample each second.
//! 2. A load thread changes the use of the processor and of the memory each 30
//!    seconds, so the samples change over time.
//! 3. The program reads each series through a query, as a dashboard does.
//! 4. It writes all series in each format, and it reads each result back. It
//!    checks that each time and each value returns with the same bits.
//! 5. It prints one row for each format, and the size of each format for one
//!    hour and for 24 hours of the machine of ADR 0160.
//!
//! Run it from the root of the repository. The argument is the time of the
//! collection, in minutes with the letter `m` or in seconds with the letter
//! `s`. The default is 15 minutes.
//!
//! ```text
//! cargo run --release --manifest-path prototypes/store-size/Cargo.toml -- 15m
//! ```
//!
//! The option `--save FILE` writes the collected samples into a file in the
//! format `pairs`. The option `--load FILE` reads such a file and measures it
//! again with no collection. With `--load`, the option `--columns` prints the
//! size of each column in several codecs. The variable `STORE_SIZE_ONLY`
//! keeps only the formats whose name holds its text.

use std::collections::BTreeMap;
use std::hint::black_box;
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use thunderbox_core::{Query, QueryRequest, RelativeTime, TimeRange, Values};
use thunderbox_source::DataSource;
use thunderbox_source_sysinfo::SysinfoSource;
use tsz::decode::Error as TszError;

/// The count of series that ADR 0160 states for its machine of 8 cores.
const ADR_0160_SERIES: f64 = 33.0;

/// The count of samples of one series in one hour, at one sample each second.
const ONE_HOUR: f64 = 3_600.0;

/// The count of samples of one series in 24 hours, at one sample each second.
const ONE_DAY: f64 = 86_400.0;

/// The time of one phase of the load.
const PHASE: Duration = Duration::from_secs(30);

/// The memory that the load holds for each step of a phase.
const MEMORY_STEP: usize = 32 * 1024 * 1024;

/// The count of runs of each encoder and each decoder. The program prints the
/// median time.
const RUNS: usize = 21;

/// One series of the store: a signal, its labels, and its samples in order.
#[derive(Debug, Clone)]
struct Series {
    /// The query that returns the series, for example `cpu.cores`.
    signal: String,
    /// The labels of the series, for example `core = 3`.
    labels: Vec<(String, String)>,
    /// The moment of each sample, in milliseconds after the Unix epoch.
    times: Vec<i64>,
    /// The value of each sample. The store holds a hole as a number that is
    /// not a number, so this program does the same.
    values: Vec<f64>,
}

/// A file format: a name, a function that writes the series, and a function
/// that reads them back.
struct Format {
    /// The name that the report prints.
    name: &'static str,
    /// The function that writes every series into bytes.
    encode: fn(&[Series]) -> Vec<u8>,
    /// The function that reads every series from bytes.
    decode: fn(&[u8]) -> Vec<Series>,
    /// The format writes each value as text, so a hole returns as one fixed
    /// number that is not a number. The check then compares a hole with a
    /// hole, and not the bits of the hole.
    text: bool,
}

/// Returns a [`Format`] of binary numbers. The research of codecs adds many
/// such formats, so this shorter form keeps the list readable.
const fn binary(
    name: &'static str,
    encode: fn(&[Series]) -> Vec<u8>,
    decode: fn(&[u8]) -> Vec<Series>,
) -> Format {
    Format {
        name,
        encode,
        decode,
        text: false,
    }
}

/// The formats that the program measures, in the order of the report.
const FORMATS: &[Format] = &[
    Format {
        name: "pairs",
        encode: pairs::encode,
        decode: pairs::decode,
        text: false,
    },
    Format {
        name: "columns",
        encode: columns::encode,
        decode: columns::decode,
        text: false,
    },
    Format {
        name: "columns, gzip",
        encode: columns::encode_gzip,
        decode: columns::decode_gzip,
        text: false,
    },
    Format {
        name: "OpenMetrics text",
        encode: openmetrics::encode,
        decode: openmetrics::decode,
        text: true,
    },
    Format {
        name: "OpenMetrics text, gzip",
        encode: openmetrics::encode_gzip,
        decode: openmetrics::decode_gzip,
        text: true,
    },
    Format {
        name: "columns, pco",
        encode: pco_columns::encode,
        decode: pco_columns::decode,
        text: false,
    },
    Format {
        name: "Gorilla, tsz",
        encode: gorilla::encode,
        decode: gorilla::decode,
        text: false,
    },
    // The formats below come from the research of a codec better than pco.
    binary("columns, gzip 9", research::gzip9_encode, research::gzip9_decode),
    binary("columns, pco level 12", research::pco12_encode, research::pco12_decode),
    binary("columns, pco level 12, one file", research::pco_file_encode, research::pco_file_decode),
    binary("columns, pco level 12, one file, each column once", research::pco_once_encode, research::pco_file_decode),
    binary("columns, pco best of 7, one file, each column once", research::pco_once_best_encode, research::pco_file_decode),
    binary("columns, pco level 12, one file, zstd 19", research::pco_zstd_encode, research::pco_zstd_decode),
    binary("columns, pco level 12, one file, zstd 3", research::pco_zstd3_encode, research::pco_zstd3_decode),
    binary("columns, pco level 12, one file, ruzstd fastest", research::pco_ruzstd_encode, research::pco_ruzstd_decode),
    binary("columns, pco level 12, one file, gzip 9", research::pco_gzip_encode, research::pco_gzip_decode),
    binary("columns, pco level 12, one file, brotli 11", research::pco_brotli_encode, research::pco_brotli_decode),
    binary("columns, pco level 8, one file, each column once, gzip 9", research::pco8_once_gzip_encode, research::pco8_once_gzip_decode),
    binary("columns, pco level 8, one file, each column once, zstd 3", research::pco8_once_zstd3_encode, research::pco8_once_zstd3_decode),
    binary("columns, pco best of 7, each column once, gzip 9", research::pco_once_gzip_encode, research::pco_once_gzip_decode),
    binary("columns, pco best of 7, each column once, zstd 19", research::pco_once_zstd_encode, research::pco_once_zstd_decode),
    binary("columns, pco best of 7, each column once, brotli 11", research::pco_once_brotli_encode, research::pco_once_brotli_decode),
    binary("columns, pco level 12, one file, xz 9, lzma-rust2", research::pco_xz_encode, research::pco_xz_decode),
    binary("columns, pco best of 7, each column once, xz 9, lzma-rust2", research::pco_once_xz_encode, research::pco_once_xz_decode),
    binary("columns, pco level 12, lookback", research::pco_lookback_encode, research::pco_decode_any),
    binary("columns, pco level 12, no delta", research::pco_nodelta_encode, research::pco_decode_any),
    binary("columns, pco, best of 7 configs", research::pco_best_encode, research::pco_decode_any),
    binary("columns, q_compress", research::qco_encode, research::qco_decode),
    binary("columns, zstd 3", research::zstd3_encode, research::zstd_decode),
    binary("columns, zstd 19", research::zstd19_encode, research::zstd19_decode),
    binary("columns, zstd 22", research::zstd22_encode, research::zstd22_decode),
    binary("columns, brotli 11", research::brotli_encode, research::brotli_decode),
    binary("columns, xz 9, liblzma", research::xz_c_encode, research::xz_c_decode),
    binary("columns, xz 9, lzma-rust2", research::xz_rust_encode, research::xz_rust_decode),
    binary("columns, xz, lzma-rs", research::xz_rs_encode, research::xz_rs_decode),
    binary("columns, bzip2 9", research::bzip2_encode, research::bzip2_decode),
    binary("columns, lz4_flex", research::lz4_encode, research::lz4_decode),
    binary("columns, snap", research::snap_encode, research::snap_decode),
    binary("shuffle, zstd 19", research::shuffle_zstd19_encode, research::shuffle_zstd_decode),
    binary("XOR shuffle, gzip 9", research::xs_gzip_encode, research::xs_gzip_decode),
    binary("XOR shuffle, zstd 3", research::xs_zstd3_encode, research::xs_zstd_decode),
    binary("XOR shuffle, zstd 19", research::xs_zstd19_encode, research::xs_zstd19_decode),
    binary("XOR shuffle, zstd 22", research::xs_zstd22_encode, research::xs_zstd22_decode),
    binary("XOR shuffle, ruzstd fastest", research::xs_ruzstd_encode, research::xs_ruzstd_decode),
    binary("XOR shuffle, brotli 11", research::xs_brotli_encode, research::xs_brotli_decode),
    binary("XOR shuffle, xz 9, lzma-rust2", research::xs_xz_encode, research::xs_xz_decode),
    binary("XOR shuffle, bzip2 9", research::xs_bzip2_encode, research::xs_bzip2_decode),
    binary("XOR shuffle, lz4_flex", research::xs_lz4_encode, research::xs_lz4_decode),
    binary("Gorilla, graupel", research::graupel_gorilla_encode, research::graupel_decode),
    binary("Chimp, graupel", research::graupel_chimp_encode, research::graupel_decode),
    binary("Chimp128, graupel", research::graupel_chimp128_encode, research::graupel_decode),
    binary("Elf, graupel", research::graupel_elf_encode, research::graupel_decode),
    binary("decimal, graupel", research::graupel_decimal_encode, research::graupel_decode),
    binary("best of five, graupel", research::graupel_auto_encode, research::graupel_decode),
    binary("columns, ALP of alp, pco", research::alp_encode, research::alp_decode),
    binary("columns, fastalp", research::fastalp_encode, research::fastalp_decode),
    binary("columns, fastalp delta", research::fastalp_delta_encode, research::fastalp_decode),
    binary("columns, fpzip-rs", research::fpzip_encode, research::fpzip_decode),
    binary("columns, best of pco and fastalp", research::mixed_encode, research::mixed_decode),
];

fn main() {
    // The option `--load FILE` reads samples that an earlier run saved, and it
    // measures them again with no collection.
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|arg| arg == "--load") {
        let path = args.get(at + 1).expect("The option --load needs a file.");
        let bytes = std::fs::read(path).expect("The program must read the saved samples.");
        let series = pairs::decode(&bytes);
        if args.iter().any(|arg| arg == "--columns") {
            research::per_column(&series);
            return;
        }
        report(&series);
        return;
    }
    let save = args
        .iter()
        .position(|arg| arg == "--save")
        .map(|at| args.get(at + 1).expect("The option --save needs a file.").clone());
    let collect = collection_time();
    let runtime = tokio::runtime::Runtime::new().expect("The program must start an async runtime.");
    let source = SysinfoSource::new();
    let start = now_ms();
    // The first query of a signal starts the thread that takes the samples. A
    // query of `temperature.cores` also starts the series of the temperature.
    // The built-in dashboard asks for every such signal, so the program asks
    // for each signal one time before the collection.
    let first = runtime.block_on(read_series(&source, start - 2_000, start));
    drop(first);
    eprintln!(
        "The program collects samples for {} seconds.",
        collect.as_secs()
    );

    let stop = Arc::new(AtomicBool::new(false));
    let load = start_load(Arc::clone(&stop));
    let deadline = Instant::now() + collect;
    while Instant::now() < deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        std::thread::sleep(left.min(Duration::from_secs(60)));
        eprintln!(
            "{} seconds of the collection remain.",
            deadline.saturating_duration_since(Instant::now()).as_secs()
        );
    }
    stop.store(true, Ordering::Relaxed);
    for handle in load {
        handle.join().expect("A thread of the load must end.");
    }

    let now = now_ms();
    let series = runtime.block_on(read_series(&source, start - 2_000, now));
    if let Some(path) = save {
        std::fs::write(&path, pairs::encode(&series)).expect("The program must save the samples.");
        eprintln!("The program saved the samples in {path}.");
    }
    report(&series);
}

/// Returns the time of the collection that the first argument states.
fn collection_time() -> Duration {
    let Some(text) = std::env::args().nth(1).filter(|arg| !arg.starts_with("--")) else {
        return Duration::from_secs(15 * 60);
    };
    let (number, unit) = text.split_at(text.len().saturating_sub(1));
    let count: u64 = number
        .parse()
        .expect("The argument must be a whole number and the letter m or s.");
    match unit {
        "m" => Duration::from_secs(count * 60),
        "s" => Duration::from_secs(count),
        _ => panic!("The argument must end with the letter m or the letter s."),
    }
}

/// Returns the present moment, in milliseconds after the Unix epoch.
fn now_ms() -> i64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("The clock must stand after the Unix epoch.");
    i64::try_from(since.as_millis()).expect("The moment must fit in 64 bits.")
}

/// Starts the threads that give the machine a load that changes.
///
/// Each phase of 30 seconds keeps a count of threads busy, and it holds a
/// block of memory of a size that follows that count. The count moves from 0
/// to the count of the processors, and then it starts at 0 again.
fn start_load(stop: Arc<AtomicBool>) -> Vec<JoinHandle<()>> {
    let workers = std::thread::available_parallelism().map_or(2, usize::from);
    let busy = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for index in 0..workers {
        let busy = Arc::clone(&busy);
        let stop = Arc::clone(&stop);
        handles.push(std::thread::spawn(move || {
            let mut sum = 0_u64;
            while !stop.load(Ordering::Relaxed) {
                if index < busy.load(Ordering::Relaxed) {
                    let until = Instant::now() + Duration::from_millis(10);
                    while Instant::now() < until {
                        sum = black_box(sum.wrapping_mul(31).wrapping_add(7));
                    }
                } else {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            black_box(sum);
        }));
    }
    handles.push(std::thread::spawn(move || {
        let mut phase = 0;
        let mut held: Vec<u8> = Vec::new();
        while !stop.load(Ordering::Relaxed) {
            busy.store(phase, Ordering::Relaxed);
            held = vec![0; phase * MEMORY_STEP];
            for page in held.chunks_mut(4096) {
                page[0] = 1;
            }
            black_box(&held);
            let until = Instant::now() + PHASE;
            while Instant::now() < until && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(100));
            }
            phase = (phase + 1) % (workers + 1);
        }
        drop(held);
    }));
    handles
}

/// Reads every series of the store through one query for each signal.
///
/// The point limit is far above the count of samples, so the store returns
/// each sample as it is. The list of the processes holds no time column, and
/// the program skips it, because that list keeps no past (ADR 0047).
async fn read_series(source: &SysinfoSource, from: i64, now: i64) -> Vec<Series> {
    let names = source
        .label_values("")
        .await
        .expect("The data source must list its queries.");
    let mut all = Vec::new();
    for name in names {
        let request = QueryRequest::new(
            Query {
                source: "machine".into(),
                expr: name.clone(),
            },
            &TimeRange {
                from: RelativeTime::Absolute(from),
                to: RelativeTime::Absolute(now),
            },
            now,
            10_000_000,
        );
        let Ok(frames) = source.query(request).await else {
            continue;
        };
        for frame in frames {
            let Some(times) = frame.fields.iter().find_map(|field| match &field.values {
                Values::Time(times) => Some(times.clone()),
                _ => None,
            }) else {
                continue;
            };
            for field in &frame.fields {
                if let Values::F64(values) = &field.values {
                    if values.is_empty() {
                        continue;
                    }
                    all.push(Series {
                        signal: name.clone(),
                        labels: field
                            .labels
                            .iter()
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect(),
                        times: times.clone(),
                        values: values
                            .iter()
                            .map(|value| value.unwrap_or(f64::NAN))
                            .collect(),
                    });
                }
            }
        }
    }
    all
}

/// Prints the facts of the samples, and one row for each format.
fn report(series: &[Series]) {
    let samples: usize = series.iter().map(|one| one.times.len()).sum();
    let holes: usize = series
        .iter()
        .map(|one| one.values.iter().filter(|value| value.is_nan()).count())
        .sum();
    let shortest = series.iter().map(|one| one.times.len()).min().unwrap_or(0);
    let longest = series.iter().map(|one| one.times.len()).max().unwrap_or(0);
    let mut gaps: BTreeMap<i64, usize> = BTreeMap::new();
    for one in series {
        for pair in one.times.windows(2) {
            *gaps.entry(pair[1] - pair[0]).or_default() += 1;
        }
    }
    let union = columns::union_of(series);
    let aligned = series
        .iter()
        .filter(|one| columns::start_in(&union, &one.times).is_some())
        .count();

    println!("operating system: {}", std::env::consts::OS);
    println!(
        "processors: {}",
        std::thread::available_parallelism().map_or(0, usize::from)
    );
    println!("series: {}", series.len());
    println!("samples: {samples} in all, {shortest} to {longest} in one series");
    println!("holes: {holes}");
    println!("moments in the union of all series: {}", union.len());
    println!(
        "series whose moments are one run of the union: {aligned} of {}",
        series.len()
    );
    println!("gaps between two samples, in milliseconds, and their count: {gaps:?}");
    println!();
    println!("Every series:");
    table(series);

    // A machine with no sensor of temperature writes a hole in each sample of
    // each such series. A hole costs almost nothing in each compressed format,
    // so those series lower the cost of a sample. The second table leaves them
    // out.
    let measured: Vec<Series> = series
        .iter()
        .filter(|one| !one.values.iter().all(|value| value.is_nan()))
        .cloned()
        .collect();
    println!();
    println!(
        "Without the {} series that hold only holes:",
        series.len() - measured.len()
    );
    table(&measured);

    // The research of codecs found series whose values equal the values of an
    // earlier series, for example one temperature for each core of a Mac. A
    // compressor of general bytes finds such a copy, and pco does not. The
    // third table leaves each copy out, so it compares the codecs on distinct
    // columns alone.
    let mut seen = std::collections::HashSet::new();
    let distinct: Vec<Series> = series
        .iter()
        .filter(|one| seen.insert(one.values.iter().map(|value| value.to_bits()).collect::<Vec<u64>>()))
        .cloned()
        .collect();
    println!();
    println!(
        "Without the {} series that repeat the values of an earlier series:",
        series.len() - distinct.len()
    );
    table(&distinct);
}

/// Prints one row for each format.
fn table(series: &[Series]) {
    let samples: usize = series.iter().map(|one| one.times.len()).sum();
    println!(
        "| format | bytes | bytes of one sample | share of pairs | encode, nanoseconds for one sample | decode, nanoseconds for one sample | round trip | one hour, 33 series | 24 hours, 33 series |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");

    let pairs_bytes = (FORMATS[0].encode)(series).len() as f64;
    let only = std::env::var("STORE_SIZE_ONLY").unwrap_or_default();
    for format in FORMATS.iter().filter(|format| format.name.contains(only.as_str())) {
        // A codec of the research can panic on these samples. The row then
        // states the fault, and the other rows still run.
        let measured = std::panic::catch_unwind(|| {
            let (encode_time, bytes) = median_time(|| (format.encode)(black_box(series)));
            let (decode_time, back) = median_time(|| (format.decode)(black_box(&bytes)));
            (encode_time, bytes, decode_time, back)
        });
        let Ok((encode_time, bytes, decode_time, back)) = measured else {
            println!("| {} | FAILED | | | | | | | |", format.name);
            continue;
        };
        let same = same_series(series, &back, format.text);
        let each = bytes.len() as f64 / samples as f64;
        println!(
            "| {} | {} | {:.3} | {:.1}% | {:.0} | {:.0} | {} | {} | {} |",
            format.name,
            bytes.len(),
            each,
            bytes.len() as f64 / pairs_bytes * 100.0,
            encode_time.as_nanos() as f64 / samples as f64,
            decode_time.as_nanos() as f64 / samples as f64,
            if same { "exact" } else { "NOT EXACT" },
            size_text(each * ADR_0160_SERIES * ONE_HOUR),
            size_text(each * ADR_0160_SERIES * ONE_DAY),
        );
    }
}

/// Runs a function [`RUNS`] times, and returns the median time and the last
/// result.
fn median_time<T>(mut run: impl FnMut() -> T) -> (Duration, T) {
    let mut times = Vec::with_capacity(RUNS);
    let mut last = None;
    for _ in 0..RUNS {
        let started = Instant::now();
        let result = run();
        times.push(started.elapsed());
        last = Some(result);
    }
    times.sort();
    (
        times[RUNS / 2],
        last.expect("The function must run at least one time."),
    )
}

/// Returns a size in bytes as text with the unit KiB or MiB.
fn size_text(bytes: f64) -> String {
    if bytes >= 1024.0 * 1024.0 {
        format!("{:.2} MiB", bytes / 1024.0 / 1024.0)
    } else {
        format!("{:.1} KiB", bytes / 1024.0)
    }
}

/// States whether two lists of series hold the same series.
///
/// A format of binary numbers must return each value with the same bits. A
/// format of text returns a hole as one fixed number that is not a number.
/// The check therefore compares a hole with a hole in such a format.
fn same_series(before: &[Series], after: &[Series], text: bool) -> bool {
    before.len() == after.len()
        && before.iter().zip(after).all(|(a, b)| {
            a.signal == b.signal
                && a.labels == b.labels
                && a.times == b.times
                && a.values.len() == b.values.len()
                && a.values.iter().zip(&b.values).all(|(x, y)| {
                    if text && x.is_nan() {
                        y.is_nan()
                    } else {
                        x.to_bits() == y.to_bits()
                    }
                })
        })
}

/// Writes a buffer through gzip at the default level.
fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(bytes)
        .expect("A write into memory must succeed.");
    encoder.finish().expect("The gzip stream must end.")
}

/// Reads a buffer that [`gzip`] wrote.
fn gunzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    GzDecoder::new(bytes)
        .read_to_end(&mut out)
        .expect("The gzip stream must be correct.");
    out
}

/// The helpers that write and read the header that every binary format
/// shares.
mod wire {
    use super::Series;

    /// Writes a number in the form of LEB128, which takes 7 bits of the number
    /// in each byte.
    pub fn put_number(out: &mut Vec<u8>, mut number: u64) {
        loop {
            let low = (number & 0x7f) as u8;
            number >>= 7;
            if number == 0 {
                out.push(low);
                return;
            }
            out.push(low | 0x80);
        }
    }

    /// Writes a text as its length and its bytes.
    pub fn put_text(out: &mut Vec<u8>, text: &str) {
        put_number(out, text.len() as u64);
        out.extend_from_slice(text.as_bytes());
    }

    /// Writes a block of bytes as its length and its bytes.
    pub fn put_block(out: &mut Vec<u8>, block: &[u8]) {
        put_number(out, block.len() as u64);
        out.extend_from_slice(block);
    }

    /// Writes the count of series, and the signal, the labels, and the count
    /// of samples of each series.
    pub fn put_header(out: &mut Vec<u8>, series: &[Series]) {
        put_number(out, series.len() as u64);
        for one in series {
            put_text(out, &one.signal);
            put_number(out, one.labels.len() as u64);
            for (key, value) in &one.labels {
                put_text(out, key);
                put_text(out, value);
            }
            put_number(out, one.times.len() as u64);
        }
    }

    /// A position inside a buffer that a decoder reads.
    pub struct Cursor<'a> {
        /// The bytes that the decoder reads.
        bytes: &'a [u8],
        /// The index of the next byte.
        at: usize,
    }

    impl<'a> Cursor<'a> {
        /// Returns a cursor at the first byte.
        pub fn new(bytes: &'a [u8]) -> Self {
            Self { bytes, at: 0 }
        }

        /// Reads a number that [`put_number`] wrote.
        pub fn number(&mut self) -> u64 {
            let mut number = 0_u64;
            let mut shift = 0;
            loop {
                let byte = self.bytes[self.at];
                self.at += 1;
                number |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    return number;
                }
                shift += 7;
            }
        }

        /// Reads a count that [`put_number`] wrote.
        pub fn count(&mut self) -> usize {
            usize::try_from(self.number()).expect("A count must fit in a usize.")
        }

        /// Reads the next `length` bytes.
        pub fn take(&mut self, length: usize) -> &'a [u8] {
            let slice = &self.bytes[self.at..self.at + length];
            self.at += length;
            slice
        }

        /// Returns every byte after the position.
        pub fn rest(&self) -> &'a [u8] {
            &self.bytes[self.at..]
        }

        /// Reads a text that [`put_text`] wrote.
        pub fn text(&mut self) -> String {
            let length = self.count();
            String::from_utf8(self.take(length).to_vec()).expect("A text must be UTF-8.")
        }

        /// Reads a block that [`put_block`] wrote.
        pub fn block(&mut self) -> &'a [u8] {
            let length = self.count();
            self.take(length)
        }

        /// Reads eight bytes as one number of 64 bits.
        pub fn eight(&mut self) -> [u8; 8] {
            self.take(8)
                .try_into()
                .expect("The slice holds eight bytes.")
        }

        /// Reads a header that [`put_header`] wrote. Each series returns with
        /// no sample, and the count of its samples.
        pub fn header(&mut self) -> Vec<(Series, usize)> {
            let count = self.count();
            (0..count)
                .map(|_| {
                    let signal = self.text();
                    let labels = (0..self.count())
                        .map(|_| (self.text(), self.text()))
                        .collect();
                    let length = self.count();
                    (
                        Series {
                            signal,
                            labels,
                            times: Vec::with_capacity(length),
                            values: Vec::with_capacity(length),
                        },
                        length,
                    )
                })
                .collect()
        }
    }
}

/// The plain format: each sample as a moment of 8 bytes and a value of 8
/// bytes. The store holds its samples in this form in memory.
mod pairs {
    use super::Series;
    use super::wire::{Cursor, put_header};

    pub fn encode(series: &[Series]) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        for one in series {
            for (time, value) in one.times.iter().zip(&one.values) {
                out.extend_from_slice(&time.to_le_bytes());
                out.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        for (one, length) in &mut series {
            for _ in 0..*length {
                one.times.push(i64::from_le_bytes(cursor.eight()));
                one.values
                    .push(f64::from_bits(u64::from_le_bytes(cursor.eight())));
            }
        }
        series.into_iter().map(|(one, _)| one).collect()
    }
}

/// The format of columns: one time column that every series shares, and one
/// column of values for each series.
///
/// A series whose moments form one run of the shared column stores the index
/// of its first moment. Any other series stores its own moments.
mod columns {
    use super::wire::{Cursor, put_header, put_number};
    use super::{Series, gunzip, gzip};

    /// Returns every moment of every series, in order, with no moment twice.
    pub fn union_of(series: &[Series]) -> Vec<i64> {
        let mut all: Vec<i64> = series.iter().flat_map(|one| one.times.clone()).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Returns the index in `union` where `times` starts, when `times` is one
    /// run of `union`.
    pub fn start_in(union: &[i64], times: &[i64]) -> Option<usize> {
        let first = *times.first()?;
        let start = union.binary_search(&first).ok()?;
        (union.get(start..start + times.len()) == Some(times)).then_some(start)
    }

    pub fn encode(series: &[Series]) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        let union = union_of(series);
        put_number(&mut out, union.len() as u64);
        for time in &union {
            out.extend_from_slice(&time.to_le_bytes());
        }
        for one in series {
            match start_in(&union, &one.times) {
                Some(start) => {
                    put_number(&mut out, 0);
                    put_number(&mut out, start as u64);
                }
                None => {
                    put_number(&mut out, 1);
                    for time in &one.times {
                        out.extend_from_slice(&time.to_le_bytes());
                    }
                }
            }
            for value in &one.values {
                out.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        let union: Vec<i64> = (0..cursor.count())
            .map(|_| i64::from_le_bytes(cursor.eight()))
            .collect();
        for (one, length) in &mut series {
            if cursor.number() == 0 {
                let start = cursor.count();
                one.times = union[start..start + *length].to_vec();
            } else {
                one.times = (0..*length)
                    .map(|_| i64::from_le_bytes(cursor.eight()))
                    .collect();
            }
            one.values = (0..*length)
                .map(|_| f64::from_bits(u64::from_le_bytes(cursor.eight())))
                .collect();
        }
        series.into_iter().map(|(one, _)| one).collect()
    }

    pub fn encode_gzip(series: &[Series]) -> Vec<u8> {
        gzip(&encode(series))
    }

    pub fn decode_gzip(bytes: &[u8]) -> Vec<Series> {
        decode(&gunzip(bytes))
    }
}

/// The text format of OpenMetrics, with a timestamp on each sample. The tool
/// `promtool tsdb create-blocks-from openmetrics` of Prometheus reads it.
///
/// A timestamp of OpenMetrics counts seconds, so the program writes the
/// milliseconds as three decimal places.
mod openmetrics {
    use super::{Series, gunzip, gzip};
    use std::fmt::Write;

    /// Returns the name of the metric of a signal, for example
    /// `thunderbox_cpu_cores` for `cpu.cores`.
    fn metric(signal: &str) -> String {
        format!("thunderbox_{}", signal.replace('.', "_"))
    }

    pub fn encode(series: &[Series]) -> Vec<u8> {
        let mut out = String::new();
        let mut last_family = String::new();
        for one in series {
            let family = metric(&one.signal);
            if family != last_family {
                writeln!(out, "# TYPE {family} gauge")
                    .expect("A write into a string must succeed.");
                last_family = family.clone();
            }
            let mut key = family;
            if !one.labels.is_empty() {
                let labels: Vec<String> = one
                    .labels
                    .iter()
                    .map(|(name, value)| format!("{name}=\"{value}\""))
                    .collect();
                key = format!("{key}{{{}}}", labels.join(","));
            }
            for (time, value) in one.times.iter().zip(&one.values) {
                let value = if value.is_nan() {
                    "NaN".to_string()
                } else {
                    format!("{value}")
                };
                writeln!(out, "{key} {value} {}.{:03}", time / 1000, time % 1000)
                    .expect("A write into a string must succeed.");
            }
        }
        out.push_str("# EOF\n");
        out.into_bytes()
    }

    pub fn decode(bytes: &[u8]) -> Vec<Series> {
        let text = std::str::from_utf8(bytes).expect("The text must be UTF-8.");
        let mut series: Vec<Series> = Vec::new();
        let mut last_key = String::new();
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let (rest, time) = line.rsplit_once(' ').expect("A sample holds a time.");
            let (key, value) = rest.rsplit_once(' ').expect("A sample holds a value.");
            let (seconds, millis) = time.split_once('.').expect("A time holds a full stop.");
            let time = seconds.parse::<i64>().expect("The seconds are a number.") * 1000
                + millis
                    .parse::<i64>()
                    .expect("The milliseconds are a number.");
            let value = if value == "NaN" {
                f64::NAN
            } else {
                value.parse().expect("A value is a number.")
            };
            if key != last_key {
                let (name, labels) = match key.split_once('{') {
                    Some((name, labels)) => (name, labels.trim_end_matches('}')),
                    None => (key, ""),
                };
                let labels = labels
                    .split(',')
                    .filter(|pair| !pair.is_empty())
                    .map(|pair| {
                        let (name, value) = pair.split_once('=').expect("A label holds =.");
                        (name.to_string(), value.trim_matches('"').to_string())
                    })
                    .collect();
                // No signal of sysinfo holds the character `_`, so each `_`
                // after the prefix stands for a full stop of the signal.
                let signal = name.trim_start_matches("thunderbox_").replace('_', ".");
                series.push(Series {
                    signal,
                    labels,
                    times: Vec::new(),
                    values: Vec::new(),
                });
                last_key = key.to_string();
            }
            let one = series.last_mut().expect("A series holds this sample.");
            one.times.push(time);
            one.values.push(value);
        }
        series
    }

    pub fn encode_gzip(series: &[Series]) -> Vec<u8> {
        gzip(&encode(series))
    }

    pub fn decode_gzip(bytes: &[u8]) -> Vec<Series> {
        decode(&gunzip(bytes))
    }
}

/// The format of columns with the crate pco, which compresses a sequence of
/// numbers without loss. The time column and each column of values each take
/// one block of pco.
mod pco_columns {
    use super::Series;
    use super::columns::{start_in, union_of};
    use super::wire::{Cursor, put_block, put_header, put_number};
    use pco::ChunkConfig;
    use pco::standalone::{simple_compress, simple_decompress};

    fn pack<T: pco::data_types::Number>(numbers: &[T]) -> Vec<u8> {
        simple_compress(numbers, &ChunkConfig::default()).expect("The crate pco must compress.")
    }

    fn unpack<T: pco::data_types::Number>(bytes: &[u8]) -> Vec<T> {
        simple_decompress(bytes).expect("The crate pco must decompress its own block.")
    }

    pub fn encode(series: &[Series]) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        let union = union_of(series);
        put_block(&mut out, &pack(&union));
        for one in series {
            match start_in(&union, &one.times) {
                Some(start) => {
                    put_number(&mut out, 0);
                    put_number(&mut out, start as u64);
                }
                None => {
                    put_number(&mut out, 1);
                    put_block(&mut out, &pack(&one.times));
                }
            }
            put_block(&mut out, &pack(&one.values));
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        let union: Vec<i64> = unpack(cursor.block());
        for (one, length) in &mut series {
            if cursor.number() == 0 {
                let start = cursor.count();
                one.times = union[start..start + *length].to_vec();
            } else {
                one.times = unpack(cursor.block());
            }
            one.values = unpack(cursor.block());
        }
        series.into_iter().map(|(one, _)| one).collect()
    }
}

/// The format of the Gorilla paper of Facebook, with the crate tsz. Each
/// series takes one stream. A stream stores the difference of two successive
/// differences of the moments, and the bits that differ between two successive
/// values.
mod gorilla {
    use super::wire::{Cursor, put_block, put_header};
    use super::{Series, TszError};
    use tsz::stream::{BufferedReader, BufferedWriter};
    use tsz::{DataPoint, Decode, Encode, StdDecoder, StdEncoder};

    pub fn encode(series: &[Series]) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        for one in series {
            let start = u64::try_from(one.times[0]).expect("A moment stands after the epoch.");
            let mut encoder = StdEncoder::new(start, BufferedWriter::new());
            for (time, value) in one.times.iter().zip(&one.values) {
                let time = u64::try_from(*time).expect("A moment stands after the epoch.");
                encoder.encode(DataPoint::new(time, *value));
            }
            put_block(&mut out, &encoder.close());
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        for (one, _) in &mut series {
            let block = cursor.block().to_vec().into_boxed_slice();
            let mut decoder = StdDecoder::new(BufferedReader::new(block));
            loop {
                match decoder.next() {
                    Ok(point) => {
                        one.times
                            .push(i64::try_from(point.get_time()).expect("A moment fits in i64."));
                        one.values.push(point.get_value());
                    }
                    Err(TszError::EndOfStream) => break,
                    Err(error) => panic!("The stream of tsz must be correct: {error:?}"),
                }
            }
        }
        series.into_iter().map(|(one, _)| one).collect()
    }
}

/// The formats of the research of a codec better than pco.
///
/// Each format that compresses numbers one column at a time shares the frame
/// of [`research::frame`]: the header of the series, the shared time column,
/// and one block for each column of values. The time column always takes pco
/// at its default level, so the formats differ in the columns of values alone.
///
/// Each format that compresses general bytes takes the bytes of
/// [`columns::encode`], or the bytes of [`research::shuffle`].
mod research {
    use super::columns::{start_in, union_of};
    use super::wire::{Cursor, put_block, put_header, put_number};
    use super::{Series, columns};
    use pco::standalone::{
        DecompressorItem, FileCompressor, FileDecompressor, simple_compress, simple_decompress,
    };
    use pco::{ChunkConfig, DeltaSpec};
    use std::io::{Read, Write};

    /// Writes a pair of functions that compress the bytes of one layout with
    /// one compressor of general bytes.
    macro_rules! general {
        ($encode:ident, $decode:ident, $layout:path, $unlayout:path, $pack:expr, $unpack:expr) => {
            pub fn $encode(series: &[Series]) -> Vec<u8> {
                $pack(&$layout(series))
            }

            pub fn $decode(bytes: &[u8]) -> Vec<Series> {
                $unlayout(&$unpack(bytes))
            }
        };
    }

    // The shared frame.

    /// Writes every series with one function for the times and one function
    /// for the values of each column.
    pub fn frame(
        series: &[Series],
        times: fn(&[i64]) -> Vec<u8>,
        values: &dyn Fn(&[f64]) -> Vec<u8>,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        let union = union_of(series);
        put_block(&mut out, &times(&union));
        for one in series {
            match start_in(&union, &one.times) {
                Some(start) => {
                    put_number(&mut out, 0);
                    put_number(&mut out, start as u64);
                }
                None => {
                    put_number(&mut out, 1);
                    put_block(&mut out, &times(&one.times));
                }
            }
            put_block(&mut out, &values(&one.values));
        }
        out
    }

    /// Reads a frame that [`frame`] wrote.
    pub fn unframe(
        bytes: &[u8],
        times: fn(&[u8]) -> Vec<i64>,
        values: fn(&[u8]) -> Vec<f64>,
    ) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        let union = times(cursor.block());
        for (one, length) in &mut series {
            if cursor.number() == 0 {
                let start = cursor.count();
                one.times = union[start..start + *length].to_vec();
            } else {
                one.times = times(cursor.block());
            }
            one.values = values(cursor.block());
        }
        series.into_iter().map(|(one, _)| one).collect()
    }

    // pco with other options.

    fn pco_times(numbers: &[i64]) -> Vec<u8> {
        simple_compress(numbers, &ChunkConfig::default()).expect("The crate pco must compress.")
    }

    fn pco_untimes(bytes: &[u8]) -> Vec<i64> {
        simple_decompress(bytes).expect("The crate pco must decompress its own block.")
    }

    fn pco_unvalues(bytes: &[u8]) -> Vec<f64> {
        simple_decompress(bytes).expect("The crate pco must decompress its own block.")
    }

    fn pco_with(level: usize, delta: DeltaSpec) -> impl Fn(&[f64]) -> Vec<u8> {
        let config = ChunkConfig::default()
            .with_compression_level(level)
            .with_delta_spec(delta);
        move |numbers| simple_compress(numbers, &config).expect("The crate pco must compress.")
    }

    pub fn pco12_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &pco_with(12, DeltaSpec::Auto))
    }

    pub fn pco12_decode(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, pco_untimes, pco_unvalues)
    }

    pub fn pco_decode_any(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, pco_untimes, pco_unvalues)
    }

    pub fn pco_lookback_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &pco_with(12, DeltaSpec::TryLookback))
    }

    pub fn pco_nodelta_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &pco_with(12, DeltaSpec::NoOp))
    }

    /// Tries seven configurations of pco on each column, and keeps the
    /// smallest block. The decoder of pco reads each block, so the decoder
    /// needs no change.
    pub fn pco_best_encode(series: &[Series]) -> Vec<u8> {
        let configs: Vec<ChunkConfig> = [
            DeltaSpec::Auto,
            DeltaSpec::NoOp,
            DeltaSpec::TryConsecutive(1),
            DeltaSpec::TryConsecutive(2),
            DeltaSpec::TryLookback,
        ]
        .into_iter()
        .map(|delta| ChunkConfig::default().with_compression_level(12).with_delta_spec(delta))
        .chain([
            ChunkConfig::default().with_compression_level(12).with_mode_spec(pco::ModeSpec::TryDict),
            ChunkConfig::default().with_compression_level(12).with_mode_spec(pco::ModeSpec::Classic),
        ])
        .collect();
        let best = move |numbers: &[f64]| {
            configs
                .iter()
                .map(|config| simple_compress(numbers, config).expect("The crate pco must compress."))
                .min_by_key(Vec::len)
                .expect("The list holds at least one configuration.")
        };
        frame(series, pco_times, &best)
    }

    /// Writes every column into one file of pco, with one chunk for each
    /// column. The file then holds one header of pco and not one header for
    /// each column.
    ///
    /// The encoder tries each configuration of `configs` on each column, and
    /// it keeps the smallest chunk. When `once` is true, a column of values
    /// that equals an earlier column holds only the index of that column.
    fn pco_file_with(series: &[Series], configs: &[ChunkConfig], once: bool) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        let union = union_of(series);
        let mut aligned = Vec::new();
        let mut seen: std::collections::HashMap<Vec<u64>, usize> = std::collections::HashMap::new();
        let mut copies = Vec::new();
        for (index, one) in series.iter().enumerate() {
            match start_in(&union, &one.times) {
                Some(start) => {
                    put_number(&mut out, 0);
                    put_number(&mut out, start as u64);
                    aligned.push(true);
                }
                None => {
                    put_number(&mut out, 1);
                    aligned.push(false);
                }
            }
            let copy = once.then(|| {
                let key: Vec<u64> = one.values.iter().map(|value| value.to_bits()).collect();
                *seen.entry(key).or_insert(index)
            });
            match copy {
                Some(earlier) if earlier != index => {
                    put_number(&mut out, earlier as u64 + 1);
                    copies.push(true);
                }
                _ => {
                    put_number(&mut out, 0);
                    copies.push(false);
                }
            }
        }
        let file = FileCompressor::default();
        let mut body = file.write_header(Vec::new()).expect("pco must write its header.");
        let smallest_i64 = |numbers: &[i64]| {
            configs
                .iter()
                .map(|config| {
                    file.chunk_compressor(numbers, config)
                        .expect("pco must compress.")
                        .write(Vec::new())
                        .expect("pco must write a chunk.")
                })
                .min_by_key(Vec::len)
                .expect("The list holds at least one configuration.")
        };
        let smallest_f64 = |numbers: &[f64]| {
            configs
                .iter()
                .map(|config| {
                    file.chunk_compressor(numbers, config)
                        .expect("pco must compress.")
                        .write(Vec::new())
                        .expect("pco must write a chunk.")
                })
                .min_by_key(Vec::len)
                .expect("The list holds at least one configuration.")
        };
        body.extend_from_slice(&smallest_i64(&union));
        for ((one, aligned), copy) in series.iter().zip(&aligned).zip(&copies) {
            if !aligned {
                body.extend_from_slice(&smallest_i64(&one.times));
            }
            if !copy {
                body.extend_from_slice(&smallest_f64(&one.values));
            }
        }
        body = file.write_footer(body).expect("pco must write its footer.");
        out.extend_from_slice(&body);
        out
    }

    fn level12() -> Vec<ChunkConfig> {
        vec![ChunkConfig::default().with_compression_level(12)]
    }

    fn seven() -> Vec<ChunkConfig> {
        [
            DeltaSpec::Auto,
            DeltaSpec::NoOp,
            DeltaSpec::TryConsecutive(1),
            DeltaSpec::TryConsecutive(2),
            DeltaSpec::TryLookback,
        ]
        .into_iter()
        .map(|delta| ChunkConfig::default().with_compression_level(12).with_delta_spec(delta))
        .chain([
            ChunkConfig::default().with_compression_level(12).with_mode_spec(pco::ModeSpec::TryDict),
            ChunkConfig::default().with_compression_level(12).with_mode_spec(pco::ModeSpec::Classic),
        ])
        .collect()
    }

    pub fn pco_file_encode(series: &[Series]) -> Vec<u8> {
        pco_file_with(series, &level12(), false)
    }

    pub fn pco_once_encode(series: &[Series]) -> Vec<u8> {
        pco_file_with(series, &level12(), true)
    }

    pub fn pco8_once_encode(series: &[Series]) -> Vec<u8> {
        pco_file_with(series, &[ChunkConfig::default()], true)
    }

    pub fn pco_once_best_encode(series: &[Series]) -> Vec<u8> {
        pco_file_with(series, &seven(), true)
    }

    fn next_chunk<T: pco::data_types::Number + Default + Copy>(
        file: &FileDecompressor,
        src: &mut &[u8],
    ) -> Vec<T> {
        match file.chunk_decompressor::<T, &[u8]>(src).expect("The chunk of pco must be correct.") {
            DecompressorItem::Chunk(mut chunk) => {
                let mut numbers = vec![T::default(); chunk.n()];
                chunk.read(&mut numbers).expect("The chunk of pco must be correct.");
                *src = chunk.into_src();
                numbers
            }
            DecompressorItem::EndOfData(_) => panic!("The file of pco ended too early."),
        }
    }

    /// Reads a file that [`pco_file_with`] wrote, with any configuration.
    pub fn pco_file_decode(bytes: &[u8]) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        let mut marks = Vec::new();
        for _ in 0..series.len() {
            let start = if cursor.number() == 0 { Some(cursor.count()) } else { None };
            let copy = cursor.count().checked_sub(1);
            marks.push((start, copy));
        }
        let (file, mut src) =
            FileDecompressor::new(cursor.rest()).expect("The file of pco must be correct.");
        let union: Vec<i64> = next_chunk(&file, &mut src);
        for index in 0..series.len() {
            let (start, copy) = marks[index];
            let length = series[index].1;
            series[index].0.times = match start {
                Some(start) => union[start..start + length].to_vec(),
                None => next_chunk(&file, &mut src),
            };
            series[index].0.values = match copy {
                Some(earlier) => series[earlier].0.values.clone(),
                None => next_chunk(&file, &mut src),
            };
        }
        series.into_iter().map(|(one, _)| one).collect()
    }

    // pco, and then a compressor of general bytes over the file of pco. The
    // second compressor finds a column that repeats an earlier column.

    general!(pco_zstd_encode, pco_zstd_decode, pco_file_encode, pco_file_decode, |b| zstd_level(b, 19), unzstd);
    general!(pco_xz_encode, pco_xz_decode, pco_file_encode, pco_file_decode, xz_rust, unxz_rust);
    general!(pco_zstd3_encode, pco_zstd3_decode, pco_file_encode, pco_file_decode, |b| zstd_level(b, 3), unzstd);
    general!(pco_ruzstd_encode, pco_ruzstd_decode, pco_file_encode, pco_file_decode, ruzstd_fastest, unruzstd);
    general!(pco_gzip_encode, pco_gzip_decode, pco_file_encode, pco_file_decode, gzip9, super::gunzip);
    general!(pco_brotli_encode, pco_brotli_decode, pco_file_encode, pco_file_decode, brotli11, unbrotli);
    general!(pco_once_zstd_encode, pco_once_zstd_decode, pco_once_best_encode, pco_file_decode, |b| zstd_level(b, 19), unzstd);
    general!(pco_once_brotli_encode, pco_once_brotli_decode, pco_once_best_encode, pco_file_decode, brotli11, unbrotli);
    general!(pco8_once_gzip_encode, pco8_once_gzip_decode, pco8_once_encode, pco_file_decode, gzip9, super::gunzip);
    general!(pco8_once_zstd3_encode, pco8_once_zstd3_decode, pco8_once_encode, pco_file_decode, |b| zstd_level(b, 3), unzstd);
    general!(pco_once_gzip_encode, pco_once_gzip_decode, pco_once_best_encode, pco_file_decode, gzip9, super::gunzip);
    general!(pco_once_xz_encode, pco_once_xz_decode, pco_once_best_encode, pco_file_decode, xz_rust, unxz_rust);

    // q_compress, the crate that came before pco.

    fn qco_times(numbers: &[i64]) -> Vec<u8> {
        q_compress::auto_compress(numbers, q_compress::DEFAULT_COMPRESSION_LEVEL)
    }

    fn qco_untimes(bytes: &[u8]) -> Vec<i64> {
        q_compress::auto_decompress(bytes).expect("The block of q_compress must be correct.")
    }

    fn qco_unvalues(bytes: &[u8]) -> Vec<f64> {
        q_compress::auto_decompress(bytes).expect("The block of q_compress must be correct.")
    }

    pub fn qco_encode(series: &[Series]) -> Vec<u8> {
        // The time column takes q_compress too, so this format holds no pco.
        frame(series, qco_times, &|numbers| {
            q_compress::auto_compress(numbers, q_compress::DEFAULT_COMPRESSION_LEVEL)
        })
    }

    pub fn qco_decode(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, qco_untimes, qco_unvalues)
    }

    // The compressors of general bytes.

    fn gzip9(bytes: &[u8]) -> Vec<u8> {
        let mut encoder =
            flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(bytes).expect("A write into memory must succeed.");
        encoder.finish().expect("The gzip stream must end.")
    }

    fn zstd_level(bytes: &[u8], level: i32) -> Vec<u8> {
        zstd::bulk::compress(bytes, level).expect("zstd must compress.")
    }

    fn unzstd(bytes: &[u8]) -> Vec<u8> {
        zstd::decode_all(bytes).expect("The zstd stream must be correct.")
    }

    fn ruzstd_fastest(bytes: &[u8]) -> Vec<u8> {
        ruzstd::encoding::compress_to_vec(bytes, ruzstd::encoding::CompressionLevel::Fastest)
    }

    fn unruzstd(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        ruzstd::decoding::StreamingDecoder::new(bytes)
            .expect("The zstd stream must be correct.")
            .read_to_end(&mut out)
            .expect("The zstd stream must be correct.");
        out
    }

    fn brotli11(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut out, 4096, 11, 22);
            writer.write_all(bytes).expect("A write into memory must succeed.");
        }
        out
    }

    fn unbrotli(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        brotli::Decompressor::new(bytes, 4096)
            .read_to_end(&mut out)
            .expect("The brotli stream must be correct.");
        out
    }

    fn xz_c(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        liblzma::read::XzEncoder::new(bytes, 9)
            .read_to_end(&mut out)
            .expect("liblzma must compress.");
        out
    }

    fn unxz_c(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        liblzma::read::XzDecoder::new(bytes)
            .read_to_end(&mut out)
            .expect("The xz stream must be correct.");
        out
    }

    fn xz_rust(bytes: &[u8]) -> Vec<u8> {
        let mut writer = lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(9))
            .expect("lzma-rust2 must start.");
        writer.write_all(bytes).expect("A write into memory must succeed.");
        writer.finish().expect("lzma-rust2 must end its stream.")
    }

    fn unxz_rust(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        lzma_rust2::XzReader::new(bytes, false)
            .read_to_end(&mut out)
            .expect("The xz stream must be correct.");
        out
    }

    fn xz_rs(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        lzma_rs::xz_compress(&mut &bytes[..], &mut out).expect("lzma-rs must compress.");
        out
    }

    fn unxz_rs(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        lzma_rs::xz_decompress(&mut &bytes[..], &mut out).expect("The xz stream must be correct.");
        out
    }

    fn bzip2_9(bytes: &[u8]) -> Vec<u8> {
        let mut encoder = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
        encoder.write_all(bytes).expect("A write into memory must succeed.");
        encoder.finish().expect("The bzip2 stream must end.")
    }

    fn unbzip2(bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        bzip2::read::BzDecoder::new(bytes)
            .read_to_end(&mut out)
            .expect("The bzip2 stream must be correct.");
        out
    }

    fn lz4(bytes: &[u8]) -> Vec<u8> {
        lz4_flex::compress_prepend_size(bytes)
    }

    fn unlz4(bytes: &[u8]) -> Vec<u8> {
        lz4_flex::decompress_size_prepended(bytes).expect("The lz4 block must be correct.")
    }

    fn snap(bytes: &[u8]) -> Vec<u8> {
        snap::raw::Encoder::new().compress_vec(bytes).expect("snap must compress.")
    }

    fn unsnap(bytes: &[u8]) -> Vec<u8> {
        snap::raw::Decoder::new().decompress_vec(bytes).expect("The snap block must be correct.")
    }

    general!(gzip9_encode, gzip9_decode, columns::encode, columns::decode, gzip9, super::gunzip);
    general!(zstd3_encode, zstd_decode, columns::encode, columns::decode, |b| zstd_level(b, 3), unzstd);
    general!(zstd19_encode, zstd19_decode, columns::encode, columns::decode, |b| zstd_level(b, 19), unzstd);
    general!(zstd22_encode, zstd22_decode, columns::encode, columns::decode, |b| zstd_level(b, 22), unzstd);
    general!(brotli_encode, brotli_decode, columns::encode, columns::decode, brotli11, unbrotli);
    general!(xz_c_encode, xz_c_decode, columns::encode, columns::decode, xz_c, unxz_c);
    general!(xz_rust_encode, xz_rust_decode, columns::encode, columns::decode, xz_rust, unxz_rust);
    general!(xz_rs_encode, xz_rs_decode, columns::encode, columns::decode, xz_rs, unxz_rs);
    general!(bzip2_encode, bzip2_decode, columns::encode, columns::decode, bzip2_9, unbzip2);
    general!(lz4_encode, lz4_decode, columns::encode, columns::decode, lz4, unlz4);
    general!(snap_encode, snap_decode, columns::encode, columns::decode, snap, unsnap);
    general!(shuffle_zstd19_encode, shuffle_zstd_decode, shuffle_plain, unshuffle_plain, |b| zstd_level(b, 19), unzstd);
    general!(xs_gzip_encode, xs_gzip_decode, shuffle, unshuffle, gzip9, super::gunzip);
    general!(xs_zstd3_encode, xs_zstd_decode, shuffle, unshuffle, |b| zstd_level(b, 3), unzstd);
    general!(xs_zstd19_encode, xs_zstd19_decode, shuffle, unshuffle, |b| zstd_level(b, 19), unzstd);
    general!(xs_zstd22_encode, xs_zstd22_decode, shuffle, unshuffle, |b| zstd_level(b, 22), unzstd);
    general!(xs_ruzstd_encode, xs_ruzstd_decode, shuffle, unshuffle, ruzstd_fastest, unruzstd);
    general!(xs_brotli_encode, xs_brotli_decode, shuffle, unshuffle, brotli11, unbrotli);
    general!(xs_xz_encode, xs_xz_decode, shuffle, unshuffle, xz_rust, unxz_rust);
    general!(xs_bzip2_encode, xs_bzip2_decode, shuffle, unshuffle, bzip2_9, unbzip2);
    general!(xs_lz4_encode, xs_lz4_decode, shuffle, unshuffle, lz4, unlz4);

    // The layout of XOR and shuffle.

    /// Writes the eight bytes of each number of a column as eight planes: all
    /// first bytes, then all second bytes, and so on. A compressor of general
    /// bytes then sees long runs of equal high bytes.
    fn put_planes(out: &mut Vec<u8>, words: &[u64]) {
        for plane in 0..8 {
            out.extend(words.iter().map(|word| (word >> (plane * 8)) as u8));
        }
    }

    fn take_planes(cursor: &mut Cursor<'_>, count: usize) -> Vec<u64> {
        let bytes = cursor.take(count * 8);
        (0..count)
            .map(|index| {
                (0..8).fold(0_u64, |word, plane| {
                    word | (u64::from(bytes[plane * count + index]) << (plane * 8))
                })
            })
            .collect()
    }

    /// Returns the difference of two successive differences of each moment,
    /// as bits.
    fn time_words(times: &[i64]) -> Vec<u64> {
        let mut last = 0_i64;
        let mut last_delta = 0_i64;
        times
            .iter()
            .map(|&time| {
                let delta = time.wrapping_sub(last);
                let word = delta.wrapping_sub(last_delta) as u64;
                last = time;
                last_delta = delta;
                word
            })
            .collect()
    }

    fn word_times(words: &[u64]) -> Vec<i64> {
        let mut last = 0_i64;
        let mut last_delta = 0_i64;
        words
            .iter()
            .map(|&word| {
                let delta = last_delta.wrapping_add(word as i64);
                last = last.wrapping_add(delta);
                last_delta = delta;
                last
            })
            .collect()
    }

    /// Returns the XOR of the bits of each value with the bits of the value
    /// before it.
    fn xor_words(values: &[f64]) -> Vec<u64> {
        let mut last = 0_u64;
        values
            .iter()
            .map(|value| {
                let bits = value.to_bits();
                let word = bits ^ last;
                last = bits;
                word
            })
            .collect()
    }

    fn word_values(words: &[u64]) -> Vec<f64> {
        let mut last = 0_u64;
        words
            .iter()
            .map(|word| {
                last ^= word;
                f64::from_bits(last)
            })
            .collect()
    }

    /// Writes the columns with the XOR of successive values and the planes of
    /// bytes. The time column takes the difference of two successive
    /// differences.
    pub fn shuffle(series: &[Series]) -> Vec<u8> {
        layout(series, time_words, xor_words)
    }

    pub fn unshuffle(bytes: &[u8]) -> Vec<Series> {
        unlayout(bytes, word_times, word_values)
    }

    fn plain_times(times: &[i64]) -> Vec<u64> {
        times.iter().map(|&time| time as u64).collect()
    }

    fn plain_untimes(words: &[u64]) -> Vec<i64> {
        words.iter().map(|&word| word as i64).collect()
    }

    fn plain_values(values: &[f64]) -> Vec<u64> {
        values.iter().map(|value| value.to_bits()).collect()
    }

    fn plain_unvalues(words: &[u64]) -> Vec<f64> {
        words.iter().map(|&word| f64::from_bits(word)).collect()
    }

    /// Writes the columns with the planes of bytes alone, and no XOR.
    pub fn shuffle_plain(series: &[Series]) -> Vec<u8> {
        layout(series, plain_times, plain_values)
    }

    pub fn unshuffle_plain(bytes: &[u8]) -> Vec<Series> {
        unlayout(bytes, plain_untimes, plain_unvalues)
    }

    fn layout(series: &[Series], times: fn(&[i64]) -> Vec<u64>, values: fn(&[f64]) -> Vec<u64>) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        let union = union_of(series);
        put_number(&mut out, union.len() as u64);
        put_planes(&mut out, &times(&union));
        for one in series {
            match start_in(&union, &one.times) {
                Some(start) => {
                    put_number(&mut out, 0);
                    put_number(&mut out, start as u64);
                }
                None => {
                    put_number(&mut out, 1);
                    put_planes(&mut out, &times(&one.times));
                }
            }
            put_planes(&mut out, &values(&one.values));
        }
        out
    }

    fn unlayout(bytes: &[u8], times: fn(&[u64]) -> Vec<i64>, values: fn(&[u64]) -> Vec<f64>) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        let count = cursor.count();
        let union = times(&take_planes(&mut cursor, count));
        for (one, length) in &mut series {
            if cursor.number() == 0 {
                let start = cursor.count();
                one.times = union[start..start + *length].to_vec();
            } else {
                one.times = times(&take_planes(&mut cursor, *length));
            }
            one.values = values(&take_planes(&mut cursor, *length));
        }
        series.into_iter().map(|(one, _)| one).collect()
    }

    // The codecs of the crate graupel. Each series takes one block with its
    // own moments, as the format of tsz does.

    fn graupel_with(series: &[Series], codec: &dyn graupel::Codec) -> Vec<u8> {
        let mut out = Vec::new();
        put_header(&mut out, series);
        for one in series {
            let points: Vec<graupel::Point> = one
                .times
                .iter()
                .zip(&one.values)
                .map(|(&time, &value)| graupel::Point::new(time, value))
                .collect();
            put_block(&mut out, &codec.encode(&points).expect("graupel must encode."));
        }
        out
    }

    pub fn graupel_decode(bytes: &[u8]) -> Vec<Series> {
        let mut cursor = Cursor::new(bytes);
        let mut series = cursor.header();
        for (one, _) in &mut series {
            let points = graupel::decode(cursor.block()).expect("The block of graupel must be correct.");
            one.times = points.iter().map(|point| point.timestamp).collect();
            one.values = points.iter().map(|point| point.value).collect();
        }
        series.into_iter().map(|(one, _)| one).collect()
    }

    pub fn graupel_gorilla_encode(series: &[Series]) -> Vec<u8> {
        graupel_with(series, &graupel::codec::Gorilla)
    }

    pub fn graupel_chimp_encode(series: &[Series]) -> Vec<u8> {
        graupel_with(series, &graupel::codec::Chimp)
    }

    pub fn graupel_chimp128_encode(series: &[Series]) -> Vec<u8> {
        graupel_with(series, &graupel::codec::Chimp128)
    }

    pub fn graupel_elf_encode(series: &[Series]) -> Vec<u8> {
        graupel_with(series, &graupel::codec::Elf)
    }

    pub fn graupel_decimal_encode(series: &[Series]) -> Vec<u8> {
        graupel_with(series, &graupel::codec::Decimal)
    }

    pub fn graupel_auto_encode(series: &[Series]) -> Vec<u8> {
        graupel_with(series, &graupel::codec::Auto)
    }

    // ALP of the crate alp, with pco for the integers that it writes.

    fn alp_values(values: &[f64]) -> Vec<u8> {
        let (exponents, encoded, positions, patches, _) = alp::encode::<f64>(values, None);
        let mut out = vec![exponents.e, exponents.f];
        put_block(&mut out, &simple_compress(&encoded, &ChunkConfig::default()).expect("pco must compress."));
        put_block(&mut out, &simple_compress(&positions, &ChunkConfig::default()).expect("pco must compress."));
        put_block(&mut out, &simple_compress(&patches, &ChunkConfig::default()).expect("pco must compress."));
        out
    }

    fn alp_unvalues(bytes: &[u8]) -> Vec<f64> {
        let exponents = alp::Exponents { e: bytes[0], f: bytes[1] };
        let mut cursor = Cursor::new(&bytes[2..]);
        let encoded: Vec<i64> = simple_decompress(cursor.block()).expect("pco must decompress.");
        let positions: Vec<u64> = simple_decompress(cursor.block()).expect("pco must decompress.");
        let patches: Vec<f64> = simple_decompress(cursor.block()).expect("pco must decompress.");
        let mut values = alp::decode::<f64>(&encoded, exponents);
        for (position, value) in positions.iter().zip(patches) {
            values[*position as usize] = value;
        }
        values
    }

    pub fn alp_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &alp_values)
    }

    pub fn alp_decode(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, pco_untimes, alp_unvalues)
    }

    // fastalp, a second crate of ALP that packs its own integers.

    pub fn fastalp_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &|values| fastalp::compress(values))
    }

    pub fn fastalp_delta_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &|values| fastalp::compress_delta(values))
    }

    fn fastalp_unvalues(bytes: &[u8]) -> Vec<f64> {
        fastalp::decompress(bytes).expect("The block of fastalp must be correct.")
    }

    pub fn fastalp_decode(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, pco_untimes, fastalp_unvalues)
    }

    /// Prints the size of each column of values in pco, in xz, and in zstd,
    /// so a reader sees where a general compressor wins.
    pub fn per_column(series: &[Series]) {
        println!("| series | pco 12 | xz 9 | zstd 19 | brotli 11 | XOR shuffle xz 9 | pco 12 then zstd 19 alone |");
        println!("|---|---|---|---|---|---|---|");
        let mut sums = [0_usize; 6];
        for one in series {
            let raw: Vec<u8> = one.values.iter().flat_map(|value| value.to_bits().to_le_bytes()).collect();
            let mut planes = Vec::new();
            put_planes(&mut planes, &xor_words(&one.values));
            let sizes = [
                pco_with(12, DeltaSpec::Auto)(&one.values).len(),
                xz_c(&raw).len(),
                zstd_level(&raw, 19).len(),
                brotli11(&raw).len(),
                xz_c(&planes).len(),
                zstd_level(&pco_with(12, DeltaSpec::Auto)(&one.values), 19).len(),
            ];
            for (sum, size) in sums.iter_mut().zip(sizes) {
                *sum += size;
            }
            println!(
                "| {} {:?} | {} | {} | {} | {} | {} | {} |",
                one.signal, one.labels, sizes[0], sizes[1], sizes[2], sizes[3], sizes[4], sizes[5]
            );
        }
        println!("| sum | {} | {} | {} | {} | {} | {} |", sums[0], sums[1], sums[2], sums[3], sums[4], sums[5]);
    }

    // The smaller of pco and fastalp for each column, with one byte that
    // names the codec.

    fn mixed_values(values: &[f64]) -> Vec<u8> {
        let pco = pco_with(12, DeltaSpec::Auto)(values);
        let alp = fastalp::compress(values);
        let (tag, body) = if pco.len() <= alp.len() { (0, pco) } else { (1, alp) };
        let mut out = vec![tag];
        out.extend_from_slice(&body);
        out
    }

    fn mixed_unvalues(bytes: &[u8]) -> Vec<f64> {
        match bytes[0] {
            0 => pco_unvalues(&bytes[1..]),
            _ => fastalp_unvalues(&bytes[1..]),
        }
    }

    pub fn mixed_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &mixed_values)
    }

    pub fn mixed_decode(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, pco_untimes, mixed_unvalues)
    }

    // fpzip-rs, a port of the predictive coder FPZip.

    fn fpzip_values(values: &[f64]) -> Vec<u8> {
        let count = u32::try_from(values.len()).expect("A column fits in 32 bits.");
        fpzip_rs::compress_f64(values, count, 1, 1, 1).expect("fpzip-rs must compress.")
    }

    fn fpzip_unvalues(bytes: &[u8]) -> Vec<f64> {
        fpzip_rs::decompress_f64(bytes).expect("The block of fpzip-rs must be correct.")
    }

    pub fn fpzip_encode(series: &[Series]) -> Vec<u8> {
        frame(series, pco_times, &fpzip_values)
    }

    pub fn fpzip_decode(bytes: &[u8]) -> Vec<Series> {
        unframe(bytes, pco_untimes, fpzip_unvalues)
    }
}
