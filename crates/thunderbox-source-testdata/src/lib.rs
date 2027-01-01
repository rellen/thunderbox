//! A data source that makes test data. A developer can build a panel with this
//! data source, and needs no other backend.
//!
//! This data source has two properties.
//!
//! - The data does not change between two runs. A test that compares a picture
//!   of a panel therefore gives the same result each time.
//! - Each value depends only on its own time. A value never depends on its
//!   position in the result. One moment in time therefore gives one value, for
//!   every number of points that a caller asks for. A person who makes a panel
//!   wider sees the same shape at a higher resolution. The time of a point lies
//!   on a grid of time that does not move with the window. The same moment
//!   therefore keeps its value when the window moves.
//!
//! The second property matters for a test. A caller reduces the number of
//! points to the width of the panel. A test of that step needs a signal that
//! does not change when the number of points changes.
//!
//! The query `processes` returns a list of invented processes, and not a
//! signal over time. The list has the shape of the list of the sysinfo data
//! source. A top panel can therefore draw it, and the picture then shows
//! nothing of the machine that draws it. The values of the list depend only on
//! the end of the window, so the list keeps both properties above.
//!
//! The queries `memory.bytes`, `memory.cache`, `memory.free`, `memory.apps`,
//! `memory.wired`, `memory.compressed`, `swap.bytes`, `swap.in`, `swap.out`,
//! and `memory.pressure` follow the sysinfo queries of the same names. They
//! have the same names, units, and declared limits. The three parts
//! `memory.apps`, `memory.wired`, and `memory.compressed` add up to
//! `memory.bytes` at each point. A scene can draw a panel of the memory with no
//! data of a machine. ADR 0144 and ADR 0153 in `docs/contributor/adr` record
//! them.
//!
//! The queries `network.rx.interfaces` and `network.tx.interfaces` follow the
//! sysinfo queries of the same names. Each returns three invented interfaces,
//! `eth0`, `tun0`, and `wlan0`, with the label `interface`. The queries
//! `network.rx` and `network.tx` return the sum of the three at each point. A
//! scene can then draw a panel of groups with no data of a machine. ADR 0169 in
//! `docs/contributor/adr` records them.

// Only the tests of this crate hold `unsafe` code. ADR 0214 in
// docs/contributor/adr records the rule.
#![cfg_attr(not(test), forbid(unsafe_code))]

use async_trait::async_trait;
use thunderbox_core::{
    Error, Field, FieldConfig, Frame, QueryRequest, Result, SourceDecl, TimeGrid, Timestamp, Values,
};
use thunderbox_source::{DataSource, SourceDescriptor};

/// The type name that a dashboard writes in the `kind` field.
pub const KIND: &str = "testdata";

/// The signals that this data source can make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A signal that moves slowly between 0 and 100.
    RandomWalk,
    /// A smooth wave. This signal shows the resolution of a marker clearly.
    Sine,
    /// A straight rise from 0 to 100 in each period of 60 seconds. The value
    /// falls to 0 at the end of each period.
    Ramp,
    /// A signal that moves slowly, and that has holes in the data. This signal
    /// tests how a panel shows a hole.
    Gappy,
    /// The temperature of each core, in degrees Celsius. The signal moves
    /// slowly between 35 and 95. It has the label `core` and the unit
    /// `celsius`, as the query `temperature.cores` of the sysinfo data source
    /// has.
    Temperature,
    /// The load of each core, in percent. The signal moves slowly between 0
    /// and 100. It has the label `core` and the unit `percent`, as the query
    /// `cpu.cores` of the sysinfo data source has.
    CpuCores,
    /// The share of the processor that user code takes, in percent. The
    /// signal moves slowly between 5 and 65. A stacked chart draws it below
    /// the share of system code (ADR 0141 in `docs/contributor/adr`).
    CpuUser,
    /// The share of the processor that system code takes, in percent. The
    /// signal moves slowly between 2 and 27, so the sum of the two shares
    /// stays between 7 and 92. The signal does not follow the share of user
    /// code.
    CpuSystem,
    /// The memory in use, in bytes. It stays under [`MEMORY_TOTAL`].
    MemoryUsed,
    /// The cache of the memory, in bytes. It stays under [`MEMORY_TOTAL`].
    MemoryCache,
    /// The memory of programs, in bytes. It is a part of the memory in use.
    MemoryApps,
    /// The wired memory, in bytes. It is what the memory of programs and the
    /// compressed memory leave of the memory in use.
    MemoryWired,
    /// The compressed memory, in bytes. It is a part of the memory in use.
    MemoryCompressed,
    /// The free memory, in bytes. It is what the memory in use and the cache
    /// leave of [`MEMORY_TOTAL`].
    MemoryFree,
    /// The swap area in use, in bytes. It stays under [`SWAP_TOTAL`].
    SwapUsed,
    /// The bytes in each second that move into memory from the swap area.
    SwapIn,
    /// The bytes in each second that move out of memory into the swap area.
    SwapOut,
    /// The share of time in which a task waits for memory, in percent.
    Pressure,
    /// The bytes that the invented machine received in each second. It is the
    /// sum of the three interfaces of [`INTERFACES`].
    NetworkRx,
    /// The bytes that the invented machine sent in each second. It is the sum
    /// of the three interfaces of [`INTERFACES`].
    NetworkTx,
    /// The bytes that each interface of [`INTERFACES`] received in each
    /// second. One series for each interface, with the label `interface`.
    NetworkRxInterfaces,
    /// The bytes that each interface of [`INTERFACES`] sent in each second.
    /// One series for each interface, with the label `interface`.
    NetworkTxInterfaces,
}

impl Shape {
    /// Reads the name of a signal.
    ///
    /// # Errors
    ///
    /// This function returns an error if the name is not in the list above.
    fn parse(expr: &str) -> Result<Self> {
        match expr.trim() {
            "random_walk" => Ok(Self::RandomWalk),
            "sine" => Ok(Self::Sine),
            "ramp" => Ok(Self::Ramp),
            "gappy" => Ok(Self::Gappy),
            "temperature.cores" => Ok(Self::Temperature),
            "cpu.cores" => Ok(Self::CpuCores),
            "cpu.user" => Ok(Self::CpuUser),
            "cpu.system" => Ok(Self::CpuSystem),
            "memory.bytes" => Ok(Self::MemoryUsed),
            "memory.cache" => Ok(Self::MemoryCache),
            "memory.free" => Ok(Self::MemoryFree),
            "memory.apps" => Ok(Self::MemoryApps),
            "memory.wired" => Ok(Self::MemoryWired),
            "memory.compressed" => Ok(Self::MemoryCompressed),
            "swap.bytes" => Ok(Self::SwapUsed),
            "swap.in" => Ok(Self::SwapIn),
            "swap.out" => Ok(Self::SwapOut),
            "memory.pressure" => Ok(Self::Pressure),
            "network.rx" => Ok(Self::NetworkRx),
            "network.tx" => Ok(Self::NetworkTx),
            "network.rx.interfaces" => Ok(Self::NetworkRxInterfaces),
            "network.tx.interfaces" => Ok(Self::NetworkTxInterfaces),
            other => Err(Error::Query(format!(
                "The data source testdata knows no query {other:?}. The known queries are \
                 random_walk, sine, ramp, gappy, cpu.cores, cpu.user, cpu.system, \
                 temperature.cores, memory.bytes, memory.cache, memory.free, memory.apps, \
                 memory.wired, memory.compressed, swap.bytes, swap.in, swap.out, \
                 memory.pressure, network.rx, network.tx, network.rx.interfaces, \
                 network.tx.interfaces, and {PROCESSES}."
            ))),
        }
    }
}

/// The total memory of the invented machine, in bytes. The value is 16 Gi.
const MEMORY_TOTAL: u64 = 16 << 30;

/// The total swap area of the invented machine, in bytes. The value is 4 Gi.
const SWAP_TOTAL: u64 = 4 << 30;

/// The largest rate of the swap traffic, in bytes in each second. The value is
/// 20 Mi.
const SWAP_RATE_MAX: f64 = (20 << 20) as f64;

/// The largest value of the invented pressure, in percent.
const PRESSURE_MAX: f64 = 30.0;

/// The name of the label that separates one invented interface from another.
/// The sysinfo data source uses the same name.
const INTERFACE_LABEL: &str = "interface";

/// The name of the label that separates one invented core from another. The
/// sysinfo data source uses the same name.
const CORE_LABEL: &str = "core";

/// The name of the label that holds the letter of the type of an invented core.
/// The sysinfo data source uses the same name.
const CORE_TYPE_LABEL: &str = "core_type";

/// The invented interfaces of the queries of the network, in the order of
/// their names.
///
/// Each entry holds the name of the interface and the largest rate that it
/// receives, in bytes in each second. An interface sends a quarter of that
/// rate at most. The names are common names of interfaces, and no machine
/// gave them. ADR 0169 in `docs/contributor/adr` records the queries.
const INTERFACES: [(&str, f64); 3] = [
    ("eth0", (2 << 20) as f64),
    ("tun0", (128 << 10) as f64),
    ("wlan0", (512 << 10) as f64),
];

/// Returns the rate of one invented interface at one moment, in whole bytes
/// in each second.
///
/// The argument `index` is the position of the interface in [`INTERFACES`].
/// The series numbers from 50 000 on keep the interfaces apart from the other
/// signals, and each interface and each direction takes a number of its own.
/// Each rate is a whole number, so the sum of the three rates is exact.
fn interface_rate(seed: u64, index: usize, sent: bool, t_ms: i64) -> f64 {
    let (_, peak) = INTERFACES[index];
    let share = if sent { 0.25 } else { 1.0 };
    let series = 50_000 + 2 * index + usize::from(sent);
    (peak * share * drift(seed, series, t_ms)).round()
}

impl Shape {
    /// Returns true when the signal describes the memory of the invented
    /// machine. Such a signal holds one series, whatever the option `series`
    /// states, as the sysinfo data source does.
    fn is_memory(self) -> bool {
        matches!(
            self,
            Self::MemoryUsed
                | Self::MemoryCache
                | Self::MemoryFree
                | Self::MemoryApps
                | Self::MemoryWired
                | Self::MemoryCompressed
                | Self::SwapUsed
                | Self::SwapIn
                | Self::SwapOut
                | Self::Pressure
        )
    }

