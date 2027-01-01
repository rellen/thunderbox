//! The tests of the reader and of the writer of the day files. ADR 0232 and ADR
//! 0233 in `docs/contributor/adr` record the rules. The state model of
//! `keeper/tests/model.rs` tests the same rules with sequences at random.

use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::*;
use crate::disk::SystemDisk;
use crate::test_disk::{Kind, Machine, MemoryDisk, Plan};
use crate::unsaved::Unsaved;

const KEY: &str = "test-machine";

/// The first moment of 2026-12-31 in UTC.
const START: Timestamp = 1_798_675_200_000;

/// The day of [`START`].
const TODAY: i64 = START / DAY_MS;

/// The samples of one series.
type OneSeries = Vec<(Timestamp, f64)>;

fn path() -> PathBuf {
    PathBuf::from("/state/store.bin.gz")
}

fn day_file(day: i64) -> PathBuf {
    days::file_of(&path(), day)
}

fn files(disk: MemoryDisk) -> DayFiles<MemoryDisk> {
    DayFiles::new(disk, &path(), KEY)
}

/// Returns `count` samples, one each second from the second `first` of the day.
fn run(first: i64, count: i64) -> OneSeries {
    (first..first + count)
        .map(|second| (START + second * 1000, second as f64))
        .collect()
}

/// Returns a chunk of the series `cpu`.
fn chunk(key: &str, samples: &[(Timestamp, f64)]) -> Vec<u8> {
    let samples: Samples = samples.iter().copied().collect();
    let mut out = Vec::new();
    file::write(key, &[("cpu", &samples)], &mut out).unwrap();
    out
}

/// Returns a file of a later release.
fn later_version() -> Vec<u8> {
    let samples: Samples = run(0, 1).into_iter().collect();
    let mut inner = file::encode(KEY, &[("cpu", &samples)]);
    inner[8] = 2;
    let mut out = Vec::new();
    file::compress(&inner, &mut out).unwrap();
    out
}

/// Returns the parts that a queue gives for these samples of `cpu`.
fn parts(samples: &[(Timestamp, f64)]) -> Vec<Part> {
    let mut unsaved = Unsaved::new(false);
    for (at, value) in samples {
        unsaved.add("cpu", *at, *value);
    }
    unsaved.take()
}

/// Returns the samples of `cpu` in some bytes of a day file.
fn cpu_in(bytes: &[u8]) -> OneSeries {
    let all = Timestamp::MIN..Timestamp::MAX;
    let scan = days::scan(bytes, KEY, &all, Timestamp::MIN, Limits::default());
    assert!(!scan.is_damaged && !scan.is_cut, "The file must be whole.");
    scan.samples.get("cpu").map_or_else(Vec::new, list)
}

/// Returns the samples of one series as a list.
fn list(samples: &Samples) -> OneSeries {
    samples.iter().collect()
}

/// Returns the samples of a store file in the form that the import takes.
fn joined(saved: &[(String, OneSeries)]) -> Joined {
    let series = saved.iter();
    series
        .map(|(name, samples)| (name.clone(), samples.iter().copied().collect()))
        .collect()
}

/// Returns the moment and the bits of each sample.
fn bits(samples: &[(Timestamp, f64)]) -> Vec<(Timestamp, u64)> {
    samples.iter().map(|(at, v)| (*at, v.to_bits())).collect()
}

#[test]
fn a_write_adds_one_chunk_to_the_file_of_the_day_of_each_sample() {
    let machine = Machine::default();
    let mut files = files(machine.program());
    files.save(parts(&run(0, 60)), START).unwrap();
    let first = machine.get(&day_file(TODAY)).unwrap();
    assert_eq!(first, chunk(KEY, &run(0, 60)));
    // The last 2 samples lie in the next day.
    let samples = run(86_398, 4);
    files.save(parts(&samples), START + DAY_MS).unwrap();
    let today = machine.get(&day_file(TODAY)).unwrap();
    assert!(
        today.starts_with(&first),
        "A write must keep the older bytes."
    );
    assert_eq!(cpu_in(&today), [run(0, 60), samples[..2].to_vec()].concat());
    assert_eq!(
        cpu_in(&machine.get(&day_file(TODAY + 1)).unwrap()),
        samples[2..]
    );
    assert_eq!(machine.paths().len(), 2, "A write leaves no other file.");
}

