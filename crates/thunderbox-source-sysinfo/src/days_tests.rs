//! The tests of the format of the day files. ADR 0231 and ADR 0232 in
//! `docs/contributor/adr` record the rules. The properties take a fixed seed, as
//! ADR 0230 states.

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
    let scan = scan(bytes, KEY, &TODAY, Timestamp::MIN, limits);
    scan.samples
        .get("cpu")
        .map_or(Vec::new(), |own| own.iter().collect())
}

/// Scans the chunks with the usual limits.
fn scan_all(bytes: &[u8]) -> Scan {
    scan(bytes, KEY, &TODAY, Timestamp::MIN, Limits::default())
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
        let store = Path::new("/state/a");
        assert_eq!(
            day_of_name(store, OsStr::new(&format!("a{name}"))),
            Some(day)
        );
    }
    assert_eq!(START / DAY_MS, 20_818);
    assert_eq!(
        file_of(Path::new("/state/a"), day_of(-1)),
        PathBuf::from("/state/a.1969-12-31")
    );
    assert_eq!(
        file_of(
            Path::new("/state/sysinfo-a.bin.gz"),
            day_of(START + DAY_MS - 1)
        ),
        PathBuf::from("/state/sysinfo-a.bin.gz.2026-12-31")
    );
}

#[test]
fn a_name_of_another_form_is_no_name_of_a_day_file() {
    for name in [
        "a",
        "a.lock",
        "a.2026-12-31.bad",
        "a.2026-12-3",
        "a.2026-12-32",
        "a.2026-02-29",
        "a.2026-00-10",
        "a.2026-13-10",
        "a.2026/12/31",
        "a-2026-12-31",
        "a.+026-12-31",
        "b.2026-12-31",
        "2026-12-31",
    ] {
        assert_eq!(
            day_of_name(Path::new("/state/a"), OsStr::new(name)),
            None,
            "{name}"
        );
    }
}

#[test]
fn the_chunks_of_a_file_give_their_samples_in_order() {
    let bytes = [chunk(KEY, &run(0, 60)), chunk(KEY, &run(60, 60))].concat();
    assert_eq!(cpu(&bytes), run(0, 120));
    assert_eq!(cpu(b""), []);
}

#[test]
fn a_later_chunk_replaces_only_the_time_that_it_covers() {
    // The clock moved back by 30 seconds for 10 seconds.
    let later: OneSeries = run(30, 10).iter().map(|(at, _)| (*at, -1.0)).collect();
    let bytes = [chunk(KEY, &run(0, 60)), chunk(KEY, &later)].concat();
    assert_eq!(cpu(&bytes), [run(0, 30), later, run(40, 20)].concat());
}

#[test]
fn a_hole_before_the_first_value_of_a_chunk_replaces_no_sample() {
    // The hole marks the start of a run. The samples after it come from a clock
    // that was ahead.
    let first = [(START, f64::NAN), (START + 30_000, -1.0)];
    let bytes = [chunk(KEY, &run(0, 60)), chunk(KEY, &first)].concat();
    let mut expected = run(0, 60);
    expected[30].1 = -1.0;
    assert_eq!(cpu(&bytes), expected);
    let between = [(START + 500, f64::NAN), (START + 30_000, -1.0)];
    let bytes = [chunk(KEY, &run(0, 60)), chunk(KEY, &between)].concat();
    expected.insert(1, (START + 500, f64::NAN));
    assert_eq!(bits(&cpu(&bytes)), bits(&expected));
}

