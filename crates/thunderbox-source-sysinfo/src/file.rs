//! The format of the store file, which holds the samples of the store on a
//! disk.
//!
//! The store file is one gzip stream. The bytes inside the stream are the form
//! that this module writes and reads. ADR 0185 in `docs/contributor/adr` states
//! the layout byte by byte. Each number is little-endian, which puts the lowest
//! byte first.
//!
//! The bytes hold a header, the names and the counts of the series, one shared
//! time column, and then the body of each series.
//!
//! The delta form writes the first moment as an `i64`. It then writes each
//! next moment less the moment before it, as an `i64`, with the wrap of
//! two's complement. A column of moments one second apart therefore repeats
//! the number 1000, and gzip stores such a run in a few bytes.
//!
//! The format keeps each bit of each moment and of each value. A value that is
//! not a number keeps its bits too, so a hole returns as a hole.

use std::collections::HashMap;
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufWriter, Read, Write};

use flate2::Compression;
use flate2::write::GzEncoder;
use flate2::{bufread, read::GzDecoder};
use thunderbox_core::Timestamp;

use crate::history::Samples;

/// The magic number at the start of the bytes inside the gzip stream.
pub const MAGIC: [u8; 8] = *b"TBXSTORE";

/// The version of the format that this module writes. It reads this version
/// alone.
pub const VERSION: u16 = 1;

/// The largest count of bytes inside the gzip stream that a read accepts.
///
/// The value is 1 GiB. A store of 24 hours of 56 series at one sample each
/// second holds about 38 MiB inside the stream. The limit stops a damaged file,
/// or a file of another program, before it takes all of the memory.
const MAX_INNER_BYTES: u64 = 1 << 30;

/// The largest count of samples that a read accepts, over all series of the
/// file.
///
/// The value is 134,217,728, which take 2 GiB of memory. [`MAX_INNER_BYTES`]
/// has room for the bits of as many values. Many series can share one run of
/// the column and one copy of the values. A small file can therefore state many
/// more samples than it holds bytes. ADR 0185 in `docs/contributor/adr` records
/// the limit.
const MAX_SAMPLES: usize = 1 << 27;

/// What the read of one file can still take. A file of several gzip streams has
/// one such value for all of its streams.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The count of bytes inside the gzip streams.
    pub bytes: u64,
    /// The count of samples, over all series.
    pub samples: usize,
}

impl Default for Limits {
    /// Returns the limits of a whole file.
    fn default() -> Self {
        Self {
            bytes: MAX_INNER_BYTES,
            samples: MAX_SAMPLES,
        }
    }
}

/// The form of the moments of a series that is a run of the shared column.
const TIMES_RUN: u8 = 0;

/// The form of the moments of a series that holds its own moments.
const TIMES_OWN: u8 = 1;

/// The form of the values of a series that holds the bits of each value.
const VALUES_BITS: u8 = 0;

/// The form of the values of a series that holds the index of an earlier
/// series with the same bits.
const VALUES_COPY: u8 = 1;

/// One series of the store: its name, and its samples in the order of time.
pub type Series = (String, Vec<(Timestamp, f64)>);

/// A fault that stops a read of the store file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The file is not a gzip stream, or the stream ends before its end mark.
    Gzip(String),
    /// The bytes inside the stream are more than the limit of a read.
    TooLarge,
    /// The headers of the series state more samples than the limit of a read.
    TooMany,
    /// The bytes inside the stream do not start with the magic number.
    Magic,
    /// The file holds a version of the format that this program does not
    /// read.
    Version(u16),
    /// The file holds the samples of another machine. The text is the key of
    /// that machine.
    Machine(String),
    /// The bytes end before the end of a field, or a field holds a value that
    /// the format forbids. The text names the field.
    Shape(&'static str),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gzip(cause) => write!(f, "The file is not a complete gzip stream. {cause}"),
            Self::TooLarge => write!(f, "The file holds more than 1 GiB of samples."),
            Self::TooMany => write!(f, "The file states more than 134,217,728 samples."),
            Self::Magic => write!(f, "The file does not start with the magic number TBXSTORE."),
            Self::Version(version) => write!(
                f,
                "The file holds version {version} of the format, and this program reads \
                 version {VERSION} alone."
            ),
            Self::Machine(key) => write!(
                f,
                "The file holds the samples of the machine {key:?}, and not of this machine."
            ),
            Self::Shape(field) => write!(f, "The field {field} of the file is not correct."),
        }
    }
}

impl std::error::Error for Fault {}

/// The size of the buffer between the encode and gzip, in bytes.
const BUFFER: usize = 64 * 1024;

/// Writes the store file: the bytes of the format for these series, through
/// gzip at the default level.
///
/// `series` holds the name and the samples of each series, in the order of the
/// names. The function writes no series that holds no sample. It gives the
/// bytes to gzip as it encodes them, so it never holds all of the bytes
/// inside the stream.
///
/// # Errors
///
/// This function returns an error when the writer returns one.
pub fn write(key: &str, series: &[(&str, &Samples)], out: impl Write) -> io::Result<()> {
    let mut encoder = GzEncoder::new(out, Compression::default());
    let mut buffer = BufWriter::with_capacity(BUFFER, &mut encoder);
    encode_into(key, series, &mut buffer)?;
    buffer.flush()?;
    drop(buffer);
    encoder.finish()?.flush()
}

/// Returns the bytes of the format for these series, before gzip.
///
/// The function writes the bytes that [`write`] gives to gzip.
#[cfg(test)]
pub fn encode(key: &str, series: &[(&str, &Samples)]) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(key, series, &mut out).expect("A write into memory must succeed.");
    out
}