#[test]
fn a_write_with_no_new_sample_makes_no_file() {
    let machine = Machine::default();
    files(machine.program()).save(Vec::new(), START).unwrap();
    assert!(machine.paths().is_empty());
}

#[test]
fn a_write_after_the_first_one_does_not_read_the_file_again() {
    let machine = Machine::default();
    let disk = machine.program();
    let mut files = files(disk.clone());
    files.save(parts(&run(0, 60)), START).unwrap();
    // The steps are the length, the open, the write, and the sync.
    disk.plan(Some(Plan {
        after: 4,
        kind: Kind::Error,
        part: 0,
    }));
    files.save(parts(&run(60, 60)), START).unwrap();
    assert!(!disk.met_the_plan(), "The write must take 4 steps.");
}

#[test]
fn a_cut_end_goes_before_the_next_chunk_and_gives_no_fault() {
    let machine = Machine::default();
    let whole = chunk(KEY, &run(0, 60));
    let cut = &chunk(KEY, &run(60, 60))[..50];
    machine.put(&day_file(TODAY), &[&whole[..], cut].concat());
    // A start that reads the file, and a write that never read it.
    for reads in [true, false] {
        let mut files = files(machine.program());
        let mut faults = Vec::new();
        if reads {
            let now = START + 120_000;
            let saved = files.read(START, now, &mut faults);
            assert_eq!(list(&saved.samples["cpu"]), run(0, 60));
            assert_eq!(machine.get(&day_file(TODAY)).unwrap(), whole);
        }
        files.save(parts(&run(120, 60)), START).unwrap();
        assert_eq!(faults, []);
        let bytes = machine.get(&day_file(TODAY)).unwrap();
        assert_eq!(cpu_in(&bytes), [run(0, 60), run(120, 60)].concat());
        assert_eq!(machine.paths().len(), 1, "A cut end is no damage.");
        machine.put(&day_file(TODAY), &[&whole[..], cut].concat());
    }
}

#[test]
fn a_file_that_changed_since_the_last_write_gets_a_new_look() {
    let machine = Machine::default();
    let mut files = files(machine.program());
    files.save(parts(&run(0, 60)), START).unwrap();
    machine.delete(&day_file(TODAY));
    files.save(parts(&run(60, 60)), START).unwrap();
    assert_eq!(cpu_in(&machine.get(&day_file(TODAY)).unwrap()), run(60, 60));
}

#[test]
fn a_file_that_grew_since_the_last_write_loses_its_cut_end_first() {
    let machine = Machine::default();
    let mut files = files(machine.program());
    files.save(parts(&run(0, 60)), START).unwrap();
    // Another program wrote a part of a chunk and stopped.
    let cut = &chunk(KEY, &run(60, 60))[..50];
    let bytes = machine.get(&day_file(TODAY)).unwrap();
    machine.put(&day_file(TODAY), &[&bytes[..], cut].concat());
    files.save(parts(&run(120, 60)), START).unwrap();
    let samples = cpu_in(&machine.get(&day_file(TODAY)).unwrap());
    assert_eq!(samples, [run(0, 60), run(120, 60)].concat());
}

#[test]
fn a_stop_of_the_power_during_a_repair_loses_no_damaged_byte() {
    let mut damaged = [chunk(KEY, &run(0, 60)), chunk(KEY, &run(60, 60))].concat();
    damaged[40] ^= 1;
    for after in 0..20 {
        for seed in 0..32 {
            let machine = Machine::default();
            machine.put(&day_file(TODAY), &damaged);
            let disk = machine.program();
            disk.plan(Some(Plan {
                after,
                kind: Kind::Stop,
                part: 0,
            }));
            files(disk).read(START, START + 200_000, &mut Vec::new());
            machine.stop_the_power(seed);
            let copy = machine.get(&beside(&path(), ".bad"));
            let file = machine.get(&day_file(TODAY));
            assert!(
                copy.as_ref() == Some(&damaged) || file.as_ref() == Some(&damaged),
                "Step {after} and seed {seed}: one file must hold the damaged bytes."
            );
        }
    }
}