    /// Returns true when the signal describes the network of the invented
    /// machine. Such a signal holds the same series whatever the option
    /// `series` states, as the sysinfo data source does.
    fn is_network(self) -> bool {
        matches!(
            self,
            Self::NetworkRx
                | Self::NetworkTx
                | Self::NetworkRxInterfaces
                | Self::NetworkTxInterfaces
        )
    }

    /// Returns the unit, the label, and the limits of the column of this
    /// signal.
    fn column(self) -> (&'static str, &'static str, f64, Option<f64>) {
        match self {
            Self::Temperature => ("celsius", CORE_LABEL, 0.0, Some(100.0)),
            Self::CpuCores => ("percent", CORE_LABEL, 0.0, Some(100.0)),
            Self::MemoryUsed
            | Self::MemoryCache
            | Self::MemoryFree
            | Self::MemoryApps
            | Self::MemoryWired
            | Self::MemoryCompressed => ("bytes", "", 0.0, Some(MEMORY_TOTAL as f64)),
            Self::SwapUsed => ("bytes", "", 0.0, Some(SWAP_TOTAL as f64)),
            Self::SwapIn | Self::SwapOut | Self::NetworkRx | Self::NetworkTx => {
                ("bytes/s", "", 0.0, None)
            }
            Self::NetworkRxInterfaces | Self::NetworkTxInterfaces => {
                ("bytes/s", INTERFACE_LABEL, 0.0, None)
            }
            Self::Pressure => ("percent", "", 0.0, Some(100.0)),
            _ => ("percent", "series", 0.0, Some(100.0)),
        }
    }
}

/// The largest number of points that one query returns.
///
/// The request carries a number of points that a caller chooses, and that
/// number can be as large as a `u32` holds. This limit is far above the width
/// of any terminal.
const MAX_POINTS: usize = 100_000;

/// The time of one period of the signal `ramp`, in milliseconds.
const RAMP_PERIOD_MS: i64 = 60_000;

/// The text of the query that returns a list of invented processes.
const PROCESSES: &str = "processes";

/// The invented processes of the query `processes`.
///
/// Each row holds six values:
///
/// - the name of the process;
/// - the name of the user who owns the process, an invented name that fits the
///   cells of the column `user` in a narrow panel;
/// - the largest share of the processor that the process reaches;
/// - the memory that the process holds on average, in millions of bytes;
/// - the CPU time that the process had used at the start of the day of the
///   invented machine, in seconds;
/// - the age of the process at the start of that day, in seconds.
///
/// A share of 100 is one whole core, as the sysinfo data source reports it. The
/// process `compiler` therefore reaches almost two cores. The process
/// `indexer` is old and used little CPU time in its life, so its share over
/// the life is small. Its share now reaches 80, so the lift of the lazy order
/// moves it up to the top at some moments (ADR 0195 in docs/contributor/adr).
const PROCESS_TABLE: [(&str, &str, f64, f64, u64, u64); 12] = [
    ("init", "root", 2.0, 12.0, 41, 2_592_000),
    ("shell", "guest", 4.0, 6.0, 187, 86_400),
    ("editor", "build", 25.0, 180.0, 7_320, 28_800),
    ("compiler", "build", 190.0, 900.0, 154_800, 172_800),
    ("browser", "guest", 60.0, 2100.0, 612_345, 1_209_600),
    ("database", "daemon", 45.0, 1400.0, 3_700_000, 8_640_000),
    ("server", "web", 35.0, 350.0, 98_765, 864_000),
    ("indexer", "daemon", 80.0, 260.0, 21_600, 2_592_000),
    ("backup", "root", 30.0, 120.0, 2_459, 7_200),
    ("logger", "daemon", 6.0, 40.0, 3_599, 2_592_000),
    ("player", "guest", 15.0, 210.0, 59, 600),
    ("terminal", "guest", 8.0, 90.0, 12, 120),
];

/// The width of the column `lazy`, in cells. It is the width of the list of
/// the sysinfo data source (ADR 0195 in docs/contributor/adr).
const LAZY_WIDTH: u16 = 5;

/// The width of the column `cputime`, in cells. It is the width of the list of
/// the sysinfo data source, and the unit `duration` writes its widest text in
/// it (ADR 0189 in docs/contributor/adr).
const CPU_TIME_WIDTH: u16 = 9;

/// The length of the day of the invented machine, in milliseconds. The CPU time
/// of a process grows from its start of the day, and it returns to that start at
/// the end of the day.
const CPU_TIME_DAY_MS: i64 = 86_400_000;