#[test]
fn a_hole_and_a_value_of_one_moment_in_one_chunk_both_stay() {
    let samples = [(START + 1000, f64::NAN), (START + 1000, 1.0)];
    let before = [run(0, 1), run(2, 3)].concat();
    let bytes = [chunk(KEY, &before), chunk(KEY, &samples)].concat();
    let expected = [run(0, 1), samples.to_vec(), run(2, 3)].concat();
    assert_eq!(bits(&cpu(&bytes)), bits(&expected));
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
        let scan = scan_all(&bytes);
        assert!(scan.samples.is_empty() && !scan.is_own);
        assert_eq!(scan.stop, Some(Fault::Version(file::VERSION + 1)));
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

/// Returns the parts of a scan that tell whether the file is whole.
fn state_of(bytes: &[u8]) -> (bool, bool, usize) {
    let scan = scan_all(bytes);
    assert_eq!(scan.stop, None);
    let end = scan.whole.last().map_or(0, |place| place.end);
    (scan.is_damaged, scan.is_cut, end)
}

#[test]
fn a_scan_tells_a_cut_end_from_damage() {
    let one = chunk(KEY, &run(0, 60));
    let two = chunk(KEY, &run(60, 60));
    let all = [&one[..], &two[..]].concat();
    assert_eq!(state_of(&all), (false, false, all.len()));
    assert_eq!(state_of(&[]), (false, false, 0));
    for cut in 1..two.len() {
        let end = one.len() + cut;
        assert_eq!(
            state_of(&all[..end]),
            (false, true, one.len()),
            "The file ends {cut} bytes after the first chunk."
        );
    }
    // The first chunk is damaged, and the second one is whole.
    let mut damaged = all.clone();
    damaged[one.len() / 2] ^= 1;
    assert_eq!(state_of(&damaged), (true, false, all.len()));
    // A chunk that stops in the middle of the file is damage too.
    let middle = [&one[..one.len() - 9], &two[..]].concat();
    assert_eq!(state_of(&middle), (true, false, middle.len()));
    // Bytes that no stop of a write leaves.
    let zeros = [&one[..], &[0; 9]].concat();
    assert_eq!(state_of(&zeros), (true, false, one.len()));
    // A whole stream that holds no store.
    let mut other = Vec::new();
    file::compress(b"a page of text", &mut other).unwrap();
    let other = [&one[..], &other[..]].concat();
    assert_eq!(state_of(&other), (true, false, one.len()));
}

#[test]
fn a_scan_keeps_the_place_of_a_chunk_that_it_does_not_read() {
    let parts = [
        chunk_of_version(0),
        chunk("other-machine", &run(0, 10)),
        chunk(KEY, &run(0, 10)),
    ];
    let scan = scan_all(&parts.concat());
    assert!(!scan.is_damaged && !scan.is_cut && scan.is_own);
    assert_eq!(scan.whole.len(), 3);
    assert!(!scan_all(&parts[..2].concat()).is_own);
}

#[test]
fn a_scan_gives_the_newest_sample_of_each_series_up_to_its_end() {
    let hole = [(START + 20_000, f64::NAN)];
    let newest = |bytes: &[u8], moments: &Range<Timestamp>| {
        let scan = scan(bytes, KEY, moments, Timestamp::MAX, Limits::default());
        assert!(scan.samples.values().all(Samples::is_empty));
        scan.newest.get("cpu").copied()
    };
    let bytes = [chunk(KEY, &run(5, 10)), chunk(KEY, &run(0, 3))].concat();
    assert_eq!(newest(&bytes, &TODAY), Some((START + 14_000, false)));
    assert_eq!(
        newest(&bytes, &(START..START + 7_000)),
        Some((START + 6_000, false))
    );
    let bytes = [bytes, chunk(KEY, &hole)].concat();
    assert_eq!(newest(&bytes, &TODAY), Some((START + 20_000, true)));
}

#[test]
fn the_chunks_of_a_rewrite_hold_one_hour_each_and_each_sample() {
    // The samples of 3 hours, with a pair at one moment and a pause of one hour.
    let mut samples = run(3_590, 20);
    samples.push(samples[19]);
    samples.extend(run(4 * 3_600, 2));
    let joined = Joined::from([
        ("cpu".to_string(), samples.iter().copied().collect()),
        ("memory".to_string(), run(0, 2).into_iter().collect()),
    ]);
    let bytes = chunks_of(KEY, &joined).unwrap();
    let scan = scan_all(&bytes);
    assert!(are_same(&scan.samples, &joined));
    assert_eq!(scan.whole.len(), 3, "The hours 0, 1, and 4 hold samples.");
}

#[test]
fn two_sets_of_samples_are_the_same_only_with_the_same_names_moments_and_bits() {
    let of = |name: &str, samples: &[(Timestamp, f64)]| {
        Joined::from([(name.to_string(), samples.iter().copied().collect())])
    };
    let one = of("cpu", &[(1, f64::NAN), (2, 0.0)]);
    assert!(are_same(&one, &one.clone()));
    for other in [
        of("memory", &[(1, f64::NAN), (2, 0.0)]),
        of("cpu", &[(1, f64::NAN), (3, 0.0)]),
        of("cpu", &[(1, f64::NAN), (2, -0.0)]),
        of("cpu", &[(1, f64::NAN)]),
        Joined::new(),
    ] {
        assert!(!are_same(&one, &other) && !are_same(&other, &one));
    }
}

#[test]
fn a_join_with_no_day_file_changes_no_sample() {
    let store = Joined::from([("cpu".to_string(), run(0, 10).into_iter().collect())]);
    assert!(are_same(&join(&store, &Joined::new()), &store));
}

/// Joins one series of the store file with one series of the day files.
fn join_cpu(store: &[(Timestamp, f64)], day: &[(Timestamp, f64)]) -> OneSeries {
    let of = |samples: &[(Timestamp, f64)]| {
        Joined::from([("cpu".to_string(), samples.iter().copied().collect())])
    };
    join(&of(store), &of(day))["cpu"].iter().collect()
}

#[test]
fn a_join_keeps_each_series_of_both_files() {
    let of = |names: [&str; 2]| {
        Joined::from(names.map(|name| (name.to_string(), run(0, 2).into_iter().collect())))
    };
    let names: Vec<String> = join(&of(["a", "b"]), &of(["b", "c"])).into_keys().collect();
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

#[test]
fn a_file_holds_a_set_of_samples_only_with_the_same_moments_and_bits() {
    let of = |samples: &[(Timestamp, f64)]| {
        let samples: Samples = samples.iter().copied().collect();
        Joined::from([
            ("cpu".to_string(), samples.clone()),
            ("memory".to_string(), samples),
        ])
    };
    let samples = [(START, f64::NAN), (START + 1, 0.0), (START + 2, 2.0)];
    let bytes = [chunk(KEY, &samples[..2]), chunk(KEY, &samples[2..])].concat();
    assert!(holds(&bytes, KEY, &of(&samples)));
    for other in [
        &samples[..2],
        &samples[1..],
        &[samples[0], (START + 1, -0.0), samples[2]],
        &[samples[0], (START + 9, 0.0), samples[2]],
        &[samples[0], samples[1], samples[2], (START + 3, 1.0)],
    ] {
        assert!(!holds(&bytes, KEY, &of(other)), "{other:?}");
    }
    let mut more = of(&samples);
    more.insert("other".to_string(), Samples::default());
    assert!(
        holds(&bytes, KEY, &more),
        "An empty series holds no sample."
    );
    more.remove("memory");
    assert!(!holds(&bytes, KEY, &more));
}
