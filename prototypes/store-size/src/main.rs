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

/// The formats that the program measures, in the order of the report.
const FORMATS: [Format; 7] = [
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
];

fn main() {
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
    report(&series);
}

/// Returns the time of the collection that the first argument states.
fn collection_time() -> Duration {
    let Some(text) = std::env::args().nth(1) else {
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
}

/// Prints one row for each format.
fn table(series: &[Series]) {
    let samples: usize = series.iter().map(|one| one.times.len()).sum();
    println!(
        "| format | bytes | bytes of one sample | share of pairs | encode, nanoseconds for one sample | decode, nanoseconds for one sample | round trip | one hour, 33 series | 24 hours, 33 series |"
    );
    println!("|---|---|---|---|---|---|---|---|---|");

    let pairs_bytes = (FORMATS[0].encode)(series).len() as f64;
    for format in &FORMATS {
        let (encode_time, bytes) = median_time(|| (format.encode)(black_box(series)));
        let (decode_time, back) = median_time(|| (format.decode)(black_box(&bytes)));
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