/// Mixes the bits of a number. This function is the splitmix64 algorithm.
///
/// The function is small, and it gives the same result for the same input. It
/// is not a source of secure random numbers. A test signal does not need one.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Returns a number that is 0 or more and less than 1.
///
/// The result depends only on the seed, the series, and the cell.
fn unit(seed: u64, series: usize, cell: i64) -> f64 {
    let h = mix(seed ^ ((series as u64) << 32) ^ cell as u64);
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Returns a smooth signal at one moment in time.
///
/// The function mixes the bits of the two grid points that enclose `t_ms`. It
/// then blends the two results with a smooth curve. The grid follows absolute
/// time. The grid does not follow the position of the value in the result. The
/// curve is therefore the same for every number of points.
fn value_noise(seed: u64, series: usize, t_ms: i64, grid_ms: i64) -> f64 {
    let cell = t_ms.div_euclid(grid_ms);
    let frac = t_ms.rem_euclid(grid_ms) as f64 / grid_ms as f64;
    let (a, b) = (unit(seed, series, cell), unit(seed, series, cell + 1));
    let s = frac * frac * (3.0 - 2.0 * frac);
    a + (b - a) * s
}

/// Returns a slow signal that is 0 or more and 1 or less.
///
/// The function adds three copies of the smooth signal. Each copy uses a
/// smaller grid and a smaller amplitude than the copy before it. The sum moves
/// like a walk, but it stays smooth at every resolution.
fn drift(seed: u64, series: usize, t_ms: i64) -> f64 {
    const OCTAVES: [(i64, f64); 3] = [(20_000, 0.6), (7_000, 0.3), (2_500, 0.1)];
    OCTAVES
        .iter()
        .map(|(grid, amp)| value_noise(seed, series, t_ms, *grid) * amp)
        .sum::<f64>()
        .clamp(0.0, 1.0)
}

/// Returns the memory in use of the invented machine, in whole bytes.
///
/// The value lies between 30 and 65 percent of [`MEMORY_TOTAL`]. The series
/// numbers from 40 000 on keep the memory signals apart from the other
/// signals. The shares of the processor use the numbers from 20 000 and from
/// 30 000 on.
fn memory_used(seed: u64, t_ms: i64) -> f64 {
    (MEMORY_TOTAL as f64 * (0.30 + 0.35 * drift(seed, 40_000, t_ms))).round()
}

/// Returns the cache of the invented machine, in whole bytes.
///
/// The value lies between 10 and 30 percent of [`MEMORY_TOTAL`]. The memory in
/// use and the cache together stay under 95 percent, so the free memory is
/// never 0.
fn memory_cache(seed: u64, t_ms: i64) -> f64 {
    (MEMORY_TOTAL as f64 * (0.10 + 0.20 * drift(seed, 40_001, t_ms))).round()
}

/// Returns the memory of programs of the invented machine, in whole bytes.
///
/// The value is a share of the memory in use. The share lies between 45 and 65
/// percent. The series number 40 006 gives it a motion of its own, so the share
/// does not follow the memory in use. The signals before it use the numbers
/// 40 000 to 40 005.
fn memory_apps(seed: u64, t_ms: i64) -> f64 {
    (memory_used(seed, t_ms) * (0.45 + 0.20 * drift(seed, 40_006, t_ms))).round()
}

/// Returns the compressed memory of the invented machine, in whole bytes.
///
/// The value is a share of the memory in use. The share lies between 3 and 15
/// percent. The series number 40 007 gives it a motion of its own.
fn memory_compressed(seed: u64, t_ms: i64) -> f64 {
    (memory_used(seed, t_ms) * (0.03 + 0.12 * drift(seed, 40_007, t_ms))).round()
}

/// Returns the wired memory of the invented machine, in whole bytes.
///
/// The value is what the memory of programs and the compressed memory leave of
/// the memory in use. Each of the two parts holds a whole number of bytes, so
/// the three parts add up to the memory in use with no error. The two shares
/// together stay under 80 percent, so the wired memory is never 0.
fn memory_wired(seed: u64, t_ms: i64) -> f64 {
    memory_used(seed, t_ms) - memory_apps(seed, t_ms) - memory_compressed(seed, t_ms)
}

/// Returns a number from 0 to 1 that rests at 0 while `level` is at or under
/// `rest`, and that rises to 1 as `level` rises to 1.
///
/// A rate of swap traffic and a pressure of memory rest at 0 most of the
/// time, and they rise in short bursts.
fn burst(level: f64, rest: f64) -> f64 {
    ((level - rest) / (1.0 - rest)).clamp(0.0, 1.0)
}

/// Returns the value of an option as a whole number that is 0 or more.
///
/// # Errors
///
/// This function returns an error if the value is not such a number.
fn count(key: &str, value: &toml::Value) -> Result<i64> {
    value.as_integer().filter(|n| *n >= 0).ok_or_else(|| {
        Error::Dashboard(format!(
            "the {key} of a testdata source must be a whole number that is 0 or more"
        ))
    })
}

/// The largest number of series of one answer.
///
/// Each series takes memory and time, so a limit keeps a dashboard file from
/// the use of all the memory.
const MAX_SERIES: usize = 1_000;

/// A data source that makes test data.
#[derive(Debug, Clone)]
pub struct TestData {
    seed: u64,
    /// The number of series that each query returns.
    series: usize,
    /// The count of the efficiency cores, which come first. The field `None`
    /// states that the cores have no known type.
    efficiency_cores: Option<usize>,
}

impl Default for TestData {
    fn default() -> Self {
        Self {
            seed: 0x0BAD_CAFE,
            series: 1,
            efficiency_cores: None,
        }
    }
}

impl TestData {
    /// Returns a data source that uses the default seed and one series.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the seed and returns the data source.
    ///
    /// Two data sources that have a different seed make a different signal.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Sets the number of series and returns the data source.
    ///
    /// The method raises a value of 0 to 1, and it lowers a value above 1,000 to
    /// 1,000.
    pub fn with_series(mut self, series: usize) -> Self {
        self.series = series.clamp(1, MAX_SERIES);
        self
    }

    /// Sets the count of the efficiency cores and returns the data source.
    ///
    /// The first `count` cores of the queries `cpu.cores` and
    /// `temperature.cores` are then efficiency cores, and each other core is a
    /// performance core. A data source that does not call this method has cores
    /// with no known type. ADR 0213 in `docs/contributor/adr` records the rule.
    pub fn with_efficiency_cores(mut self, count: usize) -> Self {
        self.efficiency_cores = Some(count);
        self
    }

    /// Returns the letter of the type of one invented core: `E`, `P`, or `C` for
    /// a core with no known type. The sysinfo data source uses the same letters.
    fn core_letter(&self, core: usize) -> &'static str {
        match self.efficiency_cores {
            None => "C",
            Some(count) if core < count => "E",
            Some(_) => "P",
        }
    }

    /// Returns a data source from the declaration in a dashboard.
    ///
    /// The function reads these options. It returns an error for any other
    /// option.
    ///
    /// - `seed`, which holds a whole number that is 0 or more;
    /// - `series`, which holds the number of series that a query returns;
    /// - `efficiency_cores`, which holds the count of the efficiency cores.
    ///
    /// # Errors
    ///
    /// This function returns an error in each of these conditions:
    ///
    /// - the declaration holds an option that is not in the list above;
    /// - a value is not a whole number that is 0 or more;
    /// - the value of `series` is more than 1,000.
    pub fn from_declaration(declaration: &SourceDecl) -> Result<Self> {
        let mut source = Self::new();
        for (key, value) in &declaration.options {
            match key.as_str() {
                "seed" => source = source.with_seed(count(key, value)? as u64),
                "series" => {
                    let series = count(key, value)?;
                    if series > MAX_SERIES as i64 {
                        return Err(Error::Dashboard(format!(
                            "the {key} of a testdata source must be {MAX_SERIES} or less"
                        )));
                    }
                    source = source.with_series(series as usize);
                }
                "efficiency_cores" => {
                    source = source.with_efficiency_cores(count(key, value)? as usize);
                }
                other => {
                    return Err(Error::Dashboard(format!(
                        "a testdata source has no option {other:?}; it takes \
                         seed, series, and efficiency_cores"
                    )));
                }
            }
        }
        Ok(source)
    }

    /// Returns the times of the points.
    ///
    /// The result holds at most [`MAX_POINTS`] times. A caller that asks for
    /// more gets that number, so that a request cannot use all the memory.
    ///
    /// The times lie on a [`TimeGrid`] that does not move with the window. The
    /// width of a step is the width of the window divided by the count of
    /// points. The last point stands on the first moment of the step that holds
    /// the end of the window. Each earlier point stands on the first moment of
    /// the step before it. The same moment therefore keeps its time. The window
    /// can move. The first time is never before the start of the window.
    ///
    /// A request has no grid in three cases: its window is not wider than 0,
    /// its width does not fit in the type of the time, or a step is shorter
    /// than one millisecond. The times then lie at an even distance apart,
    /// from the start of the window.
    fn timestamps(req: &QueryRequest) -> Vec<Timestamp> {
        let n = (req.max_data_points.max(1) as usize).min(MAX_POINTS);
        let grid = req
            .to
            .checked_sub(req.from)
            .and_then(|width| TimeGrid::exact(width, n as u32));
        if let Some(grid) = grid {
            let last = grid.step_of(req.to);
            let first = last.saturating_sub(n as i64 - 1);
            return (first..=last).map(|k| grid.start_of_step(k)).collect();
        }
        let span = i128::from(req.span_ms());
        let from = i128::from(req.from);
        (0..n)
            .map(|i| {
                // The product of a wide span and an index does not fit in an
                // `i64`, so the sum uses a wider number. The result lies
                // between `from` and `from + span`. The clamp guards the case
                // of a range in the wrong order, which gives a span of 1.
                let at = from + span * i as i128 / n as i128;
                at.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
            })
            .collect()
    }

    /// Returns the list of invented processes at one moment.
    ///
    /// The frame holds one row for each process. It holds the seven columns of
    /// the list of the sysinfo data source:
    ///
    /// - `pid` as an identifier;
    /// - `name` and `user` as text with the weights 3 and 1;
    /// - `cpu` as a share;
    /// - `lazy` as the share over the life of the process, which the column
    ///   `cpu` lifts;
    /// - `cputime` as whole seconds with the unit `duration`;
    /// - `MemB` in bytes, in the short form.
    ///
    /// The CPU time grows during the day with half of the peak share of the
    /// process. It returns to its start at the end of the day. The age of the
    /// process grows with the day in the same way. The share over the life is
    /// the CPU time over the age. The rows come in the
    /// order of the number of each process, as the rows of that list do.
    ///
    /// Each value depends only on the seed and on `at`. The share of each
    /// process moves slowly, so the order of a top panel changes over a few
    /// seconds and not on every refresh.
    fn processes(&self, at: Timestamp) -> Frame {
        let count = PROCESS_TABLE.len();
        let mut pids = Vec::with_capacity(count);
        let mut users = Vec::with_capacity(count);
        let mut names = Vec::with_capacity(count);
        let mut cpu = Vec::with_capacity(count);
        let mut memory = Vec::with_capacity(count);
        let mut cpu_time = Vec::with_capacity(count);
        let mut lazy = Vec::with_capacity(count);
        let day = at.rem_euclid(CPU_TIME_DAY_MS) as f64;
        for (index, (name, user, peak, megabytes, base, age)) in PROCESS_TABLE.iter().enumerate() {
            pids.push(Some((1 + 211 * index) as f64));
            users.push(Some((*user).to_string()));
            names.push(Some((*name).to_string()));
            cpu.push(Some(peak * drift(self.seed, index, at)));
            // The memory reads a series of its own, so its value does not
            // follow the share of the processor.
            let swing = 0.8 + 0.4 * drift(self.seed, count + index, at);
            memory.push(Some(megabytes * 1_000_000.0 * swing));
            // The process uses half of its peak share on average. A share of
            // 100 is one core, so each millisecond adds `peak / 200` ms.
            // The column drops the part of a second, as the sysinfo list does.
            let grown = (day * peak / 200.0) as u64;
            let used = base * 1_000 + grown;
            cpu_time.push(Some((used / 1_000) as f64));
            // The share over the life is the CPU time over the age, in
            // percent, as the sysinfo list states it.
            let lived = *age as f64 * 1_000.0 + day;
            lazy.push(Some(used as f64 / lived * 100.0));
        }
        let text = |name: &str, values: Vec<Option<String>>| Field {
            name: name.into(),
            values: Values::Str(values),
            ..Default::default()
        };
        // The column has the unit and the width of the sysinfo list, so it
        // keeps its width at each refresh.
        let cpu_time = Field::f64("cputime", cpu_time).with_config(FieldConfig {
            unit: Some("duration".into()),
            min: Some(0.0),
            width: Some(CPU_TIME_WIDTH),
            ..Default::default()
        });
        let cpu = Field::f64("cpu", cpu).with_config(FieldConfig {
            unit: Some("percent".into()),
            min: Some(0.0),
            width: Some(4),
            ..Default::default()
        });
        // The column names the column `cpu` in its field `lift_by`, as the
        // sysinfo list does.
        let lazy = Field::f64("lazy", lazy).with_config(FieldConfig {
            unit: Some("percent".into()),
            min: Some(0.0),
            width: Some(LAZY_WIDTH),
            lift_by: Some("cpu".into()),
            ..Default::default()
        });
        // The column holds bytes in the short form, as the list of the sysinfo
        // data source does.
        let memory = Field::f64("MemB", memory).with_config(FieldConfig {
            unit: Some("bytes".into()),
            short: Some(true),
            min: Some(0.0),
            width: Some(5),
            ..Default::default()
        });
        let identifier = Field::f64("pid", pids).with_config(FieldConfig {
            identifier: true,
            width: Some(6),
            ..Default::default()
        });
        // The columns `name` and `user` have no width. They share the free room
        // with the weights 3 and 1, as in the list of the sysinfo data source.
        let name = text("name", names).with_config(FieldConfig {
            flex: Some(3),
            ..Default::default()
        });
        let user = text("user", users).with_config(FieldConfig {
            flex: Some(1),
            ..Default::default()
        });
        Frame::named(
            PROCESSES,
            vec![identifier, name, user, cpu, lazy, cpu_time, memory],
        )
    }

    /// Returns the value at one moment in time.
    ///
    /// The result depends only on `t_ms`. It never depends on the position of
    /// the value in the result, and it never depends on the window. The method
    /// returns `None` at a hole in the data.
    fn value_at(&self, shape: Shape, series: usize, t_ms: i64) -> Option<f64> {
        // The hole lasts ten seconds in each minute. The hole follows absolute
        // time. It therefore stays in place when a person moves or scales the
        // time range.
        if matches!(shape, Shape::Gappy) && t_ms.div_euclid(10_000).rem_euclid(6) == 3 {
            return None;
        }
        let v = match shape {
            Shape::RandomWalk | Shape::Gappy | Shape::CpuCores => {
                100.0 * drift(self.seed, series, t_ms)
            }
            Shape::Sine => {
                // The period is a number of seconds. The wave therefore keeps
                // its frequency for every number of points. Each series starts
                // at a different point in the wave, so that a person can tell
                // the series apart.
                let phase = series as f64 * 0.7;
                let secs = t_ms as f64 / 1000.0;
                50.0 + 45.0 * (secs * std::f64::consts::TAU / 30.0 + phase).sin()
            }
            Shape::Temperature => {
                // The series number moves by 10 000, so that a core does not
                // follow the signal `random_walk` of the same number.
                35.0 + 60.0 * drift(self.seed, 10_000 + series, t_ms)
            }
            // The series numbers move by 20 000 and by 30 000, so that no
            // share follows another signal of the same series.
            Shape::CpuUser => 5.0 + 60.0 * drift(self.seed, 20_000 + series, t_ms),
            Shape::CpuSystem => 2.0 + 25.0 * drift(self.seed, 30_000 + series, t_ms),
            Shape::MemoryUsed => memory_used(self.seed, t_ms),
            Shape::MemoryCache => memory_cache(self.seed, t_ms),
            Shape::MemoryApps => memory_apps(self.seed, t_ms),
            Shape::MemoryWired => memory_wired(self.seed, t_ms),
            Shape::MemoryCompressed => memory_compressed(self.seed, t_ms),
            Shape::MemoryFree => {
                // The three layers add up to the total. Each of the two other
                // layers holds a whole number of bytes, so the sum is exact.
                MEMORY_TOTAL as f64 - memory_used(self.seed, t_ms) - memory_cache(self.seed, t_ms)
            }
            Shape::SwapUsed => {
                (SWAP_TOTAL as f64 * (0.05 + 0.5 * drift(self.seed, 40_002, t_ms))).round()
            }
            Shape::SwapIn => SWAP_RATE_MAX * burst(drift(self.seed, 40_003, t_ms), 0.45),
            Shape::SwapOut => SWAP_RATE_MAX * burst(drift(self.seed, 40_004, t_ms), 0.45),
            Shape::Pressure => PRESSURE_MAX * burst(drift(self.seed, 40_005, t_ms), 0.5),
            // The sum of the three interfaces. Each rate is a whole number, so
            // the sum is exact.
            Shape::NetworkRx | Shape::NetworkTx => (0..INTERFACES.len())
                .map(|index| interface_rate(self.seed, index, shape == Shape::NetworkTx, t_ms))
                .sum(),
            // The argument `series` is the position of the interface.
            Shape::NetworkRxInterfaces | Shape::NetworkTxInterfaces => {
                interface_rate(self.seed, series, shape == Shape::NetworkTxInterfaces, t_ms)
            }
            Shape::Ramp => {
                // The rise follows absolute time, and not the window. Each
                // period starts at 0 and reaches 100 at its end. The value
                // then falls to 0 and the next period starts.
                let into = t_ms.rem_euclid(RAMP_PERIOD_MS);
                100.0 * into as f64 / RAMP_PERIOD_MS as f64
            }
        };
        Some(v)
    }
}

