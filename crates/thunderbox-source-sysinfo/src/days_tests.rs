//! The tests of the day files. ADR 0231 in `docs/contributor/adr` records the
//! rules. The properties take a fixed seed, as ADR 0230 states.

use std::os::unix::fs::PermissionsExt;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;
use proptest::test_runner::{RngSeed, contextualize_config};

use super::*;
use crate::history::Samples;

const KEY: &str = "test-machine";

/// The first moment of 2026-12-31 in UTC.
const START: Timestamp = 1_798_675_200_000;

/// The moments of 2026-12-31 in UTC.
const TODAY: Range<Timestamp> = START..START + DAY_MS;

/// The samples of one series.
type OneSeries = Vec<(Timestamp, f64)>;

/// Returns a chunk of the series `cpu` and `memory`, which hold the same
/// samples.
fn chunk(key: &str, samples: &[(Timestamp, f64)]) -> Vec<u8> {
    let samples: Samples = samples.iter().copied().collect();
    let mut out = Vec::new();
    file::write(key, &[("cpu", &samples), ("memory", &samples)], &mut out)
        .expect("A write into memory must succeed.");
    out
}

/// Returns a chunk with the version `version` of the format.
fn chunk_of_version(version: u16) -> Vec<u8> {
    let samples: Samples = [(START, 1.0)].into_iter().collect();
    let mut inner = file::encode(KEY, &[("cpu", &samples)]);
    inner[8..10].copy_from_slice(&version.to_le_bytes());
    let mut out = Vec::new();
    file::compress(&inner, &mut out).unwrap();
    out
}

/// Returns `count` samples, one each second from the second `first` of the day.
fn run(first: i64, count: i64) -> OneSeries {
    (first..first + count)
        .map(|second| (START + second * 1000, second as f64))
        .collect()
}

/// Reads the chunks with the usual limits, and returns the series `cpu`.
fn cpu(bytes: &[u8]) -> OneSeries {
    cpu_within(bytes, Limits::default())
}

fn cpu_within(bytes: &[u8], limits: Limits) -> OneSeries {
    let mut joined = read_chunks(bytes, KEY, &TODAY, limits);
    joined.remove("cpu").unwrap_or_default()
}

/// Returns the moment and the bits of each sample.
fn bits(samples: &[(Timestamp, f64)]) -> Vec<(Timestamp, u64)> {
    samples.iter().map(|(at, v)| (*at, v.to_bits())).collect()
}

#[test]
fn the_name_of_a_day_file_ends_in_the_date_of_the_utc_day() {
    for (day, name) in [
        (0, ".1970-01-01"),
        (-1, ".1969-12-31"),
        (11_016, ".2000-02-29"),
        (11_017, ".2000-03-01"),
        (19_782, ".2024-02-29"),
        (20_453, ".2025-12-31"),
        (20_454, ".2026-01-01"),
        (20_818, ".2026-12-31"),
        (47_540, ".2100-02-28"),
        (47_541, ".2100-03-01"),
    ] {
        assert_eq!(suffix(day), name);
    }
    assert_eq!(START / DAY_MS, 20_818);
    assert_eq!(
        file_of(Path::new("/state/a"), -1),
        PathBuf::from("/state/a.1969-12-31")
    );
    assert_eq!(
        file_of(Path::new("/state/sysinfo-a.bin.gz"), START + DAY_MS - 1),
        PathBuf::from("/state/sysinfo-a.bin.gz.2026-12-31")
    );
}

#[test]
fn the_chunks_of_a_file_give_their_samples_in_order() {
    let bytes = [chunk(KEY, &run(0, 60)), chunk(KEY, &run(60, 60))].concat();
    assert_eq!(cpu(&bytes), run(0, 120));
    assert_eq!(cpu(b""), []);
}

#[test]
fn a_later_chunk_replaces_the_samples_that_are_not_before_it() {
    // The clock moved back by 30 seconds, so the second chunk starts inside the
    // first one.
    let later: OneSeries = run(30, 10).iter().map(|(at, _)| (*at, -1.0)).collect();
    let bytes = [chunk(KEY, &run(0, 60)), chunk(KEY, &later)].concat();
    assert_eq!(cpu(&bytes), [run(0, 30), later].concat());
}