#[test]
fn damage_goes_to_a_copy_and_the_file_keeps_each_whole_chunk() {
    let machine = Machine::default();
    let chunks = [0, 60, 120].map(|first| chunk(KEY, &run(first, 60)));
    let mut damaged = chunks.concat();
    damaged[chunks[0].len() + 40] ^= 1;
    machine.put(&day_file(TODAY), &damaged);
    let mut files = files(machine.program());
    let mut faults = Vec::new();
    let saved = files.read(START, START + 200_000, &mut faults);
    assert_eq!(
        list(&saved.samples["cpu"]),
        [run(0, 60), run(120, 60)].concat(),
        "Damage must cost one chunk."
    );
    let copy = beside(&path(), ".bad");
    let fault = DayFault::Damaged {
        file: day_file(TODAY),
        copy: Some(copy.clone()),
    };
    assert_eq!(faults, [fault]);
    assert_eq!(machine.get(&copy).unwrap(), damaged);
    let rest = [&chunks[0][..], &chunks[2][..]].concat();
    assert_eq!(machine.get(&day_file(TODAY)).unwrap(), rest);
    // The next start finds a good file.
    faults.clear();
    files.read(START, START + 200_000, &mut faults);
    assert_eq!(faults, []);
}

#[test]
fn a_write_reports_the_damage_that_it_finds_one_time() {
    let machine = Machine::default();
    let whole = chunk(KEY, &run(0, 60));
    machine.put(&day_file(TODAY), &whole);
    let mut files = files(machine.program());
    files.read(START, START + 60_000, &mut Vec::new());
    files.save(parts(&run(60, 60)), START).unwrap();
    assert_eq!(files.take_faults(), [], "The file is whole.");
    let damaged = [b"damage", &whole[..]].concat();
    machine.put(&day_file(TODAY), &damaged);
    files.save(parts(&run(120, 60)), START).unwrap();
    let copy = beside(&path(), ".bad");
    let fault = DayFault::Damaged {
        file: day_file(TODAY),
        copy: Some(copy.clone()),
    };
    assert_eq!(files.take_faults(), [fault]);
    assert_eq!(files.take_faults(), [], "One fault must give one report.");
    assert_eq!(machine.get(&copy).unwrap(), damaged);
}

#[test]
fn damage_stays_in_the_file_when_no_name_for_a_copy_is_free() {
    let machine = Machine::default();
    for suffix in [".bad", ".bad.2", ".bad.3", ".bad.4", ".bad.5"] {
        machine.put(&beside(&path(), suffix), b"older");
    }
    let mut damaged = [chunk(KEY, &run(0, 60)), chunk(KEY, &run(60, 60))].concat();
    damaged[40] ^= 1;
    machine.put(&day_file(TODAY), &damaged);
    let mut files = files(machine.program());
    let mut faults = Vec::new();
    files.read(START, START + 200_000, &mut faults);
    let fault = DayFault::Damaged {
        file: day_file(TODAY),
        copy: None,
    };
    assert_eq!(faults, [fault]);
    files.save(parts(&run(120, 60)), START).unwrap();
    let bytes = machine.get(&day_file(TODAY)).unwrap();
    assert!(bytes.starts_with(&damaged), "No damaged byte may go.");
    let all = Timestamp::MIN..Timestamp::MAX;
    let scan = days::scan(&bytes, KEY, &all, Timestamp::MIN, Limits::default());
    assert_eq!(list(&scan.samples["cpu"]), run(60, 120));
    // The import would write the file again, so it leaves the store file.
    let saved = [("cpu".to_string(), run(0, 10))];
    machine.put(&path(), &chunk(KEY, &saved[0].1));
    assert!(!files.import(&joined(&saved), &mut faults));
    assert_eq!(machine.get(&day_file(TODAY)).unwrap(), bytes);
}