#[async_trait]
impl DataSource for TestData {
    fn descriptor(&self) -> SourceDescriptor {
        // This data source returns exactly the number of points that the
        // caller asks for. The caller therefore does not reduce them again.
        SourceDescriptor::new("testdata", "Test data").downsampling()
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        if req.query.expr.trim() == PROCESSES {
            // The list describes one moment, and the end of the window is that
            // moment. A window in the past therefore shows the list of that
            // moment.
            return Ok(vec![self.processes(req.to)]);
        }
        let shape = Shape::parse(&req.query.expr)?;
        let stamps = Self::timestamps(&req);

        let mut fields = vec![Field::time("time", stamps.clone())];
        let series = match shape {
            Shape::NetworkRxInterfaces | Shape::NetworkTxInterfaces => INTERFACES.len(),
            _ if shape.is_memory() || shape.is_network() => 1,
            _ => self.series,
        };
        for s in 0..series {
            let values: Vec<Option<f64>> =
                stamps.iter().map(|t| self.value_at(shape, s, *t)).collect();
            // The load and the temperature of a core have the label and the
            // unit of the sysinfo data source. Every other signal has the
            // label `series`.
            let (unit, label, min, max) = shape.column();
            let mut field = Field::f64(req.query.expr.clone(), values).with_config(FieldConfig {
                unit: Some(unit.into()),
                min: Some(min),
                max,
                ..Default::default()
            });
            if label == INTERFACE_LABEL
                && let Some((name, _)) = INTERFACES.get(s)
            {
                // Each interface carries its name, as in the sysinfo data
                // source. That data source also states the name that a panel
                // draws, so a target with no pattern shows the short name.
                field.name = (*name).to_string();
                field.config.display_name = Some((*name).to_string());
                field = field.with_label(label, *name);
            } else if !label.is_empty() {
                field = field.with_label(label, s.to_string());
            }
            if label == CORE_LABEL {
                // The type of a core separates no series, so a target with no
                // pattern keeps the name that it has with the label core alone.
                field.config.display_name = Some(field.display_name());
                field = field.with_label(CORE_TYPE_LABEL, self.core_letter(s));
            }
            fields.push(field);
        }
        Ok(vec![Frame::named(req.query.expr.clone(), fields)])
    }