#[test]
fn a_chunk_that_stands_twice_in_the_file_counts_once() {
    let one = chunk(KEY, &run(0, 60));
    assert_eq!(cpu(&[one.clone(), one].concat()), run(0, 60));
}

#[test]
fn two_samples_of_one_moment_in_one_chunk_both_stay() {
    let samples = [(START, 1.0), (START, 2.0), (START + 1000, 3.0)];
    assert_eq!(cpu(&chunk(KEY, &samples)), samples);
}

#[test]
fn a_sample_outside_the_day_of_the_name_is_not_read() {
    let samples = [
        (START - 1, 1.0),
        (START, 2.0),
        (START + DAY_MS - 1, 3.0),
        (START + DAY_MS, 4.0),
    ];
    assert_eq!(cpu(&chunk(KEY, &samples)), samples[1..3]);
}

#[test]
fn a_chunk_of_another_machine_costs_that_chunk_alone() {
    let bytes = [
        chunk(KEY, &run(0, 10)),
        chunk("other-machine", &run(10, 10)),
        chunk(KEY, &run(20, 10)),
    ]
    .concat();
    assert_eq!(cpu(&bytes), [run(0, 10), run(20, 10)].concat());
}

#[test]
fn a_chunk_of_a_higher_version_leaves_the_file_with_no_sample() {
    let newer_chunk = || chunk_of_version(file::VERSION + 1);
    for bytes in [
        newer_chunk(),
        [chunk(KEY, &run(0, 10)), newer_chunk()].concat(),
        [newer_chunk(), chunk(KEY, &run(0, 10))].concat(),
    ] {
        assert!(read_chunks(&bytes, KEY, &TODAY, Limits::default()).is_empty());
    }
}

#[test]
fn a_chunk_of_a_lower_version_costs_that_chunk_alone() {
    let bytes = [chunk_of_version(0), chunk(KEY, &run(0, 10))].concat();
    assert_eq!(cpu(&bytes), run(0, 10));
}

#[test]
fn a_sample_drops_each_later_sample_before_it_in_its_chunk() {
    let samples = [(START, 1.0), (START + 2000, 2.0), (START + 1000, 3.0)];
    assert_eq!(cpu(&chunk(KEY, &samples)), [samples[0], samples[2]]);
}

#[test]
fn the_read_stops_at_the_chunk_that_passes_the_limit_of_the_samples() {
    // The third chunk has room in what the second one left.
    let bytes = [
        chunk(KEY, &run(0, 10)),
        chunk(KEY, &run(10, 10)),
        chunk(KEY, &run(20, 1)),
    ]
    .concat();
    let limits = Limits {
        samples: 39,
        ..Limits::default()
    };
    assert_eq!(cpu_within(&bytes, limits), run(0, 10));
}

#[test]
fn each_limit_counts_all_chunks_of_the_file() {
    let bytes = [
        chunk(KEY, &run(0, 10)),
        chunk(KEY, &run(10, 10)),
        chunk(KEY, &run(20, 10)),
    ]
    .concat();
    // Each chunk holds 20 samples, because it holds two series.
    let samples = |samples| Limits {
        samples,
        ..Limits::default()
    };
    assert_eq!(cpu_within(&bytes, samples(60)), run(0, 30));
    assert_eq!(cpu_within(&bytes, samples(59)), run(0, 20));
    let mut inner = Vec::new();
    file::decompress_first(&bytes, u64::MAX, &mut inner).unwrap();
    let length = inner.len() as u64;
    let of_bytes = |bytes| Limits {
        bytes,
        ..Limits::default()
    };
    assert_eq!(cpu_within(&bytes, of_bytes(length * 3)), run(0, 30));
    assert_eq!(cpu_within(&bytes, of_bytes(length * 3 - 1)), run(0, 20));
}