#[test]
fn a_file_that_takes_no_sample_stays_and_costs_no_other_day() {
    for bytes in [b"A note of a person.".to_vec(), later_version()] {
        let machine = Machine::default();
        machine.put(&day_file(TODAY), &bytes);
        let mut files = files(machine.program());
        let samples = run(86_398, 4);
        let error = files.save(parts(&samples), START).unwrap_err().to_string();
        assert!(error.contains("store.bin.gz.2026-12-31"), "{error}");
        assert_eq!(machine.get(&day_file(TODAY)).unwrap(), bytes);
        let next = || cpu_in(&machine.get(&day_file(TODAY + 1)).unwrap());
        assert_eq!(next(), samples[2..]);
        // The samples of the day wait, and the next write saves them.
        machine.delete(&day_file(TODAY));
        files.save(Vec::new(), START).unwrap();
        assert_eq!(
            cpu_in(&machine.get(&day_file(TODAY)).unwrap()),
            samples[..2]
        );
        assert_eq!(next(), samples[2..], "A sample must not go twice.");
    }
}

#[test]
fn a_sample_waits_for_60_writes_that_return_an_error() {
    for (failures, kept) in [(59, 2), (60, 1)] {
        let machine = Machine::default();
        machine.put(&day_file(TODAY), b"A note of a person.");
        let mut files = files(machine.program());
        files.save(parts(&run(0, 1)), START).unwrap_err();
        for _ in 1..failures {
            files.save(Vec::new(), START).unwrap_err();
        }
        machine.delete(&day_file(TODAY));
        files.save(parts(&run(1, 1)), START).unwrap();
        let held = cpu_in(&machine.get(&day_file(TODAY)).unwrap());
        assert_eq!(held, run(2 - kept, kept), "{failures} errors");
    }
}

/// Puts a day file for each day, with one sample 1 second after its start.
fn put_days(machine: &Machine, days: impl IntoIterator<Item = i64>) {
    for day in days {
        let sample = (START + day * DAY_MS + 1_000, 1.0);
        machine.put(&day_file(TODAY + day), &chunk(KEY, &[sample]));
    }
}

/// Returns the days of the files that stand in the folder.
fn days_in(machine: &Machine) -> Vec<i64> {
    let days = (-60..60).filter(|day| machine.get(&day_file(TODAY + day)).is_some());
    days.collect()
}

#[test]
fn the_8_newest_files_stay_and_their_dates_do_not_count() {
    let machine = Machine::default();
    // The machine did not run on some days.
    put_days(&machine, [-50, -40, -30, -9, -8, -5, -4, -3, -2]);
    let files = files(machine.program());
    files.delete_old(START);
    assert_eq!(days_in(&machine), [-40, -30, -9, -8, -5, -4, -3, -2]);
}

#[test]
fn a_file_of_a_later_date_does_not_count_and_the_latest_goes_first() {
    let machine = Machine::default();
    put_days(&machine, -7..=10);
    files(machine.program()).delete_old(START);
    assert_eq!(days_in(&machine), (-7..=8).collect::<Vec<_>>());
}

#[test]
fn the_first_write_of_a_day_deletes_the_oldest_file() {
    let machine = Machine::default();
    put_days(&machine, -8..0);
    let mut files = files(machine.program());
    files.save(parts(&run(0, 1)), START).unwrap();
    assert_eq!(days_in(&machine), (-7..=0).collect::<Vec<_>>());
}

#[test]
fn the_program_deletes_only_its_own_files() {
    let machine = Machine::default();
    put_days(&machine, -7..=0);
    machine.put(&day_file(TODAY - 20), b"A note of a person.");
    machine.put(&day_file(TODAY - 21), &later_version());
    machine.put(&day_file(TODAY - 22), &chunk("other-machine", &run(0, 1)));
    machine.put(&day_file(TODAY - 23), b"");
    let other = PathBuf::from("/state/store.bin.gz.2020-01-01.copy");
    machine.put(&other, &chunk(KEY, &run(0, 1)));
    files(machine.program()).delete_old(START);
    let kept: Vec<i64> = [-22, -21, -20].into_iter().chain(-7..=0).collect();
    assert_eq!(days_in(&machine), kept);
    assert!(machine.get(&other).is_some());
}