/// Writes the bytes of the format for these series.
///
/// # Errors
///
/// This function returns an error when the writer returns one.
fn encode_into(key: &str, series: &[(&str, &Samples)], out: &mut impl Write) -> io::Result<()> {
    let series: Vec<(&str, &Samples)> = series
        .iter()
        .filter(|(_, samples)| !samples.is_empty())
        .copied()
        .collect();
    let column = shared_column(&series);
    out.write_all(&MAGIC)?;
    out.write_all(&VERSION.to_le_bytes())?;
    put_text(out, key)?;
    put_count(out, series.len())?;
    for (name, samples) in &series {
        put_text(out, name)?;
        put_count(out, samples.len())?;
    }
    put_count(out, column.len())?;
    put_moments(out, column.iter().copied())?;
    // The first series of each set of equal values, by a hash of its bits.
    let mut first_of: HashMap<u64, Vec<usize>> = HashMap::new();
    for (index, (_, samples)) in series.iter().enumerate() {
        match run_start(&column, samples) {
            Some(start) => {
                out.write_all(&[TIMES_RUN])?;
                put_count(out, start)?;
            }
            None => {
                out.write_all(&[TIMES_OWN])?;
                put_moments(out, samples.iter().map(|(at, _)| at))?;
            }
        }
        let hash = hash_of_values(samples);
        let earlier = first_of.get(&hash).and_then(|candidates| {
            candidates
                .iter()
                .copied()
                .find(|&other| same_values(series[other].1, samples))
        });
        match earlier {
            Some(other) => {
                out.write_all(&[VALUES_COPY])?;
                put_count(out, other)?;
            }
            None => {
                out.write_all(&[VALUES_BITS])?;
                for (_, value) in samples.iter() {
                    out.write_all(&value.to_bits().to_le_bytes())?;
                }
                first_of.entry(hash).or_default().push(index);
            }
        }
    }
    Ok(())
}

/// Writes a text as its length in a `u16` and its bytes.
///
/// A text longer than 65,535 bytes keeps its first 65,535 bytes. No name of a
/// series and no key of a machine reaches that length.
fn put_text(out: &mut impl Write, text: &str) -> io::Result<()> {
    let mut end = text.len().min(usize::from(u16::MAX));
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let length = u16::try_from(end).unwrap_or(u16::MAX);
    out.write_all(&length.to_le_bytes())?;
    out.write_all(&text.as_bytes()[..end])
}

/// Writes a count or an index as a `u32`.
///
/// A store holds far fewer than 4,294,967,295 samples, so the number always
/// fits. The function writes the largest `u32` for a number that does not fit,
/// and the read of such a file then returns an error.
fn put_count(out: &mut impl Write, count: usize) -> io::Result<()> {
    let count = u32::try_from(count).unwrap_or(u32::MAX);
    out.write_all(&count.to_le_bytes())
}

/// Writes moments in the delta form of the module comment.
fn put_moments(out: &mut impl Write, moments: impl Iterator<Item = Timestamp>) -> io::Result<()> {
    let mut before: Timestamp = 0;
    for (index, moment) in moments.enumerate() {
        let delta = if index == 0 {
            moment
        } else {
            moment.wrapping_sub(before)
        };
        out.write_all(&delta.to_le_bytes())?;
        before = moment;
    }
    Ok(())
}

/// Returns `true` when the moments of a series rise with no moment twice.
fn rises(samples: &Samples) -> bool {
    samples
        .iter()
        .zip(samples.iter().skip(1))
        .all(|((a, _), (b, _))| a < b)
}

/// Returns the shared time column: each moment of each series whose moments
/// rise, in order, with no moment twice.
///
/// A series whose moments do not rise holds its own moments in the file, so
/// its moments do not join the column.
fn shared_column(series: &[(&str, &Samples)]) -> Vec<Timestamp> {
    let mut column: Vec<Timestamp> = Vec::new();
    for (_, samples) in series {
        if !rises(samples) || run_start(&column, samples).is_some() {
            continue;
        }
        column = merge(&column, samples);
    }
    column
}

/// Returns the moments of a column and of a series, in order, with no moment
/// twice.
fn merge(column: &[Timestamp], samples: &Samples) -> Vec<Timestamp> {
    let mut out = Vec::with_capacity(column.len() + samples.len());
    let mut left = column.iter().copied().peekable();
    let mut right = samples.iter().map(|(at, _)| at).peekable();
    loop {
        let next = match (left.peek(), right.peek()) {
            (Some(&a), Some(&b)) if a < b => left.next(),
            (Some(&a), Some(&b)) if a > b => right.next(),
            (Some(_), Some(_)) => {
                right.next();
                left.next()
            }
            (Some(_), None) => left.next(),
            (None, Some(_)) => right.next(),
            (None, None) => None,
        };
        match next {
            Some(moment) => out.push(moment),
            None => return out,
        }
    }
}

/// Returns the index in `column` of the first moment of the series, when the
/// moments of the series are one run of the column.
fn run_start(column: &[Timestamp], samples: &Samples) -> Option<usize> {
    let first = samples.front()?.0;
    let start = column.binary_search(&first).ok()?;
    let run = column.get(start..start + samples.len())?;
    run.iter()
        .zip(samples.iter())
        .all(|(moment, (at, _))| *moment == at)
        .then_some(start)
}

/// Returns a hash of the count and of the bits of the values of a series.
fn hash_of_values(samples: &Samples) -> u64 {
    let mut hasher = DefaultHasher::new();
    samples.len().hash(&mut hasher);
    for (_, value) in samples.iter() {
        value.to_bits().hash(&mut hasher);
    }
    hasher.finish()
}

/// Returns `true` when two series hold the same count of values with the same
/// bits.
fn same_values(a: &Samples, b: &Samples) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|((_, x), (_, y))| x.to_bits() == y.to_bits())
}