/// Writes a day file for each day of `days`, with one sample 1 second after
/// the start of the day. It then reads the samples from `from` to `to`, and it
/// returns the moments of `cpu`.
fn read_folder(test: &str, days: &[i64], from: Timestamp, to: Timestamp) -> Vec<Timestamp> {
    let name = format!("thunderbox-days-{test}-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("store.bin.gz");
    for day in days {
        let at = START + day * DAY_MS + 1_000;
        fs::write(file_of(&path, at), chunk(KEY, &[(at, 1.0)])).unwrap();
    }
    // A folder, damage, and a file of another program have the names of days.
    fs::create_dir_all(file_of(&path, START - 3 * DAY_MS)).unwrap();
    fs::write(
        file_of(&path, START - 4 * DAY_MS),
        &chunk(KEY, &run(0, 9))[..40],
    )
    .unwrap();
    let text = file_of(&path, START - 5 * DAY_MS);
    fs::write(&text, b"a page of text").unwrap();
    // The system refuses the read of this file, except for the account root.
    fs::set_permissions(&text, fs::Permissions::from_mode(0o000)).unwrap();
    let series = read(&path, KEY, from, to);
    let _ = fs::remove_dir_all(&folder);
    let cpu = series.into_iter().find(|(name, _)| name == "cpu");
    cpu.map_or_else(Vec::new, |(_, samples)| {
        samples.iter().map(|(at, _)| *at).collect()
    })
}

#[test]
fn a_read_takes_each_sample_from_the_first_moment_to_the_present_moment() {
    // The file of the day 1 has a date after the present day.
    let days = [-7, -6, -2, -1, 0, 1];
    let moments = |days: &[i64]| -> Vec<Timestamp> {
        days.iter()
            .map(|day| START + day * DAY_MS + 1_000)
            .collect()
    };
    let now = START + 1_000;
    assert_eq!(
        read_folder("all", &days, START - 6 * DAY_MS, now),
        moments(&[-6, -2, -1, 0]),
        "A day that gives no sample must not cost another day."
    );
    let yesterday = START - DAY_MS + 1_000;
    assert_eq!(read_folder("at", &days, yesterday, now), moments(&[-1, 0]));
    assert_eq!(
        read_folder("after", &days, yesterday + 1, now),
        moments(&[0])
    );
    assert_eq!(
        read_folder("before", &days, yesterday, now - 1),
        moments(&[-1]),
        "A sample later than the present moment must not return."
    );
}

#[test]
fn a_join_with_no_day_file_changes_no_sample() {
    let store = vec![("cpu".to_string(), run(0, 10))];
    assert_eq!(join(store.clone(), Vec::new()), store);
}

/// Joins one series of the store file with one series of the day files.
fn join_cpu(store: &[(Timestamp, f64)], day: &[(Timestamp, f64)]) -> OneSeries {
    let of = |samples: &[(Timestamp, f64)]| vec![("cpu".to_string(), samples.to_vec())];
    let mut joined = join(of(store), of(day));
    assert_eq!(joined.len(), 1, "The join must hold the series once.");
    joined.remove(0).1
}

#[test]
fn a_join_keeps_each_series_of_both_files() {
    let store = vec![("a".to_string(), run(0, 2)), ("b".to_string(), run(0, 2))];
    let days = vec![("b".to_string(), run(0, 2)), ("c".to_string(), run(0, 2))];
    let names: Vec<String> = join(store, days)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, ["a", "b", "c"]);
}

#[test]
fn a_moment_of_both_files_counts_once_and_takes_the_value_of_the_store_file() {
    let day: OneSeries = run(0, 10).iter().map(|(at, _)| (*at, -1.0)).collect();
    assert_eq!(
        join_cpu(&run(5, 10), &day),
        [&day[..5], &run(5, 10)[..]].concat()
    );
}

#[test]
fn a_value_of_the_day_file_wins_over_a_hole_of_the_store_file() {
    let store = [(START, 1.0), (START + 1000, f64::NAN), (START + 2000, 3.0)];
    assert_eq!(
        join_cpu(&store, &run(0, 2)),
        [(START, 1.0), (START + 1000, 1.0), (START + 2000, 3.0)]
    );
}

#[test]
fn a_store_file_that_starts_after_the_day_file_gets_a_hole_before_it() {
    let hole = START + 9_000 + 5_500;
    let joined = join_cpu(&run(20, 5), &run(0, 10));
    let expected = [run(0, 10), vec![(hole, f64::NAN)], run(20, 5)].concat();
    assert_eq!(bits(&joined), bits(&expected));
}

