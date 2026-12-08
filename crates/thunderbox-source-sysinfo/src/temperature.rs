//! The rule that gives each core a temperature.
//!
//! A machine reports its sensors as a list of names and numbers. A person asks
//! for one temperature for each core. This module holds the rule that turns
//! the first into the second. The function [`core_temperatures`] reads nothing
//! from the machine, so a test calls it with plain values. The type
//! [`SensorReader`] holds every read of the machine.
//!
//! # What nobody measured
//!
//! Only one machine was measured: a Mac with an M1 Max processor, 10 cores,
//! and 28 sensors. Its processor sensors are `PMU tdie0` to `PMU tdie10`.
//! Each fact below was read from the source of the crate `sysinfo` 0.38.4 or
//! from a document. No machine measured it. Each one is INFERRED.
//!
//! - INFERRED: on Linux, an Intel machine reports one sensor for each
//!   physical core, with the label `coretemp Core N`. The crate builds that
//!   label from the name of the driver and the label of the sensor.
//! - INFERRED: the file `topology/core_id` under `/sys/devices/system/cpu/cpuN`
//!   holds the number `N` of the physical core. Two streams of one core hold
//!   the same number.
//! - INFERRED: the labels that start with `k10temp`, `zenpower`, and
//!   `cpu_thermal`, and the labels that start with `coretemp Package`, name
//!   the whole processor. The list of these four prefixes is [`DRIVERS`].
//! - INFERRED: a Mac reports sensors with the names `pACC` and `eACC` on some
//!   models. The names come from the program btop, which reads them. No
//!   machine here reports them.

use std::path::Path;

use thunderbox_core::Timestamp;

use sysinfo::Components;

/// One sensor of the machine, as a name and a number.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensor {
    /// The label that the machine gives the sensor.
    pub label: String,
    /// The temperature in degrees Celsius. The number is finite.
    pub celsius: f64,
}

impl Sensor {
    /// Returns a sensor from a label and a temperature.
    pub fn new(label: &str, celsius: f64) -> Self {
        Self {
            label: label.to_string(),
            celsius,
        }
    }
}

/// The start of the label of a sensor of an Apple processor, in the order that
/// the rule reads them.
///
/// The first group holds the sensors of the clusters of cores. The rule takes
/// the second group only when no sensor of the first group exists.
const APPLE_GROUPS: [&[&str]; 2] = [&["pACC", "eACC"], &["PMU tdie"]];

/// The start of the label of a sensor that names the whole processor, for a
/// driver of Linux.
///
/// INFERRED: no machine measured any of these four labels. A person who owns
/// such a machine can add a prefix here.
const DRIVERS: [&str; 4] = ["k10temp", "zenpower", "cpu_thermal", "coretemp Package"];

/// The start of the label of the sensor of one physical core, on Linux.
///
/// INFERRED: no Linux machine measured this form.
const CORE_SENSOR: &str = "coretemp Core ";

/// Returns the temperature of each core, or `None` for a core with no number.
///
/// The argument `physical` holds one entry for each core. The entry holds the
/// number of the physical core that the core sits on, or `None` when the
/// machine does not say. The result holds one entry for each core, in the same
/// order.
///
/// The rule has three steps:
///
/// 1. A core that sits on physical core `N` takes the sensor `coretemp Core N`
///    when that sensor exists.
/// 2. A core with no sensor of its own takes the average of the processor
///    sensors. These are the sensors that start with `pACC` or `eACC`. When
///    none exists, they are the sensors that start with `PMU tdie`. When none
///    of those exists, they are the sensors of the list [`DRIVERS`].
/// 3. A core that no step covers gets `None`.
pub fn core_temperatures(sensors: &[Sensor], physical: &[Option<u32>]) -> Vec<Option<f64>> {
    let average = processor_average(sensors);
    physical
        .iter()
        .map(|core| {
            core.and_then(|number| own_sensor(sensors, number))
                .or(average)
        })
        .collect()
}

/// Returns the temperature of the sensor that belongs to one physical core.
fn own_sensor(sensors: &[Sensor], core: u32) -> Option<f64> {
    let label = format!("{CORE_SENSOR}{core}");
    sensors
        .iter()
        .find(|sensor| sensor.label == label)
        .map(|sensor| sensor.celsius)
}

/// Returns the average of the processor sensors, or `None` when none exists.
fn processor_average(sensors: &[Sensor]) -> Option<f64> {
    let groups = APPLE_GROUPS
        .iter()
        .copied()
        .chain(std::iter::once(DRIVERS.as_slice()));
    for prefixes in groups {
        let found: Vec<f64> = sensors
            .iter()
            .filter(|sensor| prefixes.iter().any(|p| sensor.label.starts_with(p)))
            .map(|sensor| sensor.celsius)
            .collect();
        if !found.is_empty() {
            return Some(found.iter().sum::<f64>() / found.len() as f64);
        }
    }
    None
}