/// Reads the bytes of the format, after gzip.
///
/// `key` is the key of this machine. The function returns each series in the
/// order of the file.
///
/// # Errors
///
/// This function returns a [`Fault`] in each of these cases:
///
/// - The bytes do not start with the magic number.
/// - The bytes hold another version, or the key of another machine.
/// - A field is cut, or it holds a value that the format forbids.
/// - The headers of the series state more samples than [`MAX_SAMPLES`].
pub fn decode(bytes: &[u8], key: &str) -> Result<Vec<Series>, Fault> {
    decode_at_most(bytes, key, MAX_SAMPLES)
}

/// Reads the bytes of the format, as [`decode`] does, with a limit of `limit`
/// samples over all series.
///
/// The function checks the sum of the counts before it reads the column, so a
/// file past the limit takes no memory for its samples.
pub fn decode_at_most(bytes: &[u8], key: &str, limit: usize) -> Result<Vec<Series>, Fault> {
    let mut cursor = Cursor { bytes, at: 0 };
    if cursor.take(MAGIC.len(), "magic number").ok() != Some(&MAGIC[..]) {
        return Err(Fault::Magic);
    }
    let version = u16::from_le_bytes(cursor.array("version")?);
    if version != VERSION {
        return Err(Fault::Version(version));
    }
    let own = cursor.text("key")?;
    if own != key {
        return Err(Fault::Machine(own));
    }
    let count = cursor.count("count of the series")?;
    let mut headers: Vec<(String, usize)> = Vec::new();
    let mut samples: usize = 0;
    for _ in 0..count {
        let name = cursor.text("name of a series")?;
        let length = cursor.count("count of the samples")?;
        if length == 0 {
            return Err(Fault::Shape("count of the samples"));
        }
        samples = samples.saturating_add(length);
        if samples > limit {
            return Err(Fault::TooMany);
        }
        headers.push((name, length));
    }
    let moments = cursor.count("count of the moments")?;
    let column = cursor.moments(moments, "time column")?;
    let mut series: Vec<Series> = Vec::with_capacity(headers.len());
    for (name, length) in headers {
        let times = match cursor.byte("form of the moments")? {
            TIMES_RUN => {
                let start = cursor.count("start of a run")?;
                column
                    .get(start..start.saturating_add(length))
                    .ok_or(Fault::Shape("start of a run"))?
                    .to_vec()
            }
            TIMES_OWN => cursor.moments(length, "moments of a series")?,
            _ => return Err(Fault::Shape("form of the moments")),
        };
        let values: Vec<f64> = match cursor.byte("form of the values")? {
            VALUES_BITS => {
                let raw = cursor.take(
                    length.checked_mul(8).ok_or(Fault::Shape("values"))?,
                    "values",
                )?;
                raw.as_chunks::<8>()
                    .0
                    .iter()
                    .map(|eight| f64::from_bits(u64::from_le_bytes(*eight)))
                    .collect()
            }
            VALUES_COPY => {
                let other = cursor.count("index of a copy")?;
                match series.get(other) {
                    Some((_, samples)) if samples.len() == length => {
                        samples.iter().map(|(_, value)| *value).collect()
                    }
                    _ => return Err(Fault::Shape("index of a copy")),
                }
            }
            _ => return Err(Fault::Shape("form of the values")),
        };
        series.push((name, times.into_iter().zip(values).collect()));
    }
    if cursor.at != bytes.len() {
        return Err(Fault::Shape("end"));
    }
    Ok(series)
}

/// A position inside the bytes that [`decode`] reads.
struct Cursor<'a> {
    /// The bytes inside the gzip stream.
    bytes: &'a [u8],
    /// The index of the next byte.
    at: usize,
}

impl<'a> Cursor<'a> {
    /// Reads the next `length` bytes.
    ///
    /// # Errors
    ///
    /// Returns [`Fault::Shape`] with the name of the field when fewer bytes
    /// remain.
    fn take(&mut self, length: usize, field: &'static str) -> Result<&'a [u8], Fault> {
        let end = self.at.checked_add(length).ok_or(Fault::Shape(field))?;
        let slice = self.bytes.get(self.at..end).ok_or(Fault::Shape(field))?;
        self.at = end;
        Ok(slice)
    }

    /// Reads the next `N` bytes as an array.
    fn array<const N: usize>(&mut self, field: &'static str) -> Result<[u8; N], Fault> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N, field)?);
        Ok(out)
    }

    /// Reads one byte.
    fn byte(&mut self, field: &'static str) -> Result<u8, Fault> {
        Ok(self.array::<1>(field)?[0])
    }

    /// Reads a count or an index that [`put_count`] wrote.
    fn count(&mut self, field: &'static str) -> Result<usize, Fault> {
        usize::try_from(u32::from_le_bytes(self.array(field)?)).map_err(|_| Fault::Shape(field))
    }

    /// Reads a text that [`put_text`] wrote.
    fn text(&mut self, field: &'static str) -> Result<String, Fault> {
        let length = usize::from(u16::from_le_bytes(self.array(field)?));
        let bytes = self.take(length, field)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| Fault::Shape(field))
    }

    /// Reads `count` moments that [`put_moments`] wrote.
    ///
    /// The function checks the length before it reserves memory, so a count
    /// in a damaged file cannot reserve more memory than the file holds.
    fn moments(&mut self, count: usize, field: &'static str) -> Result<Vec<Timestamp>, Fault> {
        let raw = self.take(count.checked_mul(8).ok_or(Fault::Shape(field))?, field)?;
        let mut before: Timestamp = 0;
        Ok(raw
            .as_chunks::<8>()
            .0
            .iter()
            .enumerate()
            .map(|(index, eight)| {
                let delta = i64::from_le_bytes(*eight);
                let moment = if index == 0 {
                    delta
                } else {
                    before.wrapping_add(delta)
                };
                before = moment;
                moment
            })
            .collect())
    }
}