#[test]
fn a_store_file_that_continues_the_day_file_gets_no_hole() {
    // The store file holds the last samples of the day file too.
    assert_eq!(join_cpu(&run(8, 5), &run(0, 10)), run(0, 13));
    // The store file starts with the hole that its program added.
    let store = [vec![(START + 15_000, f64::NAN)], run(20, 5)].concat();
    assert_eq!(
        bits(&join_cpu(&store, &run(0, 10))),
        bits(&[run(0, 10), store].concat())
    );
    // The day file starts after the store file.
    assert_eq!(
        join_cpu(&run(0, 5), &run(20, 5)),
        [run(0, 5), run(20, 5)].concat()
    );
}

/// Returns the settings of each property, as ADR 0230 states them.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 256,
        rng_seed: RngSeed::Fixed(231),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// Returns the runs of 1 to 6 chunks. Each chunk starts after the one before it.
fn runs() -> impl Strategy<Value = Vec<OneSeries>> {
    vec((0..5_i64, vec(any::<u64>(), 1..30)), 1..7).prop_map(|drafts| {
        let mut second = 0;
        drafts
            .into_iter()
            .map(|(gap, values)| {
                second += gap;
                values
                    .into_iter()
                    .map(|value| {
                        second += 1;
                        (START + second * 1000, f64::from_bits(value))
                    })
                    .collect()
            })
            .collect()
    })
}

proptest! {
    #![proptest_config(settings())]

    /// The chunks give each sample again with the same bits.
    #[test]
    fn each_sample_of_each_chunk_returns_with_the_same_bits(runs in runs()) {
        let bytes: Vec<u8> = runs.iter().flat_map(|run| chunk(KEY, run)).collect();
        prop_assert_eq!(bits(&cpu(&bytes)), bits(&runs.concat()));
    }

    /// Damage inside one chunk costs that chunk at most.
    #[test]
    fn damage_in_one_chunk_leaves_each_other_chunk(
        runs in runs(),
        which in any::<Index>(),
        at in any::<Index>(),
        bit in 0..8_u32,
    ) {
        let mut chunks: Vec<Vec<u8>> = runs.iter().map(|run| chunk(KEY, run)).collect();
        let which = which.index(chunks.len());
        let at = at.index(chunks[which].len());
        chunks[which][at] ^= 1 << bit;
        let read = bits(&cpu(&chunks.concat()));
        let others: Vec<OneSeries> = [&runs[..which], &runs[which + 1..]].concat();
        // Some bytes at the start of a gzip stream have no checksum, so a change
        // there can cost nothing.
        prop_assert!(read == bits(&others.concat()) || read == bits(&runs.concat()));
    }

    /// A file that lost its end gives each whole chunk before the cut.
    #[test]
    fn a_cut_file_gives_each_whole_chunk_before_the_cut(runs in runs(), cut in any::<Index>()) {
        let chunks: Vec<Vec<u8>> = runs.iter().map(|run| chunk(KEY, run)).collect();
        let bytes = chunks.concat();
        let cut = cut.index(bytes.len() + 1);
        let mut end = 0;
        let whole = chunks.iter().take_while(|one| {
            end += one.len();
            end <= cut
        });
        let expected = runs[..whole.count()].concat();
        prop_assert_eq!(bits(&cpu(&bytes[..cut])), bits(&expected));
    }

    /// Any bytes after a chunk leave that chunk, and the read never panics.
    #[test]
    fn any_bytes_after_a_chunk_leave_its_samples(more in vec(any::<u8>(), 0..200)) {
        let bytes = [chunk(KEY, &run(0, 10)), more].concat();
        prop_assert_eq!(cpu(&bytes), run(0, 10));
    }

    /// A join of two parts of one run returns the run, with no sample twice.
    #[test]
    fn a_join_of_two_parts_of_one_run_returns_the_run(
        sides in vec(0..3_u8, 1..40),
    ) {
        // The side 0 is in the store file, 1 is in the day file, and 2 is in both.
        let all = run(0, sides.len() as i64);
        let part = |other: u8| -> OneSeries {
            let of_part = all.iter().zip(&sides).filter(|(_, side)| **side != other);
            of_part.map(|(sample, _)| *sample).collect()
        };
        let joined = join_cpu(&part(1), &part(0));
        let samples: OneSeries = joined.iter().copied().filter(|(_, v)| !v.is_nan()).collect();
        prop_assert_eq!(samples, all);
        prop_assert!(joined.is_sorted_by(|a, b| a.0 < b.0));
        prop_assert!(joined.iter().filter(|(_, v)| v.is_nan()).count() <= 1);
    }
}