    async fn label_values(&self, _query: &str) -> Result<Vec<String>> {
        Ok((0..self.series).map(|s| s.to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_core::{Query, RelativeTime, TimeRange};

    fn req(expr: &str, points: u32) -> QueryRequest {
        QueryRequest::new(
            Query {
                source: "t".into(),
                expr: expr.into(),
            },
            &TimeRange {
                from: RelativeTime::Offset(-60_000),
                to: RelativeTime::Now,
            },
            1_000_000,
            points,
        )
    }

    fn run(src: &TestData, expr: &str, points: u32) -> Result<Vec<Frame>> {
        block_on(src.query(req(expr, points)))
    }

    #[test]
    fn query_returns_the_number_of_points_that_the_caller_asks_for() {
        let src = TestData::new();
        let frames = run(&src, "random_walk", 37).unwrap();
        assert_eq!(frames[0].len(), 37);
        assert!(src.descriptor().downsamples);
    }

    #[test]
    fn query_returns_the_same_data_for_the_same_seed() {
        let a = run(&TestData::new(), "random_walk", 20).unwrap();
        let b = run(&TestData::new(), "random_walk", 20).unwrap();
        assert_eq!(a, b, "A test that compares a picture depends on this.");
    }

    #[test]
    fn query_returns_different_data_for_a_different_seed() {
        let a = run(&TestData::new().with_seed(1), "random_walk", 20).unwrap();
        let b = run(&TestData::new().with_seed(2), "random_walk", 20).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn random_walk_stays_between_zero_and_one_hundred() {
        let frames = run(&TestData::new(), "random_walk", 500).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        for v in numeric[0].values.as_f64().unwrap().iter().flatten() {
            assert!(
                (0.0..=100.0).contains(v),
                "The value is outside the range. {v}"
            );
        }
    }

    #[test]
    fn query_returns_the_same_value_for_one_moment_at_any_resolution() {
        let src = TestData::new();
        for expr in ["random_walk", "sine", "ramp", "gappy"] {
            let coarse = run(&src, expr, 20).unwrap();
            let fine = run(&src, expr, 40).unwrap();
            let (ct, cv) = coarse[0].time_series().unwrap();
            let (ft, fv) = fine[0].time_series().unwrap();
            let (cv, fv) = (
                cv[0].values.as_f64().unwrap(),
                fv[0].values.as_f64().unwrap(),
            );

            let mut compared = 0;
            for (i, t) in ct.iter().enumerate() {
                let Some(j) = ft.iter().position(|u| u == t) else {
                    continue;
                };
                assert_eq!(
                    cv[i], fv[j],
                    "{expr}: the value changed at time {t} when the number of points changed."
                );
                compared += 1;
            }
            assert!(compared > 1, "{expr}: the test compared no value.");
        }
    }

    #[test]
    fn sine_keeps_its_period_in_seconds() {
        let src = TestData::new();
        // The wave has a period of 30 seconds, and the window is 60 seconds
        // wide. The wave therefore crosses the middle value twice on the way
        // up. That count holds for every number of points.
        let peaks = |pts: u32| {
            let f = run(&src, "sine", pts).unwrap();
            let (_, num) = f[0].time_series().unwrap();
            let v: Vec<f64> = num[0]
                .values
                .as_f64()
                .unwrap()
                .iter()
                .flatten()
                .copied()
                .collect();
            v.windows(2).filter(|w| w[0] < 50.0 && w[1] >= 50.0).count()
        };
        assert_eq!(
            peaks(60),
            peaks(240),
            "The period must not depend on the number of points."
        );
    }

    #[test]
    fn the_temperature_of_the_cores_has_the_label_and_the_unit_of_a_core() {
        let src = TestData::new().with_series(3);
        let frames = run(&src, "temperature.cores", 50).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        assert_eq!(numeric.len(), 3, "One series for each core.");
        for (core, field) in numeric.iter().enumerate() {
            assert_eq!(field.config.unit.as_deref(), Some("celsius"));
            assert_eq!(
                field.labels.get("core").map(String::as_str),
                Some(core.to_string().as_str()),
                "The label must be core, with the number of the core."
            );
            for v in field.values.as_f64().unwrap().iter().flatten() {
                assert!(
                    (35.0..=95.0).contains(v),
                    "A temperature must stay between 35 and 95. {v}"
                );
            }
        }
    }

    #[test]
    fn the_load_of_the_cores_has_the_label_and_the_unit_of_a_core() {
        let src = TestData::new().with_series(3);
        let frames = run(&src, "cpu.cores", 50).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        assert_eq!(numeric.len(), 3, "One series for each core.");
        for (core, field) in numeric.iter().enumerate() {
            assert_eq!(field.config.unit.as_deref(), Some("percent"));
            assert_eq!(
                field.labels.get("core").map(String::as_str),
                Some(core.to_string().as_str()),
                "The label must be core, with the number of the core."
            );
            assert!(
                !field.labels.contains_key("series"),
                "The load of a core carries no label series."
            );
            for v in field.values.as_f64().unwrap().iter().flatten() {
                assert!(
                    (0.0..=100.0).contains(v),
                    "A load must stay between 0 and 100. {v}"
                );
            }
        }
    }

    #[test]
    fn the_load_of_the_cores_has_the_same_core_labels_as_the_temperature() {
        let src = TestData::new().with_series(4);
        let labels = |expr: &str| -> Vec<Option<String>> {
            let frames = run(&src, expr, 10).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            numeric
                .iter()
                .map(|f| f.labels.get("core").cloned())
                .collect()
        };
        assert_eq!(
            labels("cpu.cores"),
            labels("temperature.cores"),
            "A grid joins the two queries by the label core."
        );
    }

    /// Returns the label `core_type` of each series of a query.
    fn letters(src: &TestData, expr: &str) -> Vec<String> {
        let frames = run(src, expr, 10).unwrap();
        frames[0]
            .numeric_fields()
            .map(|field| field.labels["core_type"].clone())
            .collect()
    }

    #[test]
    fn a_core_has_no_known_type_when_the_declaration_states_none() {
        let src = TestData::new().with_series(2);
        for expr in ["cpu.cores", "temperature.cores"] {
            assert_eq!(letters(&src, expr), ["C", "C"], "{expr}");
        }
    }

    #[test]
    fn the_first_cores_are_the_efficiency_cores_of_the_option() {
        let declared = |count: i64| {
            let text = format!("kind = \"testdata\"\nseries = 3\nefficiency_cores = {count}");
            let declaration: SourceDecl = toml::from_str(&text).unwrap();
            TestData::from_declaration(&declaration).unwrap()
        };
        for expr in ["cpu.cores", "temperature.cores"] {
            assert_eq!(letters(&declared(2), expr), ["E", "E", "P"], "{expr}");
            assert_eq!(letters(&declared(0), expr), ["P", "P", "P"], "{expr}");
            assert_eq!(letters(&declared(9), expr), ["E", "E", "E"], "{expr}");
        }
    }

    #[test]
    fn the_type_of_a_core_changes_no_name_of_a_series() {
        let src = TestData::new().with_series(2).with_efficiency_cores(1);
        for expr in ["cpu.cores", "temperature.cores"] {
            let frames = run(&src, expr, 10).unwrap();
            let names: Vec<String> = frames[0]
                .numeric_fields()
                .map(Field::display_name)
                .collect();
            let want = [0, 1].map(|core| format!("{expr}{{core=\"{core}\"}}"));
            assert_eq!(names, want);
        }
    }

    #[test]
    fn a_series_that_is_no_core_has_no_type() {
        let src = TestData::new().with_efficiency_cores(1);
        for expr in ["random_walk", "cpu.user", "network.rx.interfaces"] {
            let frames = run(&src, expr, 10).unwrap();
            for field in frames[0].numeric_fields() {
                assert!(!field.labels.contains_key("core_type"), "{expr}");
            }
        }
    }

    #[test]
    fn the_load_of_a_core_is_not_the_temperature_of_that_core() {
        let src = TestData::new();
        let values = |expr: &str| -> Vec<Option<f64>> {
            let frames = run(&src, expr, 30).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            numeric[0].values.as_f64().unwrap().to_vec()
        };
        assert_ne!(values("cpu.cores"), values("temperature.cores"));
    }

    #[test]
    fn the_temperature_of_a_core_moves_slowly() {
        let src = TestData::new();
        let frames = run(&src, "temperature.cores", 60).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        let v: Vec<f64> = numeric[0]
            .values
            .as_f64()
            .unwrap()
            .iter()
            .flatten()
            .copied()
            .collect();
        let step = v
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(step < 5.0, "Two points one second apart differ by {step}.");
    }

    #[test]
    fn gappy_returns_holes_and_values() {
        let frames = run(&TestData::new(), "gappy", 100).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        let values = numeric[0].values.as_f64().unwrap();
        assert!(
            values.iter().any(Option::is_none),
            "The result must hold at least one hole."
        );
        assert!(
            values.iter().any(Option::is_some),
            "The result must hold at least one value."
        );
    }

    #[test]
    fn query_gives_each_series_a_different_name() {
        let frames = run(&TestData::new().with_series(3), "sine", 20).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        assert_eq!(numeric.len(), 3);
        let names: Vec<String> = numeric.iter().map(|f| f.display_name()).collect();
        assert_eq!(names.len(), 3);
        assert_ne!(
            names[0], names[1],
            "A legend needs a different name for each series."
        );
    }

    #[test]
    fn query_returns_times_inside_the_range_and_in_order() {
        let r = req("ramp", 50);
        let frames = block_on(TestData::new().query(r.clone())).unwrap();
        let (stamps, _) = frames[0].time_series().unwrap();
        assert!(stamps.iter().all(|t| *t >= r.from && *t <= r.to));
        assert!(
            stamps.windows(2).all(|w| w[0] < w[1]),
            "The times must rise."
        );
    }

    /// Returns a request whose fields hold the numbers that a test names.
    fn request_at(expr: &str, from: i64, to: i64, points: u32) -> QueryRequest {
        QueryRequest {
            query: Query {
                source: "t".into(),
                expr: expr.into(),
            },
            from,
            to,
            now: i64::MAX,
            step_ms: i64::MAX,
            max_data_points: points,
            reduce: None,
        }
    }

    /// Returns the times and the values of each series that one query gives
    /// for the window from `from` to `to`.
    fn answer(src: &TestData, expr: &str, from: i64, to: i64, points: u32) -> Vec<Vec<Point>> {
        let frames = block_on(src.query(request_at(expr, from, to, points))).unwrap();
        let (stamps, numeric) = frames[0].time_series().unwrap();
        numeric
            .iter()
            .map(|field| {
                let values = field.values.as_f64().unwrap();
                stamps.iter().copied().zip(values.iter().copied()).collect()
            })
            .collect()
    }

    /// One point of an answer: a time and a value that can be a hole.
    type Point = (Timestamp, Option<f64>);

    const SIGNALS: [&str; 22] = [
        "random_walk",
        "sine",
        "ramp",
        "gappy",
        "cpu.cores",
        "temperature.cores",
        "cpu.user",
        "cpu.system",
        "memory.bytes",
        "memory.cache",
        "memory.free",
        "memory.apps",
        "memory.wired",
        "memory.compressed",
        "swap.bytes",
        "swap.in",
        "swap.out",
        "memory.pressure",
        "network.rx",
        "network.tx",
        "network.rx.interfaces",
        "network.tx.interfaces",
    ];

    const MEMORY_QUERIES: [&str; 10] = [
        "memory.bytes",
        "memory.cache",
        "memory.free",
        "memory.apps",
        "memory.wired",
        "memory.compressed",
        "swap.bytes",
        "swap.in",
        "swap.out",
        "memory.pressure",
    ];

    const DAY_MS: i64 = 86_400_000;

    /// Returns the values of the only series of a query.
    fn one_series(src: &TestData, expr: &str, from: i64, to: i64, points: u32) -> Vec<f64> {
        let answer = answer(src, expr, from, to, points);
        assert_eq!(answer.len(), 1, "{expr} must hold one series.");
        answer[0]
            .iter()
            .map(|(_, v)| v.expect("A memory series holds no hole."))
            .collect()
    }

    #[test]
    fn the_three_layers_of_the_memory_add_up_to_the_total_at_each_point() {
        let src = TestData::new();
        let used = one_series(&src, "memory.bytes", 0, 30 * DAY_MS, 500);
        let cache = one_series(&src, "memory.cache", 0, 30 * DAY_MS, 500);
        let free = one_series(&src, "memory.free", 0, 30 * DAY_MS, 500);
        for i in 0..used.len() {
            assert_eq!(
                used[i] + cache[i] + free[i],
                MEMORY_TOTAL as f64,
                "The layers must add up to the total at point {i}."
            );
            assert!(used[i] > 0.0 && cache[i] > 0.0, "Each layer needs a size.");
            assert!(free[i] > 0.0, "The free memory must hold some bytes.");
        }
    }

    #[test]
    fn the_three_parts_of_the_memory_in_use_add_up_to_the_memory_in_use_at_each_point() {
        let src = TestData::new();
        let used = one_series(&src, "memory.bytes", 0, 30 * DAY_MS, 500);
        let apps = one_series(&src, "memory.apps", 0, 30 * DAY_MS, 500);
        let wired = one_series(&src, "memory.wired", 0, 30 * DAY_MS, 500);
        let compressed = one_series(&src, "memory.compressed", 0, 30 * DAY_MS, 500);
        for i in 0..used.len() {
            assert_eq!(
                apps[i] + wired[i] + compressed[i],
                used[i],
                "The parts must add up to the memory in use at point {i}."
            );
            assert!(
                apps[i] > 0.0 && wired[i] > 0.0 && compressed[i] > 0.0,
                "Each part needs a size at point {i}."
            );
        }
    }

    #[test]
    fn the_three_parts_move_on_their_own_and_differ_from_the_other_signals() {
        let src = TestData::new();
        let names = [
            "memory.apps",
            "memory.wired",
            "memory.compressed",
            "memory.bytes",
            "memory.cache",
        ];
        let series: Vec<Vec<f64>> = names
            .iter()
            .map(|name| one_series(&src, name, 0, DAY_MS, 200))
            .collect();
        for (i, a) in series.iter().enumerate() {
            for (j, b) in series.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{} and {} must differ.", names[i], names[j]);
            }
        }
        // The share of the programs in the memory in use must change with
        // time. The bands of a stacked chart then keep no fixed ratio.
        let shares: Vec<f64> = series[0]
            .iter()
            .zip(&series[3])
            .map(|(apps, used)| apps / used)
            .collect();
        let low = shares.iter().copied().fold(f64::MAX, f64::min);
        let high = shares.iter().copied().fold(0.0, f64::max);
        assert!(high - low > 0.05, "The share of the programs is fixed.");
        // The two shares must not follow one motion. The test undoes the range
        // of each share and compares what is left.
        let gap = series[0]
            .iter()
            .zip(&series[2])
            .zip(&series[3])
            .map(|((apps, compressed), used)| {
                let from_apps = (apps / used - 0.45) / 0.20;
                let from_compressed = (compressed / used - 0.03) / 0.12;
                (from_apps - from_compressed).abs()
            })
            .fold(0.0, f64::max);
        assert!(gap > 0.05, "The two shares follow one motion. {gap}");
    }

    #[test]
    fn each_query_of_the_memory_states_its_unit_and_its_limits() {
        let src = TestData::new();
        let expect = [
            ("memory.bytes", "bytes", Some(MEMORY_TOTAL as f64)),
            ("memory.cache", "bytes", Some(MEMORY_TOTAL as f64)),
            ("memory.free", "bytes", Some(MEMORY_TOTAL as f64)),
            ("memory.apps", "bytes", Some(MEMORY_TOTAL as f64)),
            ("memory.wired", "bytes", Some(MEMORY_TOTAL as f64)),
            ("memory.compressed", "bytes", Some(MEMORY_TOTAL as f64)),
            ("swap.bytes", "bytes", Some(SWAP_TOTAL as f64)),
            ("swap.in", "bytes/s", None),
            ("swap.out", "bytes/s", None),
            ("memory.pressure", "percent", Some(100.0)),
        ];
        for (expr, unit, max) in expect {
            let frames = run(&src, expr, 10).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            assert_eq!(numeric[0].config.unit.as_deref(), Some(unit), "{expr}");
            assert_eq!(numeric[0].config.min, Some(0.0), "{expr}");
            assert_eq!(numeric[0].config.max, max, "{expr}");
        }
    }

    #[test]
    fn the_series_of_the_memory_stay_inside_their_limits_for_a_long_window() {
        let src = TestData::new();
        let windows = [
            (0, 365 * DAY_MS),
            (-365 * DAY_MS, 0),
            (i64::MIN / 2, i64::MAX / 2),
        ];
        for (from, to) in windows {
            for expr in MEMORY_QUERIES {
                let (_, _, _, max) = Shape::parse(expr).unwrap().column();
                for v in one_series(&src, expr, from, to, 2_000) {
                    assert!(v >= 0.0, "{expr} fell below 0. {v}");
                    if let Some(max) = max {
                        assert!(v <= max, "{expr} rose above its limit. {v}");
                    }
                    assert!(v.is_finite(), "{expr} gave a number that is not finite.");
                }
            }
        }
    }

    #[test]
    fn a_count_of_bytes_holds_whole_bytes() {
        let src = TestData::new();
        for expr in [
            "memory.bytes",
            "memory.cache",
            "memory.free",
            "memory.apps",
            "memory.wired",
            "memory.compressed",
            "swap.bytes",
        ] {
            for v in one_series(&src, expr, 0, DAY_MS, 500) {
                assert_eq!(v, v.round(), "{expr} gave a part of a byte. {v}");
            }
        }
    }

    #[test]
    fn the_pressure_stays_under_its_own_largest_value_and_moves() {
        let values = one_series(&TestData::new(), "memory.pressure", 0, DAY_MS, 1_000);
        let top = values.iter().copied().fold(0.0, f64::max);
        assert!(top <= PRESSURE_MAX, "The pressure rose to {top}.");
        assert!(top > 1.0, "A panel needs a pressure to draw. {top}");
        assert!(
            values.contains(&0.0),
            "The pressure must rest at 0 at times."
        );
    }

    #[test]
    fn the_swap_traffic_has_two_different_series_that_a_panel_can_draw() {
        let src = TestData::new();
        let rx = one_series(&src, "swap.in", 0, DAY_MS, 1_000);
        let tx = one_series(&src, "swap.out", 0, DAY_MS, 1_000);
        assert_ne!(rx, tx, "The two directions must differ.");
        for series in [&rx, &tx] {
            let top = series.iter().copied().fold(0.0, f64::max);
            assert!(top > 1_048_576.0, "A panel needs a rate to draw. {top}");
            assert!(top <= SWAP_RATE_MAX, "The rate rose to {top}.");
        }
    }

    #[test]
    fn the_swap_in_use_is_not_the_memory_in_use() {
        let src = TestData::new();
        assert_ne!(
            one_series(&src, "swap.bytes", 0, DAY_MS, 100),
            one_series(&src, "memory.bytes", 0, DAY_MS, 100)
        );
        assert_ne!(
            one_series(&src, "memory.cache", 0, DAY_MS, 100),
            one_series(&src, "memory.bytes", 0, DAY_MS, 100)
        );
    }

    #[test]
    fn a_query_of_the_memory_holds_one_series_with_no_label_whatever_the_option_says() {
        let src = TestData::new().with_series(3);
        for expr in MEMORY_QUERIES {
            let frames = run(&src, expr, 10).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            assert_eq!(numeric.len(), 1, "{expr}");
            assert!(numeric[0].labels.is_empty(), "{expr}");
        }
    }

    #[test]
    fn the_memory_in_use_moves_slowly() {
        let values = one_series(&TestData::new(), "memory.bytes", 0, 60_000, 61);
        let step = values
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(
            step < 0.05 * MEMORY_TOTAL as f64,
            "Two points one second apart differ by {step}."
        );
    }

    /// The queries of the network, in the order of the sum and of the
    /// interfaces.
    const NETWORK_QUERIES: [(&str, &str); 2] = [
        ("network.rx", "network.rx.interfaces"),
        ("network.tx", "network.tx.interfaces"),
    ];

    #[test]
    fn the_queries_of_the_interfaces_hold_three_made_up_interfaces_with_the_label_interface() {
        for (_, each) in NETWORK_QUERIES {
            let frames = run(&TestData::new(), each, 10).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            let names: Vec<&str> = numeric.iter().map(|field| field.name.as_str()).collect();
            assert_eq!(names, vec!["eth0", "tun0", "wlan0"], "{each}");
            for field in numeric {
                assert_eq!(field.labels.get("interface"), Some(&field.name), "{each}");
                assert_eq!(field.labels.len(), 1, "{each}");
                assert_eq!(field.config.display_name.as_ref(), Some(&field.name));
                assert_eq!(field.config.unit.as_deref(), Some("bytes/s"));
                assert_eq!(field.config.min, Some(0.0));
                assert_eq!(field.config.max, None, "A rate has no fixed limit.");
            }
        }
    }

    #[test]
    fn the_sum_of_the_interfaces_is_the_query_of_the_sum_at_each_point() {
        let src = TestData::new();
        for (sum, each) in NETWORK_QUERIES {
            let total = one_series(&src, sum, 0, DAY_MS, 300);
            let parts = answer(&src, each, 0, DAY_MS, 300);
            assert_eq!(parts.len(), 3, "{each}");
            for (index, value) in total.iter().enumerate() {
                let added: f64 = parts
                    .iter()
                    .map(|part| part[index].1.expect("A rate holds no hole."))
                    .sum();
                assert_eq!(*value, added, "{sum} at the point {index}");
            }
        }
    }

    #[test]
    fn each_interface_moves_on_its_own_and_sends_less_than_it_receives() {
        let src = TestData::new();
        let received = answer(&src, "network.rx.interfaces", 0, DAY_MS, 300);
        let sent = answer(&src, "network.tx.interfaces", 0, DAY_MS, 300);
        for (index, series) in received.iter().enumerate() {
            let values: Vec<f64> = series.iter().map(|(_, v)| v.unwrap()).collect();
            assert!(values.iter().all(|v| *v >= 0.0 && v.fract() == 0.0));
            assert!(
                values.iter().any(|v| *v != values[0]),
                "The interface {index} must move."
            );
            let received_sum: f64 = values.iter().sum();
            let sent_sum: f64 = sent[index].iter().map(|(_, v)| v.unwrap()).sum();
            assert!(sent_sum < received_sum, "The interface {index}.");
        }
        assert_ne!(received[0], received[1]);
        assert_ne!(received[1], received[2]);
    }

    #[test]
    fn a_query_of_the_network_holds_the_same_series_whatever_the_option_says() {
        let one = TestData::new();
        let three = TestData::new().with_series(3);
        for (sum, each) in NETWORK_QUERIES {
            assert_eq!(run(&one, sum, 10).unwrap(), run(&three, sum, 10).unwrap());
            assert_eq!(run(&one, each, 10).unwrap(), run(&three, each, 10).unwrap());
            let frames = run(&three, sum, 10).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            assert_eq!(numeric.len(), 1, "{sum}");
            assert!(numeric[0].labels.is_empty(), "{sum}");
        }
    }

    #[test]
    fn the_error_for_an_unknown_query_lists_the_queries_of_the_network() {
        let err = run(&TestData::new(), "nonsense", 10)
            .unwrap_err()
            .to_string();
        for (sum, each) in NETWORK_QUERIES {
            assert!(err.contains(sum), "The message must list {sum}. {err}");
            assert!(err.contains(each), "The message must list {each}. {err}");
        }
    }

    #[test]
    fn the_error_for_an_unknown_query_lists_the_queries_of_the_memory() {
        let err = run(&TestData::new(), "nonsense", 10)
            .unwrap_err()
            .to_string();
        for expr in MEMORY_QUERIES {
            assert!(err.contains(expr), "The message must list {expr}. {err}");
        }
    }

    #[test]
    fn each_time_of_an_answer_is_the_first_moment_of_a_step_of_the_grid() {
        let src = TestData::new().with_series(2);
        let grid = TimeGrid::exact(60_000, 50).unwrap();
        // The windows move by one step, by a part of a step, and by a step and
        // a part of a step.
        for (k, shift) in [1_200, 444, 1_644].into_iter().enumerate() {
            for window in 0..100 {
                let from = 1_700_000_000_000 + window * shift + k as i64;
                let answer = answer(&src, "sine", from, from + 60_000, 50);
                assert_eq!(answer[0].len(), 50, "The caller gets 50 points.");
                for (at, _) in &answer[0] {
                    assert_eq!(
                        grid.start_of_step(grid.step_of(*at)),
                        *at,
                        "The time {at} is not the first moment of a step."
                    );
                    assert!(*at >= from && *at <= from + 60_000, "{at} {from}");
                }
                assert!(answer[0].windows(2).all(|w| w[0].0 < w[1].0));
            }
        }
    }

    #[test]
    fn a_time_that_two_answers_share_holds_the_same_value_in_both() {
        let src = TestData::new().with_series(2);
        for expr in SIGNALS {
            for shift in [1_200, 444] {
                let mut compared = 0;
                for window in 0..100 {
                    let from = 1_700_000_000_000 + window * shift;
                    let older = answer(&src, expr, from, from + 60_000, 50);
                    let newer = answer(&src, expr, from + shift, from + shift + 60_000, 50);
                    for (a, b) in older.iter().zip(&newer) {
                        for point in a {
                            if let Some(other) = b.iter().find(|p| p.0 == point.0) {
                                assert_eq!(point, other, "{expr}: the value changed.");
                                compared += 1;
                            }
                        }
                    }
                }
                assert!(compared > 4_000, "{expr}: the test compared {compared}.");
            }
        }
    }

    #[test]
    fn a_value_does_not_depend_on_its_position_in_the_answer() {
        let src = TestData::new();
        for expr in SIGNALS {
            let wide = answer(&src, expr, 1_700_000_000_000, 1_700_000_060_000, 50);
            // The same window shifted by 25 steps puts each shared time at
            // another position.
            let shifted = answer(&src, expr, 1_700_000_030_000, 1_700_000_090_000, 50);
            let mut compared = 0;
            for (position, point) in wide[0].iter().enumerate() {
                if let Some(other) = shifted[0].iter().position(|p| p.0 == point.0) {
                    assert_ne!(position, other, "The test needs another position.");
                    assert_eq!(point.1, shifted[0][other].1, "{expr} at {}", point.0);
                    compared += 1;
                }
            }
            assert!(compared > 10, "{expr}: the test compared {compared}.");
        }
    }

    #[test]
    fn ramp_rises_from_0_to_100_in_each_period_of_60_seconds() {
        let src = TestData::new();
        // The window of 60 seconds ends on a border of a period. The last
        // point stands on that border, and the 59 points before it rise.
        let first = answer(&src, "ramp", 120_000, 180_000, 60);
        let values: Vec<f64> = first[0].iter().map(|p| p.1.unwrap()).collect();
        assert!(values[..59].windows(2).all(|w| w[0] < w[1]), "{values:?}");
        assert!(values[58] > 95.0 && values[58] < 100.0, "{values:?}");
        assert_eq!(values[59], 0.0, "A period starts at 0.");
    }

    #[test]
    fn timestamps_does_not_panic_for_the_widest_range() {
        let stamps = TestData::timestamps(&request_at("ramp", i64::MIN, i64::MAX, 1_000));
        assert_eq!(stamps.len(), 1_000);
        assert_eq!(stamps[0], i64::MIN);
        assert!(
            stamps.windows(2).all(|w| w[0] < w[1]),
            "The times must rise."
        );
        assert!(stamps[999] < i64::MAX);
    }

    #[test]
    fn timestamps_does_not_panic_for_a_range_at_one_limit_of_the_number() {
        let at_top = TestData::timestamps(&request_at("ramp", i64::MAX - 10, i64::MAX, 7));
        assert!(at_top.iter().all(|t| *t >= i64::MAX - 10));
        let at_bottom = TestData::timestamps(&request_at("ramp", i64::MIN, i64::MIN + 10, 7));
        assert!(at_bottom.iter().all(|t| *t <= i64::MIN + 10));
    }

    #[test]
    fn timestamps_does_not_panic_for_a_range_in_the_wrong_order() {
        let stamps = TestData::timestamps(&request_at("ramp", i64::MAX, i64::MIN, 5));
        assert_eq!(stamps.len(), 5);
        assert!(stamps.iter().all(|t| *t == i64::MAX));
    }

    #[test]
    fn timestamps_returns_no_more_than_the_largest_number_of_points() {
        let stamps = TestData::timestamps(&request_at("ramp", i64::MIN, i64::MAX, u32::MAX));
        assert_eq!(stamps.len(), MAX_POINTS);
    }

    #[test]
    fn query_does_not_panic_for_a_range_at_the_limits_of_the_number() {
        for expr in ["random_walk", "sine", "ramp", "gappy", PROCESSES] {
            for (from, to) in [
                (i64::MIN, i64::MAX),
                (i64::MAX, i64::MIN),
                (i64::MIN, i64::MIN),
                (i64::MAX, i64::MAX),
            ] {
                let frames = block_on(TestData::new().query(request_at(expr, from, to, 50)))
                    .expect("The query must answer.");
                assert_eq!(frames.len(), 1);
            }
        }
    }

    #[test]
    fn a_ramp_over_the_widest_range_stays_between_0_and_100() {
        let frames =
            block_on(TestData::new().query(request_at("ramp", i64::MIN, i64::MAX, 50))).unwrap();
        let field = frames[0].numeric_fields().next().expect("A column.");
        let (low, high) = field.numeric_bounds().expect("The column holds numbers.");
        assert!(low >= 0.0 && high <= 100.0, "The bounds are {low} {high}.");
    }

    #[test]
    fn query_returns_an_error_for_an_unknown_signal() {
        let err = run(&TestData::new(), "nonsense", 10)
            .unwrap_err()
            .to_string();
        assert!(err.contains("nonsense"), "The message is wrong. {err}");
        assert!(
            err.contains("random_walk"),
            "The message must list the correct names. {err}"
        );
        assert!(
            err.contains("processes"),
            "The message must list the query of the processes. {err}"
        );
        assert!(
            err.contains("cpu.cores"),
            "The message must list the query of the cores. {err}"
        );
        assert!(
            err.contains("cpu.user") && err.contains("cpu.system"),
            "The message must list the two shares of the processor. {err}"
        );
    }

    #[test]
    fn the_share_of_user_code_and_the_share_of_system_code_add_to_no_more_than_92() {
        let src = TestData::new();
        let from = 1_764_500_000_000;
        let user = answer(&src, "cpu.user", from, from + 600_000, 600);
        let system = answer(&src, "cpu.system", from, from + 600_000, 600);
        assert_eq!((user.len(), system.len()), (1, 1), "One series each.");
        let (mut low_user, mut high_user) = (f64::MAX, f64::MIN);
        let (mut low_system, mut high_system) = (f64::MAX, f64::MIN);
        for ((at, user), (system_at, system)) in user[0].iter().zip(&system[0]) {
            assert_eq!(at, system_at, "The two shares hold the same moments.");
            let (user, system) = (user.unwrap(), system.unwrap());
            assert!((5.0..=65.0).contains(&user), "{user}");
            assert!((2.0..=27.0).contains(&system), "{system}");
            assert!(user + system <= 92.0, "The sum stays inside 0 to 100.");
            (low_user, high_user) = (low_user.min(user), high_user.max(user));
            (low_system, high_system) = (low_system.min(system), high_system.max(system));
        }
        assert!(
            high_user - low_user > 20.0,
            "The share of user code moves. {low_user} to {high_user}"
        );
        assert!(
            high_system - low_system > 8.0,
            "The share of system code moves. {low_system} to {high_system}"
        );
    }

    #[test]
    fn the_shares_of_the_processor_carry_the_unit_percent_and_the_range_0_to_100() {
        let src = TestData::new().with_series(2);
        for expr in ["cpu.user", "cpu.system"] {
            let frames = run(&src, expr, 50).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            assert_eq!(numeric.len(), 2, "One series for each count of series.");
            for (series, field) in numeric.iter().enumerate() {
                assert_eq!(field.name, expr);
                assert_eq!(field.config.unit.as_deref(), Some("percent"));
                assert_eq!(
                    (field.config.min, field.config.max),
                    (Some(0.0), Some(100.0))
                );
                assert_eq!(
                    field.labels.get("series").map(String::as_str),
                    Some(series.to_string().as_str())
                );
            }
        }
    }

    #[test]
    fn the_share_of_system_code_does_not_follow_the_share_of_user_code() {
        let src = TestData::new();
        let from = 1_764_500_000_000;
        let user = answer(&src, "cpu.user", from, from + 300_000, 300);
        let system = answer(&src, "cpu.system", from, from + 300_000, 300);
        // Each share as a part of its own range, from 0 to 1.
        let apart = user[0]
            .iter()
            .zip(&system[0])
            .map(|((_, u), (_, s))| ((u.unwrap() - 5.0) / 60.0 - (s.unwrap() - 2.0) / 25.0).abs())
            .fold(0.0, f64::max);
        assert!(apart > 0.2, "The two shares take two shapes. {apart}");
    }

    /// Returns the list of invented processes for a window that ends at `at`.
    fn processes_at(src: &TestData, at: Timestamp) -> Frame {
        processes_for(src, at, at)
    }

    /// Returns the list of invented processes for a window that ends at `at`,
    /// asked at the present moment `now`.
    fn processes_for(src: &TestData, at: Timestamp, now: Timestamp) -> Frame {
        let request = QueryRequest::new(
            Query {
                source: "t".into(),
                expr: "processes".into(),
            },
            &TimeRange {
                from: RelativeTime::Absolute(at - 60_000),
                to: RelativeTime::Absolute(at),
            },
            now,
            10,
        );
        let mut frames = block_on(src.query(request)).expect("The query must answer.");
        assert_eq!(frames.len(), 1, "The list of processes is one frame.");
        frames.remove(0)
    }

    /// Returns the names of the processes, from the largest share of the
    /// processor to the smallest.
    fn busiest_first(frame: &Frame) -> Vec<String> {
        let Values::Str(names) = &frame.fields[1].values else {
            panic!("The second column must hold the names.");
        };
        let cpu = frame.fields[3].values.as_f64().expect("cpu holds numbers.");
        let mut rows: Vec<(f64, String)> = cpu
            .iter()
            .zip(names)
            .map(|(c, n)| (c.unwrap_or(0.0), n.clone().unwrap_or_default()))
            .collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        rows.into_iter().map(|(_, n)| n).collect()
    }

    /// The list has the shape of the list of the sysinfo data source. A
    /// dashboard can then read either data source, and the scene of the program
    /// reads this one.
    #[test]
    fn processes_returns_the_columns_of_the_sysinfo_list() {
        let frame = processes_at(&TestData::new(), 1_000_000);
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["pid", "name", "user", "cpu", "lazy", "cputime", "MemB"]
        );
        assert_eq!(frame.len(), PROCESS_TABLE.len());
        assert!(frame.fields.iter().all(|f| f.len() == frame.len()));
        assert!(frame.time_field().is_none(), "A row describes a process.");
        assert_eq!(frame.fields[3].config.unit.as_deref(), Some("percent"));
        assert_eq!(frame.fields[4].config.unit.as_deref(), Some("percent"));
        assert_eq!(frame.fields[4].config.lift_by.as_deref(), Some("cpu"));
        assert_eq!(frame.fields[6].config.unit.as_deref(), Some("bytes"));
        assert_eq!(
            frame.fields[6].config.short,
            Some(true),
            "The column MemB takes the short form, so a panel writes `855Mi`."
        );
        let widths: Vec<Option<u16>> = frame.fields.iter().map(|f| f.config.width).collect();
        assert_eq!(
            widths,
            vec![Some(6), None, None, Some(4), Some(5), Some(9), Some(5)]
        );
        assert!(frame.fields[0].config.identifier);
        let pids = frame.fields[0]
            .values
            .as_f64()
            .expect("The number of a process is a number.");
        let pids: Vec<f64> = pids.iter().map(|p| p.unwrap()).collect();
        assert!(
            pids.windows(2).all(|pair| pair[0] < pair[1]),
            "The rows come in the order of the number of each process. {pids:?}"
        );
    }

    /// The column `cputime` has the unit and the width of the sysinfo list.
    #[test]
    fn processes_gives_each_row_a_cpu_time_in_seconds_that_grows_with_the_day() {
        // The moment holds 123 ms more than a whole second. The CPU time of
        // each process then holds a part of a second before the drop.
        let at = |ms: i64| processes_at(&TestData::new(), 1_000_123 + ms);
        let seconds = |frame: &Frame| -> Vec<f64> {
            let Values::F64(values) = &frame.fields[5].values else {
                panic!("The column cputime must hold numbers.");
            };
            values.iter().map(|v| v.expect("A number.")).collect()
        };
        let early = seconds(&at(0));
        let late = seconds(&at(3_600_000));
        assert_ne!(early, late, "The CPU time must grow while the time passes.");
        let column = &at(0).fields[5];
        assert_eq!(column.name, "cputime");
        assert_eq!(column.config.unit.as_deref(), Some("duration"));
        assert_eq!(column.config.width, Some(CPU_TIME_WIDTH));
        assert!(
            early.iter().chain(&late).all(|s| s.fract() == 0.0),
            "Each value is a whole number of seconds. {early:?}"
        );
        assert!(
            early.iter().any(|s| *s >= 1_000.0 * 3_600.0),
            "One invented process runs for more than 1000 hours. {early:?}"
        );
        assert!(
            early.iter().any(|s| *s < 1_000.0 * 3_600.0),
            "The other processes run for less. {early:?}"
        );
        assert_eq!(
            early[0],
            ((41_000 + (1_000_123 % CPU_TIME_DAY_MS) as u64 / 100) / 1_000) as f64,
            "The first process takes 2 percent of a core, so each ms adds 0.01 ms."
        );
    }

    /// The names are invented. A picture of the scene therefore shows no name
    /// of a person or of a machine.
    #[test]
    fn processes_gives_each_row_a_user_from_its_fixed_list() {
        let frame = processes_at(&TestData::new(), 1_000_000);
        let user = &frame.fields[2];
        assert_eq!(user.name, "user");
        assert!(!user.config.identifier, "A name is not an identifier.");
        assert!(!user.is_numeric(), "A name is not a series.");
        assert_eq!(
            user.config.width, None,
            "The column user shares the free room."
        );
        assert_eq!(user.config.flex, Some(1));
        assert_eq!(frame.fields[1].config.flex, Some(3));
        assert_eq!(frame.fields[1].config.width, None);
        let Values::Str(values) = &user.values else {
            panic!("The column user must hold text. {user:?}");
        };
        let fixed = ["root", "daemon", "build", "web", "guest"];
        assert_eq!(values.len(), PROCESS_TABLE.len());
        for (value, row) in values.iter().zip(PROCESS_TABLE.iter()) {
            let name = value.as_deref().expect("Each row holds a user.");
            assert_eq!(name, row.1, "The user comes from the table.");
            assert!(fixed.contains(&name), "{name} is not in the fixed list.");
            assert!(name.chars().count() <= 8, "{name} must fit the 8 cells.");
        }
        let distinct: std::collections::BTreeSet<_> = values.iter().flatten().collect();
        assert!(
            distinct.len() >= 3,
            "A picture needs more than one user. {distinct:?}"
        );
    }

    #[test]
    fn processes_returns_the_same_list_for_the_same_moment() {
        let a = processes_at(&TestData::new(), 1_000_000);
        let b = processes_at(&TestData::new(), 1_000_000);
        assert_eq!(a, b, "A test that compares a picture depends on this.");
    }

    /// The list describes the end of the window, and not the moment of the
    /// question. A person who moves the window one hour back then reads the
    /// list of that moment, as every other query of this data source does.
    #[test]
    fn processes_describes_the_end_of_the_window() {
        let src = TestData::new();
        let asked_then = processes_for(&src, 1_000_000, 1_000_000);
        let asked_later = processes_for(&src, 1_000_000, 1_000_000 + 3_600_000);
        assert_eq!(
            asked_then, asked_later,
            "The present moment must change nothing."
        );
        assert_ne!(
            asked_then,
            processes_at(&src, 1_000_000 + 3_600_000),
            "Another end of the window must give another list."
        );
    }

    #[test]
    fn each_process_stays_inside_its_own_range() {
        for at in (0..50).map(|i| i * 7_000) {
            let frame = processes_at(&TestData::new(), at);
            let cpu = frame.fields[3].values.as_f64().unwrap();
            let memory = frame.fields[6].values.as_f64().unwrap();
            for (index, (_, _, peak, megabytes, _, _)) in PROCESS_TABLE.iter().enumerate() {
                let share = cpu[index].unwrap();
                assert!((0.0..=*peak).contains(&share), "{share} {peak}");
                let bytes = memory[index].unwrap();
                assert!(
                    (0.8 * megabytes * 1e6..=1.2 * megabytes * 1e6).contains(&bytes),
                    "{bytes} {megabytes}"
                );
            }
        }
    }

    /// The share over the life is the CPU time over the age, in percent.
    #[test]
    fn processes_gives_each_row_its_share_over_the_life() {
        let frame = processes_at(&TestData::new(), 1_000_123);
        let Values::F64(lazy) = &frame.fields[4].values else {
            panic!("The column lazy must hold numbers.");
        };
        // The process init used 41 s at the start of the day, and it adds
        // 0.01 ms for each ms of the day. Its age is 30 days and the day.
        let used = (41_000 + 1_000_123 / 100) as f64;
        let lived = 2_592_000_000.0 + 1_000_123.0;
        assert_eq!(lazy[0], Some(used / lived * 100.0));
        assert!(
            lazy.iter()
                .all(|v| v.is_some_and(|share| (0.0..=200.0).contains(&share))),
            "{lazy:?}"
        );
    }

    /// Returns the names of the processes in the lazy order, with the lift of
    /// btop, and in the plain order of the column `lazy`.
    fn lazy_orders(frame: &Frame) -> (Vec<String>, Vec<String>) {
        let Values::Str(names) = &frame.fields[1].values else {
            panic!("The second column must hold the names.");
        };
        let cpu = frame.fields[3].values.as_f64().unwrap();
        let lazy = frame.fields[4].values.as_f64().unwrap();
        let mut rows: Vec<(f64, f64, String)> = (0..frame.len())
            .map(|i| (lazy[i].unwrap(), cpu[i].unwrap(), names[i].clone().unwrap()))
            .collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        let plain: Vec<String> = rows.iter().map(|row| row.2.clone()).collect();
        thunderbox_core::Lift::default().apply(&mut rows, |row| Some(row.1));
        (rows.into_iter().map(|row| row.2).collect(), plain)
    }

    /// A scene of the built-in processes panel must show the lift at some
    /// moments, and the plain lazy order at other moments.
    #[test]
    fn the_lift_moves_a_row_at_some_moments_of_one_minute() {
        let src = TestData::new();
        let moved = (0..60)
            .map(|second| lazy_orders(&processes_at(&src, 1_000_000 + second * 1_000)))
            .filter(|(lifted, plain)| lifted != plain)
            .count();
        assert!(
            (1..60).contains(&moved),
            "The lift must move a row at some seconds and not at all. {moved}"
        );
    }

    /// The scene of the program records about seventeen seconds. A list whose
    /// order never changed would show a reader no movement at all.
    #[test]
    fn the_busiest_process_changes_over_one_minute() {
        let src = TestData::new();
        let leaders: std::collections::BTreeSet<String> = (0..60)
            .map(|second| busiest_first(&processes_at(&src, 1_000_000 + second * 1_000))[1].clone())
            .collect();
        assert!(
            leaders.len() > 1,
            "The second row of a top panel must change in one minute. {leaders:?}"
        );
    }

    #[test]
    fn from_declaration_reads_the_seed_and_the_number_of_series() {
        let declaration: SourceDecl =
            toml::from_str("kind = \"testdata\"\nseed = 7\nseries = 3").unwrap();
        let source = TestData::from_declaration(&declaration).unwrap();
        let frames = block_on(source.query(req("sine", 10))).unwrap();
        assert_eq!(frames[0].numeric_fields().count(), 3);
        assert_eq!(source.seed, 7);
    }

    #[test]
    fn from_declaration_returns_an_error_for_an_option_that_it_does_not_know() {
        let declaration: SourceDecl =
            toml::from_str("kind = \"testdata\"\nseries = 3\nsereis = 2").unwrap();
        let error = TestData::from_declaration(&declaration)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("sereis"),
            "The message must name the option. {error}"
        );
    }

    #[test]
    fn from_declaration_returns_an_error_for_a_value_that_is_not_a_number() {
        let declaration: SourceDecl = toml::from_str("kind = \"testdata\"\nseed = \"x\"").unwrap();
        assert!(TestData::from_declaration(&declaration).is_err());
    }

    #[test]
    fn from_declaration_returns_an_error_for_a_count_of_series_above_the_limit() {
        let read = |series: i64| {
            let text = format!("kind = \"testdata\"\nseries = {series}");
            TestData::from_declaration(&toml::from_str(&text).unwrap())
        };
        assert_eq!(read(1_000).unwrap().series, 1_000);
        for series in [1_001, i64::MAX] {
            let error = read(series).map(|source| source.series).unwrap_err();
            assert_eq!(
                error.to_string(),
                "The dashboard is not correct. the series of a testdata source must be 1000 or less"
            );
        }
    }

    #[test]
    fn with_series_lowers_a_count_above_the_limit() {
        assert_eq!(TestData::new().with_series(usize::MAX).series, 1_000);
    }

    #[test]
    fn with_series_raises_a_count_of_zero_to_one() {
        let frames = run(&TestData::new().with_series(0), "sine", 10).unwrap();
        assert_eq!(frames[0].numeric_fields().count(), 1);
    }

    /// Runs a future to completion. This function lets the tests of this crate
    /// run without a dependency on an async runtime.
    ///
    /// The loop polls without a pause and without a limit. The waker that it
    /// builds wakes nothing.
    ///
    /// A future that returns `Poll::Pending` even once therefore turns this
    /// loop into a spin that never ends. The report of the test then names a
    /// timeout. Use an async runtime for a future that awaits.
    ///
    /// `crates/thunderbox-source/src/lib.rs` and
    /// `crates/thunderbox-source-sysinfo/src/lib.rs` each hold a copy of this
    /// function.
    ///
    /// # Safety
    ///
    /// The vtable of the waker holds no state, and the pointer of the waker is
    /// null. No function of that vtable reads the pointer, so no code ever
    /// dereferences it. `Pin::new_unchecked` is sound because `fut` stays on
    /// this stack frame, and this function never moves it after the pin.
    fn block_on<F: std::future::Future>(mut fut: F) -> F::Output {
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
        fn vt() -> &'static RawWakerVTable {
            &RawWakerVTable::new(
                |_| RawWaker::new(std::ptr::null(), vt()),
                |_| {},
                |_| {},
                |_| {},
            )
        }
        let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), vt())) };
        let mut cx = Context::from_waker(&waker);
        let mut fut = unsafe { std::pin::Pin::new_unchecked(&mut fut) };
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }
}