/// The reader that holds each read of the sensors of the machine.
///
/// The reader costs 61 ms for one read on the machine that measured it. The
/// sampler therefore creates a reader only after a query asked for a
/// temperature. The reader then reads the sensors one time each
/// [`SENSOR_INTERVAL_MS`].
pub struct SensorReader {
    components: Components,
    physical: Vec<Option<u32>>,
    held: HeldRead,
}

/// The time between two reads of the sensors, in milliseconds.
///
/// One read costs 61 ms on the machine that measured it. A read at each sample
/// of a collection of 1 second would spend 6 percent of one core on the
/// sensors. Nobody asked to set this number, so no field of the dashboard file
/// holds it.
pub const SENSOR_INTERVAL_MS: Timestamp = 5_000;

/// Returns true when the reader must read the sensors at the moment `now`.
///
/// The argument `last` is the moment of the last read, or `None` when the
/// reader has not read yet. The first read comes at once. A moment that is
/// earlier than `last` also asks for a read, because the clock went back.
pub fn read_is_due(last: Option<Timestamp>, now: Timestamp) -> bool {
    match last {
        None => true,
        Some(last) => {
            let passed = i128::from(now) - i128::from(last);
            !(0..i128::from(SENSOR_INTERVAL_MS)).contains(&passed)
        }
    }
}

/// The last read of the sensors, and the moment of that read.
#[derive(Debug, Default)]
struct HeldRead {
    at: Option<Timestamp>,
    values: Vec<Option<f64>>,
}

impl HeldRead {
    /// Returns the temperatures at the moment `now`.
    ///
    /// The method calls `read` when [`read_is_due`] says so. Between two reads
    /// it returns the temperatures of the last read again, so the history
    /// holds a number for each sample.
    fn at(&mut self, now: Timestamp, read: impl FnOnce() -> Vec<Option<f64>>) -> &[Option<f64>] {
        if read_is_due(self.at, now) {
            self.values = read();
            self.at = Some(now);
        }
        &self.values
    }
}

impl SensorReader {
    /// Returns a reader for a machine with the stated logical cores.
    ///
    /// The argument holds the position of each core in the list of the machine,
    /// as the operating system numbers it. The reader asks the operating system
    /// for the physical core of each one.
    pub fn new(logical: &[u32]) -> Self {
        Self {
            components: Components::new(),
            physical: logical
                .iter()
                .map(|n| physical_core(Path::new(CPU_FOLDER), *n))
                .collect(),
            held: HeldRead::default(),
        }
    }

    /// Returns the temperature of each core at the moment `now`.
    ///
    /// The reader reads the sensors only when [`SENSOR_INTERVAL_MS`] passed
    /// since the last read. It returns the last numbers between two reads.
    pub fn read(&mut self, now: Timestamp) -> Vec<Option<f64>> {
        let Self {
            components,
            physical,
            held,
        } = self;
        held.at(now, || read_sensors(components, physical)).to_vec()
    }
}

/// Reads the sensors of the machine again, and returns the temperature of each
/// core.
fn read_sensors(components: &mut Components, physical: &[Option<u32>]) -> Vec<Option<f64>> {
    {
        components.refresh(true);
        let sensors: Vec<Sensor> = components
            .list()
            .iter()
            .filter_map(|component| {
                let celsius = f64::from(component.temperature()?);
                celsius
                    .is_finite()
                    .then(|| Sensor::new(component.label(), celsius))
            })
            .collect();
        core_temperatures(&sensors, physical)
    }
}

/// The folder of Linux that holds one folder for each logical core.
const CPU_FOLDER: &str = "/sys/devices/system/cpu";

/// Returns the physical core of one logical core, when the machine says.
///
/// The argument `folder` is the folder that holds the folder `cpuN` of each
/// logical core. INFERRED: the file `topology/core_id` exists on Linux. Another
/// system returns `None`, and the rule then reads no sensor of a core.
fn physical_core(folder: &Path, logical: u32) -> Option<u32> {
    read_number(&folder.join(format!("cpu{logical}/topology/core_id")))
}