#[test]
fn an_import_moves_each_sample_to_its_day_and_keeps_the_old_file_for_8_days() {
    let machine = Machine::default();
    machine.now.set(START);
    let samples = [run(-3_700, 200), run(86_000, 800)].concat();
    let saved = [("cpu".to_string(), samples.clone())];
    let old = chunk(KEY, &samples);
    machine.put(&path(), &old);
    // The day before holds some samples of this release already.
    machine.put(&day_file(TODAY - 1), &chunk(KEY, &run(-3_800, 150)));
    let mut files = files(machine.program());
    let mut faults = Vec::new();
    assert!(files.import(&joined(&saved), &mut faults));
    assert_eq!(faults, []);
    let day = |day| cpu_in(&machine.get(&day_file(TODAY + day)).unwrap());
    assert_eq!(day(-1), run(-3_800, 300));
    assert_eq!(day(0), run(86_000, 400));
    assert_eq!(day(1), run(86_400, 400));
    let imported = beside(&path(), ".imported");
    assert_eq!(machine.get(&path()), None);
    assert_eq!(machine.get(&imported).unwrap(), old);
    files.delete_old(START + 8 * DAY_MS);
    assert!(machine.get(&imported).is_some());
    files.delete_old(START + 8 * DAY_MS + 1);
    assert_eq!(machine.get(&imported), None);
}

#[test]
fn a_stop_of_the_power_after_an_import_costs_no_sample_that_a_stopped_program_wrote() {
    let machine = Machine::default();
    let disk = machine.program();
    // The program stops before the sync of its first write.
    disk.plan(Some(Plan {
        after: 3,
        kind: Kind::Stop,
        part: 0,
    }));
    files(disk).save(parts(&run(0, 10)), START).unwrap_err();
    assert_eq!(cpu_in(&machine.get(&day_file(TODAY)).unwrap()), run(0, 10));
    // A store file of the release before this one holds the same samples.
    machine.put(&path(), &chunk(KEY, &run(0, 10)));
    let saved = [("cpu".to_string(), run(0, 10))];
    assert!(files(machine.program()).import(&joined(&saved), &mut Vec::new()));
    for seed in 0..32 {
        machine.stop_the_power(seed);
        let bytes = machine.get(&day_file(TODAY)).unwrap();
        assert_eq!(cpu_in(&bytes), run(0, 10));
    }
}

#[test]
fn a_stop_of_the_power_after_an_import_does_not_return_the_old_store_file() {
    for seed in 0..32 {
        let machine = Machine::default();
        machine.put(&path(), &chunk(KEY, &run(0, 10)));
        let saved = [("cpu".to_string(), run(0, 10))];
        assert!(files(machine.program()).import(&joined(&saved), &mut Vec::new()));
        machine.stop_the_power(seed);
        let imported = beside(&path(), IMPORTED);
        assert_eq!(machine.paths(), [day_file(TODAY), imported]);
    }
}

#[test]
fn the_first_write_of_a_run_waits_for_the_name_that_a_stopped_program_made() {
    for seed in 0..32 {
        let machine = Machine::default();
        let disk = machine.program();
        disk.plan(Some(Plan {
            after: 3,
            kind: Kind::Stop,
            part: 0,
        }));
        files(disk).save(parts(&run(0, 10)), START).unwrap_err();
        let mut files = files(machine.program());
        files.read(START, START + 10_000, &mut Vec::new());
        files.save(parts(&run(10, 10)), START).unwrap();
        machine.stop_the_power(seed);
        let bytes = machine.get(&day_file(TODAY)).expect("The name must stay.");
        assert_eq!(cpu_in(&bytes), run(0, 20));
    }
}

#[test]
fn a_second_import_keeps_the_first_old_file() {
    let machine = Machine::default();
    let imported = beside(&path(), ".imported");
    machine.put(&imported, b"first");
    machine.put(&path(), &chunk(KEY, &run(0, 10)));
    let saved = [("cpu".to_string(), run(0, 10))];
    assert!(files(machine.program()).import(&joined(&saved), &mut Vec::new()));
    assert_eq!(machine.get(&imported).unwrap(), b"first");
    assert_eq!(machine.get(&path()), None);
}