/// Writes the bytes of the format through gzip at the default level.
///
/// # Errors
///
/// This function returns an error when the writer returns one.
#[cfg(test)]
pub fn compress(inner: &[u8], out: impl Write) -> io::Result<()> {
    let mut encoder = GzEncoder::new(out, Compression::default());
    encoder.write_all(inner)?;
    encoder.finish()?.flush()
}

/// The two bytes at the start of each gzip stream.
const GZIP: [u8; 2] = [0x1f, 0x8b];

/// Returns `true` when `file` starts as a store file does.
///
/// A store file is a gzip stream whose content starts with [`MAGIC`]. The
/// function reads the start of the file alone. A damaged stream can end before
/// the last byte of the magic number. The function then returns `true` when the
/// bytes before that point agree with the magic number.
///
/// # Errors
///
/// This function returns an error when the read of the first two bytes returns
/// one.
pub fn starts_as_store(mut file: impl Read) -> io::Result<bool> {
    let mut head = Vec::new();
    file.by_ref().take(2).read_to_end(&mut head)?;
    if head != GZIP {
        return Ok(false);
    }
    let mut start = Vec::new();
    // A fault of the stream ends the read, and the bytes before the fault stay
    // in the vector.
    let _ = GzDecoder::new(head.chain(file))
        .take(MAGIC.len() as u64)
        .read_to_end(&mut start);
    Ok(MAGIC.starts_with(&start))
}

/// Reads a gzip stream, and returns the bytes inside it.
///
/// # Errors
///
/// This function returns [`Fault::Gzip`] for a stream that is not gzip or that
/// ends early, and [`Fault::TooLarge`] for more bytes than the limit.
pub fn decompress(file: &[u8]) -> Result<Vec<u8>, Fault> {
    decompress_at_most(file, MAX_INNER_BYTES)
}

/// Returns the room that the buffer of [`decompress`] takes before the read,
/// in bytes.
///
/// The last four bytes of a gzip stream state the count of the bytes inside it.
/// A buffer of that size and one byte does not grow during the read. A buffer
/// that grows takes a larger block at each step, and the allocator of macOS
/// kept each smaller block. ADR 0219 in `docs/contributor/adr` records the
/// measurement.
///
/// The count is a hint alone, because a damaged file can state any number.
/// The room is therefore never more than `limit` and one byte.
fn room_of(file: &[u8], limit: u64) -> usize {
    let stated = file
        .last_chunk::<4>()
        .map_or(0, |four| u64::from(u32::from_le_bytes(*four)));
    usize::try_from(stated.min(limit))
        .unwrap_or(0)
        .saturating_add(1)
}

/// Reads a gzip stream, as [`decompress`] does, with a limit of `limit` bytes
/// inside it. A test passes a small limit.
fn decompress_at_most(file: &[u8], limit: u64) -> Result<Vec<u8>, Fault> {
    let mut inner = Vec::new();
    // A reserve that the system refuses leaves a buffer that grows.
    let _ = inner.try_reserve_exact(room_of(file, limit));
    GzDecoder::new(file)
        .take(limit.saturating_add(1))
        .read_to_end(&mut inner)
        .map_err(|error| Fault::Gzip(error.to_string()))?;
    if inner.len() as u64 > limit {
        return Err(Fault::TooLarge);
    }
    Ok(inner)
}

/// A fault that stops the read of the first gzip stream of some bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstFault {
    /// The bytes end before the end of the stream.
    Cut,
    /// The bytes are no gzip stream, or the stream is damaged.
    Broken,
    /// The bytes inside the stream are more than the limit.
    TooLarge,
}