/// Reads one whole number from a file.
fn read_number(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_read_comes_at_once() {
        assert!(read_is_due(None, 0));
        assert!(read_is_due(None, 1_000_000));
    }

    #[test]
    fn no_read_comes_before_the_interval_has_passed() {
        assert!(!read_is_due(Some(10_000), 10_000));
        assert!(!read_is_due(Some(10_000), 10_000 + SENSOR_INTERVAL_MS - 1));
    }

    #[test]
    fn a_read_comes_when_the_interval_has_passed() {
        assert!(read_is_due(Some(10_000), 10_000 + SENSOR_INTERVAL_MS));
        assert!(read_is_due(Some(10_000), 10_000 + 3 * SENSOR_INTERVAL_MS));
    }

    #[test]
    fn a_read_comes_when_the_clock_went_back() {
        assert!(read_is_due(Some(10_000), 9_999));
        assert!(read_is_due(Some(i64::MAX), i64::MIN));
        assert!(read_is_due(Some(i64::MIN), i64::MAX));
    }

    #[test]
    fn the_numbers_of_the_last_read_repeat_between_two_reads() {
        let mut held = HeldRead::default();
        let mut reads = 0;
        let mut at = |now: Timestamp, value: f64| {
            held.at(now, || {
                reads += 1;
                vec![Some(value)]
            })
            .to_vec()
        };
        assert_eq!(at(0, 40.0), vec![Some(40.0)]);
        assert_eq!(at(1_000, 99.0), vec![Some(40.0)], "No read before 5 s.");
        assert_eq!(at(4_999, 99.0), vec![Some(40.0)], "No read before 5 s.");
        assert_eq!(at(5_000, 50.0), vec![Some(50.0)], "A read at 5 s.");
        assert_eq!(at(6_000, 99.0), vec![Some(50.0)]);
        assert_eq!(reads, 2, "Ten samples need two reads.");
    }

    fn sensors(list: &[(&str, f64)]) -> Vec<Sensor> {
        list.iter().map(|(l, c)| Sensor::new(l, *c)).collect()
    }

    fn cores(count: u32) -> Vec<Option<u32>> {
        (0..count).map(Some).collect()
    }

    /// An Intel machine with two physical cores and two streams on each core.
    #[test]
    fn each_core_takes_the_sensor_of_its_physical_core() {
        let list = sensors(&[
            ("coretemp Package id 0", 70.0),
            ("coretemp Core 0", 50.0),
            ("coretemp Core 1", 60.0),
        ]);
        let physical = [Some(0), Some(1), Some(0), Some(1)];
        assert_eq!(
            core_temperatures(&list, &physical),
            vec![Some(50.0), Some(60.0), Some(50.0), Some(60.0)],
            "Two cores of one physical core must share one sensor."
        );
    }

    #[test]
    fn a_machine_with_cluster_sensors_gives_each_core_their_average() {
        let list = sensors(&[
            ("pACC MTR Temp Sensor0", 50.0),
            ("pACC MTR Temp Sensor1", 60.0),
            ("eACC MTR Temp Sensor0", 40.0),
            ("PMU tdie0", 90.0),
        ]);
        assert_eq!(
            core_temperatures(&list, &cores(3)),
            vec![Some(50.0); 3],
            "The sensors that start with pACC or eACC must come first."
        );
    }

    /// This machine: 10 cores, and the sensors `PMU tdie0` to `PMU tdie10`.
    #[test]
    fn a_machine_with_die_sensors_alone_gives_each_core_their_average() {
        let list: Vec<Sensor> = (0..=10)
            .map(|n| Sensor::new(&format!("PMU tdie{n}"), 40.0 + f64::from(n)))
            .chain([Sensor::new("NAND CH0 temp", 30.0)])
            .collect();
        let result = core_temperatures(&list, &[None; 10]);
        assert_eq!(result, vec![Some(45.0); 10]);
    }

    #[test]
    fn a_machine_with_a_driver_sensor_gives_each_core_that_number() {
        let list = sensors(&[("k10temp Tctl", 55.0), ("nvme Composite", 30.0)]);
        assert_eq!(
            core_temperatures(&list, &[Some(0), Some(1)]),
            vec![Some(55.0), Some(55.0)]
        );
    }

    #[test]
    fn a_machine_with_no_processor_sensor_gives_each_core_no_number() {
        let list = sensors(&[("nvme Composite", 30.0), ("battery", 28.0)]);
        assert_eq!(
            core_temperatures(&list, &cores(2)),
            vec![None, None],
            "A sensor of another part must not give a core a number."
        );
        assert_eq!(core_temperatures(&[], &cores(2)), vec![None, None]);
    }

    #[test]
    fn a_core_with_no_sensor_of_its_own_takes_the_average() {
        let list = sensors(&[
            ("coretemp Core 0", 50.0),
            ("coretemp Package id 0", 70.0),
            ("k10temp Tctl", 60.0),
        ]);
        let physical = [Some(0), Some(1), None];
        assert_eq!(
            core_temperatures(&list, &physical),
            vec![Some(50.0), Some(65.0), Some(65.0)],
            "Only the cores with a sensor must take that sensor."
        );
    }

    #[test]
    fn a_core_sensor_does_not_match_a_longer_number() {
        let list = sensors(&[("coretemp Core 10", 80.0)]);
        assert_eq!(
            core_temperatures(&list, &[Some(1)]),
            vec![None],
            "Core 1 must not take the sensor of core 10."
        );
    }

    #[test]
    fn the_physical_core_comes_from_the_file_core_id_of_the_logical_core() {
        let folder =
            std::env::temp_dir().join(format!("thunderbox-core-id-{}", std::process::id()));
        let topology = folder.join("cpu3/topology");
        std::fs::create_dir_all(&topology).unwrap();
        std::fs::write(topology.join("core_id"), "1\n").unwrap();
        assert_eq!(physical_core(&folder, 3), Some(1));
        assert_eq!(
            physical_core(&folder, 4),
            None,
            "A core with no file has no physical core."
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_machine_with_no_core_gives_no_temperature() {
        assert!(core_temperatures(&sensors(&[("PMU tdie0", 40.0)]), &[]).is_empty());
    }
}