#[test]
fn an_import_leaves_the_store_file_while_a_day_takes_no_sample() {
    let machine = Machine::default();
    let old = chunk(KEY, &run(86_398, 4));
    machine.put(&path(), &old);
    machine.put(&day_file(TODAY), &later_version());
    let saved = [("cpu".to_string(), run(86_398, 4))];
    let mut faults = Vec::new();
    let mut files = files(machine.program());
    assert!(!files.import(&joined(&saved), &mut faults));
    assert!(
        matches!(&faults[..], [DayFault::NotCopied { file, .. }] if *file == day_file(TODAY)),
        "{faults:?}"
    );
    assert_eq!(machine.get(&path()).unwrap(), old);
    assert_eq!(machine.get(&day_file(TODAY)).unwrap(), later_version());
    let next = cpu_in(&machine.get(&day_file(TODAY + 1)).unwrap());
    assert_eq!(next, run(86_400, 2), "The other day must get its samples.");
}

#[test]
fn an_import_after_an_earlier_day_starts_with_a_hole() {
    let hole = (START, f64::NAN);
    let saved = [("cpu".to_string(), run(100, 5))];
    for (has_older, before, expected) in [
        (false, vec![], run(100, 5)),
        (true, vec![], [vec![hole], run(100, 5)].concat()),
        // The day file holds a sample before the store file, so the hole stands
        // halfway.
        (
            true,
            run(0, 1),
            [run(0, 1), vec![(START + 50_000, f64::NAN)], run(100, 5)].concat(),
        ),
        // The day file holds only samples after the store file.
        (
            true,
            run(200, 1),
            [vec![hole], run(100, 5), run(200, 1)].concat(),
        ),
    ] {
        let machine = Machine::default();
        machine.put(&path(), &chunk(KEY, &saved[0].1));
        if has_older {
            put_days(&machine, [-3]);
        }
        if !before.is_empty() {
            machine.put(&day_file(TODAY), &chunk(KEY, &before));
        }
        // The second import finds each sample in its place.
        for _ in 0..2 {
            assert!(files(machine.program()).import(&joined(&saved), &mut Vec::new()));
            let held = cpu_in(&machine.get(&day_file(TODAY)).unwrap());
            assert_eq!(bits(&held), bits(&expected));
            machine.put(&path(), &chunk(KEY, &saved[0].1));
        }
    }
}

#[test]
fn a_read_gives_the_newest_sample_of_the_present_day_also_before_the_history() {
    let machine = Machine::default();
    put_days(&machine, [-1]);
    let samples = [run(0, 10), vec![(START + 90_000, 1.0)]].concat();
    machine.put(&day_file(TODAY), &chunk(KEY, &samples));
    let mut files = files(machine.program());
    let now = START + 80_000;
    let saved = files.read(now - 1_000, now, &mut Vec::new());
    assert!(
        saved.samples.values().all(Samples::is_empty),
        "The history is one second."
    );
    assert_eq!(saved.newest["cpu"], (START + 9_000, false));
}

/// Writes a day file for each day of `days`, with one sample 1 second after
/// the start of the day, on the disk of the machine. It then reads the samples
/// from `from` to `to`, and it returns the moments of `cpu`.
fn read_folder(test: &str, days: &[i64], from: Timestamp, to: Timestamp) -> Vec<Timestamp> {
    let name = format!("thunderbox-days-{test}-{}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("store.bin.gz");
    let file_of = |day: i64| days::file_of(&path, TODAY + day);
    for day in days {
        let at = START + day * DAY_MS + 1_000;
        fs::write(file_of(*day), chunk(KEY, &[(at, 1.0)])).unwrap();
    }
    // A folder, a cut chunk, and a file of another program have the names of days.
    fs::create_dir_all(file_of(-3)).unwrap();
    fs::write(file_of(-4), &chunk(KEY, &run(0, 9))[..40]).unwrap();
    fs::write(file_of(-5), b"a page of text").unwrap();
    // The system refuses the read of this file, except for the account root.
    fs::set_permissions(file_of(-5), fs::Permissions::from_mode(0o000)).unwrap();
    let mut faults = Vec::new();
    let saved = DayFiles::new(SystemDisk, &path, KEY).read(from, to, &mut faults);
    let _ = fs::remove_dir_all(&folder);
    assert_eq!(faults, []);
    let cpu = saved.samples.get("cpu");
    cpu.map_or_else(Vec::new, |samples| {
        samples.iter().map(|(at, _)| at).collect()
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