/// Reads the first gzip stream of `file` into `inner`, which is empty, and
/// returns the count of the bytes of that stream in `file`.
///
/// More streams can follow the first one. After an error, `inner` holds the bytes
/// that the read produced before it.
///
/// # Errors
///
/// This function returns a [`FirstFault`] for a stream that is not gzip, that
/// ends early, or that holds more than `limit` bytes inside it.
pub fn decompress_first(file: &[u8], limit: u64, inner: &mut Vec<u8>) -> Result<usize, FirstFault> {
    let mut stream = bufread::GzDecoder::new(file).take(limit.saturating_add(1));
    stream
        .read_to_end(inner)
        .map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof => FirstFault::Cut,
            _ => FirstFault::Broken,
        })?;
    if inner.len() as u64 > limit {
        return Err(FirstFault::TooLarge);
    }
    let rest = stream.into_inner().into_inner();
    Ok(file.len() - rest.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;

    const KEY: &str = "test-machine";

    /// Returns a series from a list of samples.
    fn series_of(samples: &[(Timestamp, f64)]) -> Samples {
        samples.iter().copied().collect()
    }

    /// Writes the series, reads them again, and returns them.
    fn round_trip(series: &[(&str, Samples)]) -> Vec<Series> {
        let refs: Vec<(&str, &Samples)> = series
            .iter()
            .map(|(name, samples)| (*name, samples))
            .collect();
        let mut file = Vec::new();
        write(KEY, &refs, &mut file).expect("A write into memory must succeed.");
        decode(
            &decompress(&file).expect("The stream must be correct."),
            KEY,
        )
        .expect("The file must load.")
    }

    /// Returns the bits of each moment and of each value of the series.
    fn bits(series: &[Series]) -> Vec<(String, Vec<(Timestamp, u64)>)> {
        series
            .iter()
            .map(|(name, samples)| {
                (
                    name.clone(),
                    samples.iter().map(|(at, v)| (*at, v.to_bits())).collect(),
                )
            })
            .collect()
    }

    /// Returns the series of the input as owned values.
    fn owned(series: &[(&str, Samples)]) -> Vec<Series> {
        series
            .iter()
            .map(|(name, samples)| ((*name).to_string(), samples.iter().collect()))
            .collect()
    }

    /// The samples of a machine: two series on one shared column, a later
    /// series, a copy, a hole, and values at the ends of the range of `f64`.
    fn mixed() -> Vec<(&'static str, Samples)> {
        let column: Vec<Timestamp> = (0..20).map(|i| 1_700_000_000_000 + i * 1000).collect();
        let cpu: Vec<(Timestamp, f64)> = column
            .iter()
            .enumerate()
            .map(|(i, at)| (*at, (i as f64).sin() * 100.0))
            .collect();
        let zeros: Vec<(Timestamp, f64)> = column.iter().map(|at| (*at, 0.0)).collect();
        // The series of the temperature starts at the sixth moment, and it
        // holds a hole with the bits of a signal NaN.
        let temperature: Vec<(Timestamp, f64)> = column[5..]
            .iter()
            .enumerate()
            .map(|(i, at)| {
                let value = if i == 3 {
                    f64::from_bits(0x7ff0_0000_0000_0001)
                } else {
                    40.0 + i as f64 / 3.0
                };
                (*at, value)
            })
            .collect();
        let edges = vec![
            (column[0], f64::MAX),
            (column[1], f64::MIN_POSITIVE),
            (column[2], -0.0),
            (column[3], f64::INFINITY),
            (column[4], f64::NEG_INFINITY),
            (column[5], f64::NAN),
        ];
        vec![
            ("cpu", series_of(&cpu)),
            ("edges", series_of(&edges)),
            ("network.rx.if.eth0", series_of(&zeros)),
            ("network.tx.if.eth0", series_of(&zeros)),
            ("temperature.core.0", series_of(&temperature)),
        ]
    }

    #[test]
    fn each_moment_and_each_value_returns_with_the_same_bits() {
        let input = mixed();
        let output = round_trip(&input);
        assert_eq!(
            bits(&output),
            bits(&owned(&input)),
            "The file must return each sample with the same bits, in the same order."
        );
    }

    #[test]
    fn the_write_gives_gzip_the_bytes_of_the_encode() {
        let input = mixed();
        let refs: Vec<(&str, &Samples)> = input
            .iter()
            .map(|(name, samples)| (*name, samples))
            .collect();
        let mut file = Vec::new();
        write(KEY, &refs, &mut file).unwrap();
        assert_eq!(
            decompress(&file).unwrap(),
            encode(KEY, &refs),
            "The stream must hold the bytes of the layout of ADR 0185."
        );
    }

    #[test]
    fn a_series_of_several_blocks_returns_with_the_same_bits() {
        // The store drops the first 500 samples, so the first block starts
        // after a part that the series dropped. The series ends inside its
        // fourth block.
        let mut history = History::with_duration(3_000_000);
        for second in 0..3_501 {
            history.push("cpu", second * 1000, (second as f64).sqrt());
            if second >= 2_000 {
                history.push("late", second * 1000, 1.0);
            }
        }
        let snapshot = history.snapshot();
        let refs: Vec<(&str, &Samples)> = snapshot
            .iter()
            .map(|(name, samples)| (name.as_str(), samples))
            .collect();
        let mut file = Vec::new();
        write(KEY, &refs, &mut file).unwrap();
        let output = decode(&decompress(&file).unwrap(), KEY).unwrap();
        let expected: Vec<Series> = snapshot
            .iter()
            .map(|(name, samples)| (name.clone(), samples.iter().collect()))
            .collect();
        assert_eq!(
            output[0].1.len(),
            3_001,
            "The series cpu must keep 3,001 samples."
        );
        assert_eq!(
            bits(&output),
            bits(&expected),
            "Each sample of each block must return with the same bits."
        );
    }

    #[test]
    fn a_hole_returns_as_a_hole() {
        let output = round_trip(&[(
            "temperature",
            series_of(&[(1_000, f64::NAN), (2_000, 41.0)]),
        )]);
        assert!(output[0].1[0].1.is_nan(), "A hole must return as a hole.");
        assert_eq!(output[0].1[1], (2_000, 41.0));
    }

    #[test]
    fn a_series_with_moments_of_its_own_returns_with_the_same_moments() {
        // The series `late` holds two samples at one moment and a moment that
        // the column of the other series does not hold. It is no run of the
        // shared column.
        let input = vec![
            (
                "cpu",
                series_of(&[(1_000, 1.0), (2_000, 2.0), (3_000, 3.0)]),
            ),
            (
                "late",
                series_of(&[(2_000, 1.0), (2_000, 2.0), (2_500, 3.0)]),
            ),
            ("back", series_of(&[(i64::MAX, 1.0), (i64::MIN, 2.0)])),
        ];
        assert_eq!(bits(&round_trip(&input)), bits(&owned(&input)));
    }

    #[test]
    fn a_series_with_no_sample_is_not_in_the_file() {
        let input = vec![
            ("cpu", series_of(&[(1_000, 1.0)])),
            ("empty", series_of(&[])),
        ];
        let output = round_trip(&input);
        assert_eq!(output.len(), 1, "The file must hold no empty series.");
        assert_eq!(output[0].0, "cpu");
    }

    #[test]
    fn an_empty_store_returns_as_an_empty_store() {
        assert!(round_trip(&[]).is_empty());
    }

    /// Returns the bytes of the format for the series, before gzip.
    fn inner(series: &[(&str, Samples)]) -> Vec<u8> {
        let refs: Vec<(&str, &Samples)> = series
            .iter()
            .map(|(name, samples)| (*name, samples))
            .collect();
        encode(KEY, &refs)
    }

    #[test]
    fn the_bytes_follow_the_layout_of_the_record() {
        // Two series on one column of three moments. The second series holds
        // the same values as the first, so it is a copy.
        let samples = series_of(&[(1_000, 1.5), (2_000, 2.5), (3_000, 3.5)]);
        let bytes = inner(&[("a", samples.clone()), ("b", samples)]);
        let mut expected = Vec::new();
        expected.extend_from_slice(b"TBXSTORE");
        expected.extend_from_slice(&1_u16.to_le_bytes());
        expected.extend_from_slice(&(KEY.len() as u16).to_le_bytes());
        expected.extend_from_slice(KEY.as_bytes());
        expected.extend_from_slice(&2_u32.to_le_bytes());
        for name in ["a", "b"] {
            expected.extend_from_slice(&1_u16.to_le_bytes());
            expected.extend_from_slice(name.as_bytes());
            expected.extend_from_slice(&3_u32.to_le_bytes());
        }
        expected.extend_from_slice(&3_u32.to_le_bytes());
        for moment in [1_000_i64, 1_000, 1_000] {
            expected.extend_from_slice(&moment.to_le_bytes());
        }
        // The series `a`: a run from index 0, and the bits of each value.
        expected.push(0);
        expected.extend_from_slice(&0_u32.to_le_bytes());
        expected.push(0);
        for value in [1.5_f64, 2.5, 3.5] {
            expected.extend_from_slice(&value.to_bits().to_le_bytes());
        }
        // The series `b`: a run from index 0, and a copy of the series 0.
        expected.push(0);
        expected.extend_from_slice(&0_u32.to_le_bytes());
        expected.push(1);
        expected.extend_from_slice(&0_u32.to_le_bytes());
        assert_eq!(
            bytes, expected,
            "The bytes must follow the layout of ADR 0185."
        );
    }

    #[test]
    fn a_series_that_starts_later_is_a_run_from_a_later_index() {
        let bytes = inner(&[
            ("a", series_of(&[(1_000, 1.0), (2_000, 2.0), (3_000, 3.0)])),
            ("b", series_of(&[(2_000, 7.0), (3_000, 8.0)])),
        ]);
        // The header: 8 + 2 + 2 + 12 + 4, then 7 for each series. The column:
        // 4 + 24. The body of `a`: 1 + 4 + 1 + 24.
        let body_of_b = 8 + 2 + 2 + KEY.len() + 4 + 7 + 7 + 4 + 24 + 30;
        assert_eq!(
            bytes[body_of_b], 0,
            "The series b must be a run of the column."
        );
        assert_eq!(
            bytes[body_of_b + 1..body_of_b + 5],
            1_u32.to_le_bytes(),
            "The run of b must start at the second moment of the column."
        );
    }

    #[test]
    fn a_copy_needs_the_same_bits_and_the_same_count() {
        let zero = series_of(&[(1_000, 0.0), (2_000, 0.0)]);
        let minus_zero = series_of(&[(1_000, -0.0), (2_000, 0.0)]);
        let shorter = series_of(&[(2_000, 0.0)]);
        let output = round_trip(&[("a", zero), ("b", minus_zero), ("c", shorter)]);
        assert_eq!(
            output[1].1[0].1.to_bits(),
            (-0.0_f64).to_bits(),
            "A value of -0 equals 0, and it is still no copy of 0."
        );
        assert_eq!(output[2].1, vec![(2_000, 0.0)]);
    }

    #[test]
    fn a_copy_takes_fewer_bytes_than_the_bits_of_each_value() {
        let samples: Vec<(Timestamp, f64)> = (0..100).map(|i| (i * 1000, i as f64)).collect();
        let one = inner(&[("a", series_of(&samples))]);
        let two = inner(&[("a", series_of(&samples)), ("b", series_of(&samples))]);
        assert!(
            two.len() < one.len() + 20,
            "A copy must cost a header and an index alone. {} against {}",
            two.len(),
            one.len()
        );
    }

    #[test]
    fn a_column_of_one_second_takes_few_bytes_after_gzip() {
        // One day of one series at one sample each second, with the value 0.
        let samples: Vec<(Timestamp, f64)> = (0..86_400)
            .map(|i| (1_700_000_000_000 + i * 1000, 0.0))
            .collect();
        let mut file = Vec::new();
        compress(&inner(&[("a", series_of(&samples))]), &mut file).unwrap();
        assert!(
            file.len() < 4_000,
            "The delta form must let gzip store a regular column in a few bytes. {}",
            file.len()
        );
    }

    /// A generator of numbers that a test repeats: the xorshift of 64 bits.
    struct Noise(u64);

    impl Noise {
        /// Returns the next number from 0 to 1.
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    /// The start of the made-up day of the tests of the size.
    const DAY_START: Timestamp = 1_767_225_600_000;

    /// Returns a made-up day of the three series of the load average, with
    /// one sample each second.
    ///
    /// The count of the tasks that want a core moves by one step at random.
    /// It rises to 300 tasks for 10 minutes two times in the day. The
    /// kernel computes the three averages each 5 seconds with the factors of
    /// 1, 5, and 15 minutes, so 5 samples in a row hold the same values.
    /// `round` gives the form of the values: macOS gives a multiple of 1/2048,
    /// and the text of `/proc/loadavg` on Linux gives two decimal places.
    fn load_day(round: impl Fn(f64) -> f64) -> [Vec<(Timestamp, f64)>; 3] {
        let factors = [60.0_f64, 300.0, 900.0].map(|seconds| (-5.0 / seconds).exp());
        let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
        let mut tasks: f64 = 2.0;
        let mut load = [0.5_f64; 3];
        let mut out: [Vec<(Timestamp, f64)>; 3] = Default::default();
        for second in 0..86_400_i64 {
            if second % 5 == 0 {
                let step = noise.next();
                tasks = (tasks + if step < 0.5 { -1.0 } else { 1.0 }).clamp(0.0, 12.0);
                let busy = (30_000..30_600).contains(&second) || (60_000..60_600).contains(&second);
                let now = if busy { 300.0 } else { tasks };
                for (value, factor) in load.iter_mut().zip(factors) {
                    *value = *value * factor + now * (1.0 - factor);
                }
            }
            for (series, value) in out.iter_mut().zip(load) {
                series.push((DAY_START + second * 1000, round(value)));
            }
        }
        out
    }

    /// Returns the bytes of the store file for these series.
    fn file_bytes(series: &[(&str, Samples)]) -> usize {
        let refs: Vec<(&str, &Samples)> = series
            .iter()
            .map(|(name, samples)| (*name, samples))
            .collect();
        let mut file = Vec::new();
        write(KEY, &refs, &mut file).expect("A write into memory must succeed.");
        file.len()
    }

    /// The three series of the load average of one day add less than 256 KiB
    /// to the store file. The repeats of a value cost less than the values
    /// themselves, so a sample each second costs less than two times a sample
    /// each 5 seconds. ADR 0198 in `docs/contributor/adr` gives the
    /// measured bytes of each form.
    #[test]
    fn the_three_series_of_the_load_of_one_day_add_less_than_256_kib_to_the_store_file() {
        let mut noise = Noise(7);
        let cpu: Vec<(Timestamp, f64)> = (0..86_400)
            .map(|second| {
                (
                    DAY_START + second * 1000,
                    (noise.next() * 10_000.0).round() / 100.0,
                )
            })
            .collect();
        let before = file_bytes(&[("cpu", series_of(&cpu))]);
        let mac = |value: f64| (value * 2048.0).round() / 2048.0;
        let linux = |value: f64| (value * 100.0).round() / 100.0;
        for (system, day) in [("macOS", load_day(mac)), ("Linux", load_day(linux))] {
            let mut series = vec![("cpu", series_of(&cpu))];
            for (name, samples) in ["load.1m", "load.5m", "load.15m"].into_iter().zip(&day) {
                series.push((name, series_of(samples)));
            }
            let added = file_bytes(&series) - before;
            println!("The load of one day on {system} adds {added} bytes to {before} bytes.");
            assert!(
                added < 256 * 1024,
                "The load of one day on {system} adds {added} bytes to a file of {before} bytes."
            );
            // The design that ADR 0198 rejected: a series of the load with its
            // own step of 5 seconds, one sample for each value of the kernel.
            let mut series = vec![("cpu", series_of(&cpu))];
            for (name, samples) in ["load.1m", "load.5m", "load.15m"].into_iter().zip(&day) {
                let each_5s: Vec<(Timestamp, f64)> = samples.iter().copied().step_by(5).collect();
                series.push((name, series_of(&each_5s)));
            }
            let own_step = file_bytes(&series) - before;
            println!("A step of 5 seconds on {system} adds {own_step} bytes.");
            assert!(
                added < own_step * 2,
                "A repeat of a value must cost little: {added} bytes for 1 second and \
                 {own_step} bytes for 5 seconds on {system}."
            );
        }
    }

    #[test]
    fn a_wrong_magic_number_returns_an_error() {
        let mut bytes = inner(&mixed());
        bytes[0] = b'X';
        assert_eq!(decode(&bytes, KEY), Err(Fault::Magic));
    }

    #[test]
    fn a_newer_version_returns_an_error() {
        let mut bytes = inner(&mixed());
        bytes[8..10].copy_from_slice(&2_u16.to_le_bytes());
        assert_eq!(decode(&bytes, KEY), Err(Fault::Version(2)));
    }

    #[test]
    fn the_key_of_another_machine_returns_an_error() {
        let bytes = inner(&mixed());
        assert_eq!(
            decode(&bytes, "other-machine"),
            Err(Fault::Machine(KEY.to_string()))
        );
    }

    #[test]
    fn each_cut_of_the_bytes_returns_an_error_and_no_panic() {
        let bytes = inner(&mixed());
        for length in 0..bytes.len() {
            assert!(
                decode(&bytes[..length], KEY).is_err(),
                "A cut after {length} bytes must return an error."
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(
            decode(&longer, KEY),
            Err(Fault::Shape("end")),
            "A byte after the last series must return an error."
        );
    }

    #[test]
    fn a_damaged_byte_returns_an_error_or_a_store_and_no_panic() {
        let bytes = inner(&mixed());
        for at in 0..bytes.len() {
            for value in [0x00, 0x01, 0x7f, 0xff] {
                let mut damaged = bytes.clone();
                damaged[at] = value;
                let _ = decode(&damaged, KEY);
            }
        }
    }

    #[test]
    fn a_small_file_that_states_too_many_samples_returns_an_error() {
        // Each series names the same run and the same copy, so each one costs
        // 16 bytes of the file and states 1,000 samples.
        let samples: Samples = (0..1_000).map(|i| (i, 0.0)).collect();
        let names: Vec<String> = (0..300).map(|i| format!("{i:03}")).collect();
        let series: Vec<(&str, &Samples)> = names.iter().map(|n| (n.as_str(), &samples)).collect();
        let bytes = encode(KEY, &series);
        assert!(
            bytes.len() < 30_000,
            "The file must be small. {}",
            bytes.len()
        );
        assert_eq!(
            decode_at_most(&bytes, KEY, 299_999).map(|read| read.len()),
            Err(Fault::TooMany),
            "A file of one sample more than the limit must return an error."
        );
        assert_eq!(
            decode_at_most(&bytes, KEY, 300_000).map(|read| read.len()),
            Ok(300),
            "A file of exactly the limit must return its samples."
        );
    }

    #[test]
    fn the_limit_of_the_samples_counts_before_the_read_of_the_column() {
        // The file ends after the headers, so only the sum can give this fault.
        let headers = |counts: &[usize]| {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&MAGIC);
            bytes.extend_from_slice(&VERSION.to_le_bytes());
            put_text(&mut bytes, KEY).unwrap();
            put_count(&mut bytes, counts.len()).unwrap();
            for count in counts {
                put_text(&mut bytes, "a").unwrap();
                put_count(&mut bytes, *count).unwrap();
            }
            bytes
        };
        assert_eq!(
            decode(&headers(&[MAX_SAMPLES, 1]), KEY),
            Err(Fault::TooMany)
        );
        assert_eq!(
            decode(&headers(&[MAX_SAMPLES - 1, 1]), KEY),
            Err(Fault::Shape("count of the moments")),
            "The limit itself must pass."
        );
    }

    /// One day of 388 series at the shortest step of the option `collect`,
    /// which is 250 ms, fits the limit. So does one day of 1,553 series at one
    /// sample each second.
    #[test]
    fn the_limit_of_the_samples_accepts_a_day_of_a_large_machine() {
        let each_day = |step_ms: usize| 86_400_000 / step_ms;
        assert!(388 * each_day(250) <= MAX_SAMPLES);
        assert!(1_553 * each_day(1_000) <= MAX_SAMPLES);
    }

    #[test]
    fn a_run_past_the_end_of_the_column_returns_an_error() {
        let bytes = inner(&[("a", series_of(&[(1_000, 1.0), (2_000, 2.0)]))]);
        // The start of the run of `a` sits after the column.
        let start = 8 + 2 + 2 + KEY.len() + 4 + 7 + 4 + 16 + 1;
        let mut damaged = bytes.clone();
        damaged[start..start + 4].copy_from_slice(&1_u32.to_le_bytes());
        assert_eq!(decode(&damaged, KEY), Err(Fault::Shape("start of a run")));
    }

    #[test]
    fn the_buffer_of_the_bytes_inside_a_gzip_stream_does_not_grow() {
        // A buffer that grows by doubles would end with twice this size.
        let inner = vec![7_u8; (1 << 20) + 5];
        let mut stream = Vec::new();
        compress(&inner, &mut stream).unwrap();
        let read = decompress(&stream).expect("The stream is correct.");
        assert_eq!(read, inner);
        assert!(
            read.capacity() <= inner.len() + 1,
            "The buffer must take its whole room before the read. It holds {} bytes for \
             {} bytes.",
            read.capacity(),
            inner.len()
        );
    }

    #[test]
    fn the_room_of_the_buffer_follows_the_count_of_the_stream_up_to_the_limit() {
        let mut stream = Vec::new();
        compress(&[7_u8; 5000], &mut stream).unwrap();
        assert_eq!(room_of(&stream, MAX_INNER_BYTES), 5001);
        assert_eq!(
            room_of(&stream, 100),
            101,
            "A file can state any count, so the limit must hold."
        );
        assert_eq!(room_of(&[0xff, 0xff, 0xff, 0xff], 100), 101);
        assert_eq!(
            room_of(&[1, 2, 3], MAX_INNER_BYTES),
            1,
            "A short file states no count."
        );
    }

    #[test]
    fn a_stream_with_more_bytes_than_the_limit_returns_an_error() {
        let mut stream = Vec::new();
        compress(&[7_u8; 100], &mut stream).unwrap();
        assert_eq!(
            decompress_at_most(&stream, 100).map(|inner| inner.len()),
            Ok(100),
            "A stream of exactly the limit must return its bytes."
        );
        assert_eq!(
            decompress_at_most(&stream, 99),
            Err(Fault::TooLarge),
            "A stream of one byte more than the limit must return an error."
        );
    }

    #[test]
    fn the_compare_after_the_hash_reads_the_bits_and_the_count() {
        // Two lists with the same hash reach this compare alone, so no test of
        // the whole format can reach it. The test calls it directly.
        let plus = series_of(&[(1_000, 0.0)]);
        let minus = series_of(&[(1_000, -0.0)]);
        let hole = series_of(&[(1_000, f64::NAN)]);
        let longer = series_of(&[(1_000, 0.0), (2_000, 0.0)]);
        assert!(same_values(&plus, &plus.clone()));
        assert!(
            same_values(&hole, &hole.clone()),
            "A hole must equal the same hole."
        );
        assert!(!same_values(&plus, &minus), "The sign of a zero is a bit.");
        assert!(!same_values(&plus, &longer), "The count must be the same.");
    }

    #[test]
    fn a_value_of_zero_and_a_value_of_minus_zero_are_not_a_copy() {
        let plus = series_of(&[(1_000, 0.0), (2_000, 1.0)]);
        let minus = series_of(&[(1_000, -0.0), (2_000, 1.0)]);
        let inner = encode(KEY, &[("a", &plus), ("b", &minus)]);
        let series = decode(&inner, KEY).unwrap();
        let bits = |samples: &Vec<(Timestamp, f64)>| -> Vec<u64> {
            samples.iter().map(|(_, value)| value.to_bits()).collect()
        };
        assert_eq!(
            bits(&series[0].1),
            vec![0.0_f64.to_bits(), 1.0_f64.to_bits()]
        );
        assert_eq!(
            bits(&series[1].1),
            vec![(-0.0_f64).to_bits(), 1.0_f64.to_bits()],
            "The sign of the zero must return, so the second series is no copy."
        );
    }

    #[test]
    fn a_cut_gzip_stream_returns_an_error() {
        let mut file = Vec::new();
        compress(&inner(&mixed()), &mut file).unwrap();
        for length in [0, 5, file.len() / 2, file.len() - 1] {
            assert!(
                matches!(decompress(&file[..length]), Err(Fault::Gzip(_))),
                "A gzip stream cut after {length} bytes must return an error."
            );
        }
        assert!(matches!(decompress(b"plain text"), Err(Fault::Gzip(_))));
    }
}

#[cfg(test)]
#[path = "file_properties.rs"]
mod properties;
