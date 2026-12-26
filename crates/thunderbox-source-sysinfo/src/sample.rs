//! The code that reads the machine and adds samples to the store.

use std::collections::BTreeMap;

#[cfg(not(target_os = "macos"))]
use sysinfo::Networks;
use sysinfo::{MemoryRefreshKind, RefreshKind, System};
use thunderbox_core::{Error, Result, Timestamp, group};

use crate::core_types::{self, CoreType};
use crate::cpu_times::{CpuTimes, cpu_shares};
use crate::history::History;
use crate::kernel::{self, KernelNumbers, SwapCounters, swap_rate};
use crate::memory::{layers, layers_from_cache};
use crate::process::PROCESSES;
use crate::temperature::SensorReader;
use crate::vm_counts::VmCounts;

/// The name of the label that separates one core from another.
///
/// The signal `cpu.cores` returns one series for each core that the machine
/// reports. This label holds the position of that core in the list that the
/// machine returned. A person writes `{{core}}` in the `legend` field of a
/// target, and each series then takes the name of its own core.
///
/// The machine decides what that list holds. It reports one entry for each
/// stream of instructions that it can run. A machine that runs two streams on
/// one piece of hardware therefore reports two entries for that piece.
pub const CORE_LABEL: &str = "core";

/// The name of the label that holds the type of a core.
///
/// The signals `cpu.cores` and `temperature.cores` give this label to each
/// series, beside [`CORE_LABEL`]. The value is one letter: `P` for a
/// performance core, `E` for an efficiency core, and `C` for a core with no
/// known type. The value always holds one letter, so a text that a panel builds
/// from it keeps its width. ADR 0213 in `docs/contributor/adr` records the rule.
pub const CORE_TYPE_LABEL: &str = "core_type";

/// The first part of the name that the store gives to one core.
const CORE_PREFIX: &str = "cpu.core.";

/// The name of the label that separates one network interface from another.
///
/// The signals `network.rx.interfaces` and `network.tx.interfaces` return one
/// series for each interface. This label holds the name of the interface that
/// the machine reports, such as `eth0`. A panel that states
/// `group_by = "interface"` draws one interface at a time. ADR 0169 in
/// `docs/contributor/adr` records the rule.
pub const INTERFACE_LABEL: &str = "interface";

/// The first part of the name that the store gives to the bytes that one
/// interface received in each second.
const RX_PREFIX: &str = "network.rx.interface.";

/// The first part of the name that the store gives to the bytes that one
/// interface sent in each second.
const TX_PREFIX: &str = "network.tx.interface.";

/// The first part of the name that the store gives to the temperature of one
/// core.
const TEMPERATURE_PREFIX: &str = "temperature.core.";

/// The signals that this data source can draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The share of the processor in use, across every core.
    Cpu,
    /// The share of each core in use. One series for each core.
    CpuCores,
    /// The share of the processor in user code, in percent of the whole
    /// machine.
    CpuUser,
    /// The share of the processor in system code, in percent of the whole
    /// machine.
    CpuSystem,
    /// The load average of the machine for 1 minute. A value of 1 means that
    /// one task wants a core at each moment. ADR 0198 in
    /// `docs/contributor/adr` records the three signals of the load.
    Load1m,
    /// The load average of the machine for 5 minutes.
    Load5m,
    /// The load average of the machine for 15 minutes.
    Load15m,
    /// The temperature of each core. One series for each core.
    ///
    /// The store holds `f64::NAN` for a core that has no temperature. The
    /// query turns each such value into a hole.
    TemperatureCores,
    /// The share of the memory in use.
    Memory,
    /// The memory in use, in bytes.
    MemoryBytes,
    /// The memory that holds data of files and that the system can take back,
    /// in bytes.
    MemoryCache,
    /// The memory that holds nothing, in bytes.
    MemoryFree,
    /// The share of the swap area in use.
    Swap,
    /// The memory of programs, in bytes. Only macOS gives this number.
    MemoryApps,
    /// The memory that the system must keep in place, in bytes. Only macOS
    /// gives this number.
    MemoryWired,
    /// The memory that the compressor occupies, in bytes. Only macOS gives this
    /// number.
    MemoryCompressed,
    /// The swap area in use, in bytes.
    SwapBytes,
    /// The bytes in each second that the kernel moved into memory from the swap
    /// area. Only Linux gives this number.
    SwapIn,
    /// The bytes in each second that the kernel moved out of memory into the
    /// swap area. Only Linux gives this number.
    SwapOut,
    /// The share of time in which at least one task waited for memory. Only
    /// Linux gives this number.
    MemoryPressure,
    /// The bytes that the network cards received in each second.
    NetworkRx,
    /// The bytes that the network cards sent in each second.
    NetworkTx,
    /// The bytes that each network interface received in each second. One
    /// series for each interface that has carried a byte.
    NetworkRxInterfaces,
    /// The bytes that each network interface sent in each second. One series
    /// for each interface that has carried a byte.
    NetworkTxInterfaces,
}

impl Signal {
    /// Returns the name of every signal, for a message and for a variable.
    pub fn names() -> &'static [&'static str] {
        &[
            "cpu",
            "cpu.cores",
            "cpu.user",
            "cpu.system",
            "load.1m",
            "load.5m",
            "load.15m",
            "temperature.cores",
            "memory",
            "memory.bytes",
            "memory.cache",
            "memory.free",
            "memory.apps",
            "memory.wired",
            "memory.compressed",
            "swap",
            "swap.bytes",
            "swap.in",
            "swap.out",
            "memory.pressure",
            "network.rx",
            "network.tx",
            "network.rx.interfaces",
            "network.tx.interfaces",
        ]
    }

    /// Reads the name of a signal.
    ///
    /// # Errors
    ///
    /// This function returns an error when the name is not in the list above.
    pub fn parse(expr: &str) -> Result<Self> {
        match expr.trim() {
            "cpu" => Ok(Self::Cpu),
            "cpu.cores" => Ok(Self::CpuCores),
            "cpu.user" => Ok(Self::CpuUser),
            "cpu.system" => Ok(Self::CpuSystem),
            "load.1m" => Ok(Self::Load1m),
            "load.5m" => Ok(Self::Load5m),
            "load.15m" => Ok(Self::Load15m),
            "temperature.cores" => Ok(Self::TemperatureCores),
            "memory" => Ok(Self::Memory),
            "memory.bytes" => Ok(Self::MemoryBytes),
            "memory.cache" => Ok(Self::MemoryCache),
            "memory.free" => Ok(Self::MemoryFree),
            "memory.apps" => Ok(Self::MemoryApps),
            "memory.wired" => Ok(Self::MemoryWired),
            "memory.compressed" => Ok(Self::MemoryCompressed),
            "swap" => Ok(Self::Swap),
            "swap.bytes" => Ok(Self::SwapBytes),
            "swap.in" => Ok(Self::SwapIn),
            "swap.out" => Ok(Self::SwapOut),
            "memory.pressure" => Ok(Self::MemoryPressure),
            "network.rx" => Ok(Self::NetworkRx),
            "network.tx" => Ok(Self::NetworkTx),
            "network.rx.interfaces" => Ok(Self::NetworkRxInterfaces),
            "network.tx.interfaces" => Ok(Self::NetworkTxInterfaces),
            other => Err(Error::Query(format!(
                "The sysinfo data source does not hold a signal named {other:?}. \
                 It holds {}.",
                query_names().join(", ")
            ))),
        }
    }

    /// Returns the name of each series that this signal draws.
    ///
    /// The store orders its names by the text. The name `cpu.core.10` comes
    /// before `cpu.core.2` in that order. A person reads the cores in the order
    /// of their position, so this method orders them by that number.
    ///
    /// The interfaces come in the order of their names, and a run of digits
    /// counts as one number, so `eth2` comes before `eth10`. The panel that
    /// lists the groups of an interface uses the same order.
    pub fn series_names(self, history: &History) -> Vec<String> {
        match self {
            Self::CpuCores | Self::TemperatureCores => {
                let prefix = self.key();
                let mut names = history.names_with_prefix(prefix);
                names.sort_by_key(|name| core_position(name, prefix));
                names
            }
            Self::NetworkRxInterfaces | Self::NetworkTxInterfaces => {
                let mut names = history.names_with_prefix(self.key());
                names
                    .sort_by(|a, b| group::compare_names(&self.field_name(a), &self.field_name(b)));
                names
            }
            other => vec![other.key().to_string()],
        }
    }

    /// Returns the labels of one series of this signal.
    ///
    /// A label states one property that separates one series of a signal from
    /// another series of the same signal. The signals `cpu.cores`,
    /// `temperature.cores`, `network.rx.interfaces`, and
    /// `network.tx.interfaces` return more than one series, so every other
    /// signal returns an empty list.
    ///
    /// The value of the label [`CORE_LABEL`] is the position of the core in the
    /// list that the machine reported. The value of the label
    /// [`CORE_TYPE_LABEL`] is the letter of the type of the core. The value of
    /// the label [`INTERFACE_LABEL`] is the name of the interface.
    ///
    /// `types` holds the type of each core, in the order of the positions. A
    /// core outside that list has no known type. An older store file can hold
    /// such a core.
    pub fn series_labels(
        self,
        series: &str,
        types: &[Option<CoreType>],
    ) -> Vec<(&'static str, String)> {
        match self {
            Self::CpuCores | Self::TemperatureCores => {
                let position = core_position(series, self.key()) as usize;
                let core = types.get(position).copied().flatten();
                vec![
                    (CORE_LABEL, self.field_name(series)),
                    (CORE_TYPE_LABEL, core_types::letter(core).to_string()),
                ]
            }
            Self::NetworkRxInterfaces | Self::NetworkTxInterfaces => {
                vec![(INTERFACE_LABEL, self.field_name(series))]
            }
            _ => Vec::new(),
        }
    }

    /// Returns the key that the store uses for this signal.
    fn key(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::CpuCores => CORE_PREFIX,
            Self::CpuUser => "cpu.user",
            Self::CpuSystem => "cpu.system",
            Self::Load1m => "load.1m",
            Self::Load5m => "load.5m",
            Self::Load15m => "load.15m",
            Self::TemperatureCores => TEMPERATURE_PREFIX,
            Self::Memory => "memory",
            Self::MemoryBytes => "memory.bytes",
            Self::MemoryCache => "memory.cache",
            Self::MemoryFree => "memory.free",
            Self::MemoryApps => "memory.apps",
            Self::MemoryWired => "memory.wired",
            Self::MemoryCompressed => "memory.compressed",
            Self::Swap => "swap",
            Self::SwapBytes => "swap.bytes",
            Self::SwapIn => "swap.in",
            Self::SwapOut => "swap.out",
            Self::MemoryPressure => "memory.pressure",
            Self::NetworkRx => "network.rx",
            Self::NetworkTx => "network.tx",
            Self::NetworkRxInterfaces => RX_PREFIX,
            Self::NetworkTxInterfaces => TX_PREFIX,
        }
    }

    /// Returns the name of the column that this signal draws for one series.
    pub fn field_name(self, series: &str) -> String {
        match self {
            Self::CpuCores
            | Self::TemperatureCores
            | Self::NetworkRxInterfaces
            | Self::NetworkTxInterfaces => series
                .strip_prefix(self.key())
                .unwrap_or(series)
                .to_string(),
            _ => series.to_string(),
        }
    }

    /// Returns the name of the unit that a panel uses to format a value.
    ///
    /// The load average is a plain number, and no name of
    /// [`thunderbox_core::UNITS`] fits it. The three signals of the load
    /// therefore return `None`, and a panel writes a value of them as a
    /// number with no unit. ADR 0198 in `docs/contributor/adr` records the
    /// rule.
    pub fn unit(self) -> Option<&'static str> {
        match self {
            Self::Cpu
            | Self::CpuCores
            | Self::CpuUser
            | Self::CpuSystem
            | Self::Memory
            | Self::Swap
            | Self::MemoryPressure => Some("percent"),
            Self::Load1m | Self::Load5m | Self::Load15m => None,
            Self::TemperatureCores => Some("celsius"),
            Self::MemoryBytes
            | Self::MemoryCache
            | Self::MemoryFree
            | Self::MemoryApps
            | Self::MemoryWired
            | Self::MemoryCompressed
            | Self::SwapBytes => Some("bytes"),
            Self::NetworkRx
            | Self::NetworkTx
            | Self::NetworkRxInterfaces
            | Self::NetworkTxInterfaces
            | Self::SwapIn
            | Self::SwapOut => Some("bytes/s"),
        }
    }

    /// Returns the smallest value that an axis shows.
    pub fn min(self) -> Option<f64> {
        Some(0.0)
    }

    /// Returns the largest value that an axis shows, when the value does not
    /// depend on the machine.
    ///
    /// A share of use always reaches 100, and a temperature that a person
    /// reads stays below 100 degrees. A count of bytes has no fixed limit, so
    /// the panel takes its limit from the data. [`Signal::declared_max`]
    /// states the limit of a count of bytes that has a total.
    pub fn max(self) -> Option<f64> {
        match self {
            Self::Cpu
            | Self::CpuCores
            | Self::CpuUser
            | Self::CpuSystem
            | Self::TemperatureCores
            | Self::Memory
            | Self::Swap
            | Self::MemoryPressure => Some(100.0),
            _ => None,
        }
    }

    /// Returns the largest value that the answer of this signal declares.
    ///
    /// The three layers of the memory and the memory in use stay under the
    /// total memory, so each of them declares that total. The swap area in use
    /// stays under the swap total. A total of 0 means that the machine has no
    /// such memory, and the answer then declares no limit. Every other signal
    /// declares the value of [`Signal::max`].
    pub fn declared_max(self, totals: Totals) -> Option<f64> {
        let total = match self {
            Self::MemoryBytes
            | Self::MemoryCache
            | Self::MemoryFree
            | Self::MemoryApps
            | Self::MemoryWired
            | Self::MemoryCompressed => totals.memory,
            Self::SwapBytes => totals.swap,
            other => return other.max(),
        };
        (total > 0).then_some(total as f64)
    }
}

/// Returns the text of every query that this data source answers.
///
/// The list holds each signal of the store, and then the query that returns
/// the processes. That query returns one row for each process, and the store
/// holds no series of it, so [`Signal`] does not name it.
pub fn query_names() -> Vec<&'static str> {
    let mut names = Signal::names().to_vec();
    names.push(PROCESSES);
    names
}

/// Returns the position of one core, from the name of its series.
///
/// The store names a series `cpu.core.7`, and this function then returns 7.
/// The function returns `u32::MAX` when the name holds no position, so such a
/// name comes last.
fn core_position(series: &str, prefix: &str) -> u32 {
    series
        .trim_start_matches(prefix)
        .parse()
        .unwrap_or(u32::MAX)
}

/// Returns the number that the operating system gives to a core, from its name.
///
/// A machine with Linux names a core `cpu3`, and this function then returns 3.
/// The function returns `None` for a name of another form.
fn logical_number(name: &str) -> Option<u32> {
    name.strip_prefix("cpu").unwrap_or(name).parse().ok()
}

/// The totals of the memory and of the swap area, in bytes.
///
/// The answer of a query declares them as the top of an axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    /// The total memory.
    pub memory: u64,
    /// The total swap area. It is 0 on a machine that has no swap area.
    pub swap: u64,
}

/// The numbers of the memory at one moment, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemoryNumbers {
    /// The total memory.
    pub total: u64,
    /// The memory in use, by the rule of the crate `sysinfo` for this system.
    pub used: u64,
    /// The memory that holds nothing, by the rule of the same crate.
    pub free: u64,
    /// The total swap area.
    pub swap_total: u64,
    /// The swap area in use.
    pub swap_used: u64,
    /// The cache, when the system gives one. The free memory is then what the
    /// memory in use and this cache leave, and the field `free` is not read.
    pub cache: Option<u64>,
    /// The split of the memory in use, when the system gives one.
    pub split: Option<MemorySplit>,
}

/// The split of the memory in use that only macOS gives, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MemorySplit {
    /// The memory of programs.
    pub apps: u64,
    /// The memory that the system must keep in place.
    pub wired: u64,
    /// The memory that the compressor occupies.
    pub compressed: u64,
}

impl MemoryNumbers {
    /// Returns these numbers with the split of the memory in use that the
    /// text of `/proc/meminfo` gives.
    ///
    /// The memory in use stays as it was. The rule of
    /// [`crate::memory::split_of_used`] gives the three parts.
    // Only the version of `read_memory` for Linux calls this method. Its tests run on every system.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn with_meminfo(mut self, info: crate::memory::Meminfo) -> Self {
        self.split = Some(crate::memory::split_of_used(
            self.used,
            info.anon_pages,
            info.zswap,
        ));
        self
    }

    /// Returns these numbers with the memory statistics of macOS applied.
    ///
    /// The memory in use becomes the memory of programs, the wired memory, and
    /// the compressed memory. The cache becomes the cached files. The split
    /// holds the three parts of the memory in use.
    pub fn with_vm(mut self, counts: &VmCounts) -> Self {
        let bytes = counts.bytes();
        self.used = counts.used_bytes();
        self.cache = Some(bytes.cache);
        self.split = Some(MemorySplit {
            apps: bytes.apps,
            wired: bytes.wired,
            compressed: bytes.compressed,
        });
        self
    }
}

/// Adds the samples of the memory and of the swap area to the store.
///
/// The function returns the totals of these numbers. A machine with no swap
/// area gets no sample of `swap` and no sample of `swap.bytes`. A query of them
/// then returns an empty series and no error.
pub fn record_memory(history: &mut History, at: Timestamp, numbers: MemoryNumbers) -> Totals {
    let parts = match numbers.cache {
        Some(cache) => layers_from_cache(numbers.total, numbers.used, cache),
        None => layers(numbers.total, numbers.used, numbers.free),
    };
    if let Some(split) = numbers.split {
        // The parts stand inside the memory in use, one after the other, so
        // that a chart which stacks them counts no byte two times.
        let mut left = parts.used;
        for (name, bytes) in [
            ("memory.apps", split.apps),
            ("memory.wired", split.wired),
            ("memory.compressed", split.compressed),
        ] {
            let part = bytes.min(left);
            left -= part;
            history.push(name, at, part as f64);
        }
    }
    history.push("memory.bytes", at, parts.used as f64);
    history.push("memory.cache", at, parts.cache as f64);
    history.push("memory.free", at, parts.free as f64);
    if numbers.total > 0 {
        history.push(
            "memory",
            at,
            parts.used as f64 / numbers.total as f64 * 100.0,
        );
    }
    if numbers.swap_total > 0 {
        let used_swap = numbers.swap_used.min(numbers.swap_total);
        history.push("swap.bytes", at, used_swap as f64);
        history.push(
            "swap",
            at,
            used_swap as f64 / numbers.swap_total as f64 * 100.0,
        );
    }
    Totals {
        memory: numbers.total,
        swap: numbers.swap_total,
    }
}

/// Adds the shares of the processor to the store.
///
/// `last` holds the times of the sample before. The first sample adds no point,
/// because one read of the ticks gives no share. A system that gives no times
/// adds no point, and it drops the times of the sample before. A query of
/// `cpu.user` or `cpu.system` then returns an empty series and no error.
pub fn record_cpu(
    history: &mut History,
    at: Timestamp,
    now: Option<CpuTimes>,
    last: &mut Option<CpuTimes>,
) {
    if let (Some(before), Some(after)) = (*last, now)
        && let Some((user, system)) = cpu_shares(before, after)
    {
        history.push("cpu.user", at, user);
        history.push("cpu.system", at, system);
    }
    *last = now;
}

/// Adds the samples of the kernel numbers to the store.
///
/// `last` holds the counters of the swap traffic from the sample before. The
/// first sample adds no point to `swap.in` and `swap.out`, because one counter
/// gives no rate. A system that gives no number adds no point, so a query of
/// these signals returns an empty series and no error.
pub fn record_kernel(
    history: &mut History,
    at: Timestamp,
    numbers: KernelNumbers,
    last: &mut Option<(Timestamp, SwapCounters)>,
    page_size: u64,
) {
    if let Some(pressure) = numbers.pressure {
        history.push("memory.pressure", at, pressure);
    }
    match numbers.swap {
        Some(counters) => {
            if let Some((bytes_in, bytes_out)) = swap_rate(*last, (at, counters), page_size) {
                history.push("swap.in", at, bytes_in);
                history.push("swap.out", at, bytes_out);
            }
            *last = Some((at, counters));
        }
        None => *last = None,
    }
}

/// The names of the series of the load average for 1 minute, 5 minutes, and
/// 15 minutes, in the order of [`crate::usage::machine_load`].
const LOAD_SERIES: [&str; 3] = ["load.1m", "load.5m", "load.15m"];

/// Adds the samples of the load average to the store.
///
/// `load` holds the load average for 1 minute, 5 minutes, and 15 minutes. A
/// system that has no load average gives `None`, and the function then adds
/// no sample. A query of the load then returns an empty series and no error,
/// so a chart draws a gap and never a value of 0. ADR 0198 in
/// `docs/contributor/adr` records the rule.
pub fn record_load(history: &mut History, at: Timestamp, load: Option<[f64; 3]>) {
    let Some(load) = load else { return };
    for (name, value) in LOAD_SERIES.into_iter().zip(load) {
        history.push(name, at, value);
    }
}

/// The reader that takes one sample of the machine.
pub struct Sampler {
    system: System,
    /// The reader of the totals of each network interface.
    #[cfg(not(target_os = "macos"))]
    networks: Networks,
    /// The name and the totals of each network interface at the last read. On
    /// macOS the sampler reads them with its own calls to the kernel. ADR 0207
    /// in `docs/contributor/adr` records the rule.
    #[cfg(target_os = "macos")]
    networks: Vec<crate::network_table::Interface>,
    /// `true` after a query asked for the series of each interface. The
    /// sampler records those series only from then on. The collector sets it
    /// before its next sample.
    interfaces: bool,
    /// The totals of each interface at the last sample, so that the next one
    /// can report a rate. The sampler keeps them also while no query asks for
    /// the interfaces, because the sum needs them.
    last_each: BTreeMap<String, NetworkTotals>,
    last_at: Option<Timestamp>,
    /// The reader of the sensors. It stays `None` until a query asks for a
    /// temperature, because a read of the sensors costs 61 ms on the machine
    /// that measured it.
    sensors: Option<SensorReader>,
    /// The totals of the last sample.
    totals: Totals,
    /// The ticks of the processor at the last sample.
    last_cpu: Option<CpuTimes>,
    /// The counters of the swap traffic at the last sample.
    last_swap: Option<(Timestamp, SwapCounters)>,
    /// The size of a memory page, in bytes.
    page_size: u64,
    /// The numbers of the kernel that a test states in place of the machine.
    #[cfg(test)]
    pub(crate) kernel_override: Option<KernelNumbers>,
    /// The counts of macOS that a test states in place of the machine. The
    /// inner `None` states a system that gives no counts.
    #[cfg(test)]
    pub(crate) vm_override: Option<Option<VmCounts>>,
    /// The ticks of the processor that a test states in place of the machine.
    /// The inner `None` states a system that gives no ticks.
    #[cfg(test)]
    pub(crate) cpu_override: Option<Option<CpuTimes>>,
    /// The load average that a test states in place of the machine. The inner
    /// `None` states a system that has no load average.
    #[cfg(test)]
    pub(crate) load_override: Option<Option<[f64; 3]>>,
    /// The numbers that a test states in place of the machine.
    #[cfg(test)]
    pub(crate) memory_override: Option<MemoryNumbers>,
    /// The interfaces that a test states in place of the machine: the name,
    /// the bytes received, and the bytes sent, since the machine started.
    #[cfg(test)]
    pub(crate) network_override: Option<Vec<(String, u64, u64)>>,
    /// A report and a pause that a test puts at the start of each read of the
    /// machine. The sampler sends one message on the channel, and it then
    /// waits for the time. A test then knows that a read runs, and for how
    /// long.
    #[cfg(test)]
    pub(crate) during_read: Option<(std::sync::mpsc::Sender<()>, std::time::Duration)>,
}

/// Returns the bytes received and the bytes sent in each second, from two
/// totals that lie `seconds` apart.
///
/// A total that falls gives the rate 0. A counter of a card can start again
/// at 0, and a rate below 0 means nothing.
fn rate(last: NetworkTotals, now: NetworkTotals, seconds: f64) -> (f64, f64) {
    (
        now.received.saturating_sub(last.received) as f64 / seconds,
        now.transmitted.saturating_sub(last.transmitted) as f64 / seconds,
    )
}

/// The bytes that one network interface had carried at one moment.
#[derive(Debug, Clone, Copy)]
struct NetworkTotals {
    received: u64,
    transmitted: u64,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    /// Returns a reader that has taken no sample.
    pub fn new() -> Self {
        let system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(sysinfo::CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::everything()),
        );
        Self {
            system,
            #[cfg(not(target_os = "macos"))]
            networks: Networks::new_with_refreshed_list(),
            #[cfg(target_os = "macos")]
            networks: Vec::new(),
            interfaces: false,
            last_each: BTreeMap::new(),
            last_at: None,
            sensors: None,
            totals: Totals::default(),
            last_cpu: None,
            last_swap: None,
            page_size: kernel::page_size(),
            #[cfg(test)]
            kernel_override: None,
            #[cfg(test)]
            vm_override: None,
            #[cfg(test)]
            cpu_override: None,
            #[cfg(test)]
            load_override: None,
            #[cfg(test)]
            memory_override: None,
            #[cfg(test)]
            network_override: None,
            #[cfg(test)]
            during_read: None,
        }
    }

    /// Returns the totals of the last sample.
    pub fn totals(&self) -> Totals {
        self.totals
    }

    /// Returns the number that the kernel gives to each core, in the order of
    /// the crate `sysinfo`. The entry is `None` when the name of the core holds
    /// no number.
    ///
    /// Linux names a core `cpu3`, and the number of a core differs from its
    /// position when an earlier core is off. On macOS the crate counts the
    /// names from 1, so no caller reads this number there.
    pub fn core_numbers(&self) -> Vec<Option<u32>> {
        self.system
            .cpus()
            .iter()
            .map(|cpu| logical_number(cpu.name()))
            .collect()
    }

    /// Reads the ticks of the processor, or the ticks that a test stated.
    fn read_cpu_times(&self) -> Option<CpuTimes> {
        #[cfg(test)]
        if let Some(times) = self.cpu_override {
            return times;
        }
        crate::cpu_times::read()
    }

    /// Reads the load average of the machine, or the load average that a test
    /// stated.
    fn read_load(&self) -> Option<[f64; 3]> {
        #[cfg(test)]
        if let Some(load) = self.load_override {
            return load;
        }
        crate::usage::machine_load()
    }

    /// Reads the memory statistics of macOS. Every other system gives none, and
    /// macOS gives none when the call fails.
    fn read_vm(&self) -> Option<VmCounts> {
        #[cfg(test)]
        if let Some(counts) = self.vm_override {
            return counts;
        }
        #[cfg(target_os = "macos")]
        {
            crate::macos_vm::read().ok()
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }

    /// Reads the kernel, or the numbers that a test stated.
    fn read_kernel(&self) -> KernelNumbers {
        #[cfg(test)]
        if let Some(numbers) = self.kernel_override {
            return numbers;
        }
        kernel::read()
    }

    /// Reads the memory of the machine, or the numbers that a test stated.
    fn read_memory(&self) -> MemoryNumbers {
        #[cfg(test)]
        if let Some(numbers) = self.memory_override {
            return numbers;
        }
        let numbers = MemoryNumbers {
            total: self.system.total_memory(),
            used: self.system.used_memory(),
            free: self.system.free_memory(),
            swap_total: self.system.total_swap(),
            swap_used: self.system.used_swap(),
            cache: None,
            split: None,
        };
        #[cfg(target_os = "linux")]
        if let Some(info) = std::fs::read_to_string("/proc/meminfo")
            .ok()
            .and_then(|text| crate::memory::parse_meminfo(&text))
        {
            return numbers.with_meminfo(info);
        }
        numbers
    }

    /// Returns true when the sampler reads the sensors.
    #[cfg(test)]
    pub fn reads_sensors(&self) -> bool {
        self.sensors.is_some()
    }

    /// Makes the sampler read the sensors from now on.
    ///
    /// The reader reads them one time each [`crate::temperature::SENSOR_INTERVAL_MS`], and each
    /// sample writes the last numbers again.
    ///
    /// The method returns true when this call started the reads, and false
    /// when the sampler already read the sensors.
    pub fn start_sensors(&mut self) -> bool {
        if self.sensors.is_some() {
            return false;
        }
        let logical: Vec<u32> = self
            .system
            .cpus()
            .iter()
            .enumerate()
            .map(|(index, cpu)| logical_number(cpu.name()).unwrap_or(index as u32))
            .collect();
        self.sensors = Some(SensorReader::new(&logical));
        true
    }

    /// Makes the sampler record the series of each interface from now on.
    ///
    /// The method returns true when this call started the records, and false
    /// when the sampler already recorded them.
    ///
    /// A query of the signal `network.rx.interfaces` or
    /// `network.tx.interfaces` sets a flag, and the collector then calls this
    /// method before its next sample. A dashboard that asks for neither
    /// therefore keeps no series of an interface in the store. One
    /// interface costs two series, of 16 bytes for each sample. The first
    /// sample after this call gives a rate for each interface that the sample
    /// before it held.
    pub fn start_interfaces(&mut self) -> bool {
        if self.interfaces {
            return false;
        }
        self.interfaces = true;
        true
    }

    /// Returns true when the sampler records the series of each interface.
    #[cfg(test)]
    pub fn records_interfaces(&self) -> bool {
        self.interfaces
    }

    /// Reads the machine once and adds a sample to each series.
    pub fn sample(&mut self, history: &mut History, at: Timestamp) {
        #[cfg(test)]
        if let Some((started, pause)) = &self.during_read {
            let _ = started.send(());
            std::thread::sleep(*pause);
        }
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.refresh_networks();

        history.push("cpu", at, f64::from(self.system.global_cpu_usage()));
        let times = self.read_cpu_times();
        record_cpu(history, at, times, &mut self.last_cpu);
        record_load(history, at, self.read_load());
        for (index, cpu) in self.system.cpus().iter().enumerate() {
            history.push(
                &format!("{CORE_PREFIX}{index}"),
                at,
                f64::from(cpu.cpu_usage()),
            );
        }

        if let Some(sensors) = self.sensors.as_mut() {
            for (index, celsius) in sensors.read(at).into_iter().enumerate() {
                // The store holds a hole as a number that is not a number.
                history.push(
                    &format!("{TEMPERATURE_PREFIX}{index}"),
                    at,
                    celsius.unwrap_or(f64::NAN),
                );
            }
        }

        let vm = self.read_vm();
        let mut memory = self.read_memory();
        if let Some(counts) = &vm {
            memory = memory.with_vm(counts);
        }
        self.totals = record_memory(history, at, memory);
        let mut kernel = self.read_kernel();
        if let Some(counts) = &vm {
            kernel.swap = Some(counts.swap_counters());
        }
        record_kernel(history, at, kernel, &mut self.last_swap, self.page_size);

        self.sample_network(history, at);
    }

    /// Reads the totals of each network interface of the machine.
    ///
    /// On macOS the sampler makes one call for the largest number of an
    /// interface, and one call for each number. The refresh of the crate
    /// `sysinfo` took about thirty times the processor time on one Mac. ADR
    /// 0207 in `docs/contributor/adr` records the rule.
    fn refresh_networks(&mut self) {
        #[cfg(target_os = "macos")]
        {
            self.networks =
                crate::network_table::read_interfaces(&mut crate::macos_net::MacNetworkCalls);
        }
        #[cfg(not(target_os = "macos"))]
        self.networks.refresh(true);
    }

    /// Returns the name and the totals of each interface of the machine, or
    /// the interfaces that a test stated.
    fn read_networks(&self) -> Vec<(String, NetworkTotals)> {
        #[cfg(test)]
        if let Some(list) = &self.network_override {
            return list
                .iter()
                .map(|(name, received, transmitted)| {
                    let totals = NetworkTotals {
                        received: *received,
                        transmitted: *transmitted,
                    };
                    (name.clone(), totals)
                })
                .collect();
        }
        self.machine_networks()
    }

    /// Returns the name and the totals of each interface at the last read of
    /// the machine.
    #[cfg(target_os = "macos")]
    fn machine_networks(&self) -> Vec<(String, NetworkTotals)> {
        self.networks
            .iter()
            .map(|each| {
                let totals = NetworkTotals {
                    received: each.received,
                    transmitted: each.sent,
                };
                (each.name.clone(), totals)
            })
            .collect()
    }

    /// Returns the name and the totals of each interface at the last read of
    /// the machine.
    #[cfg(not(target_os = "macos"))]
    fn machine_networks(&self) -> Vec<(String, NetworkTotals)> {
        self.networks
            .iter()
            .map(|(name, data)| {
                let totals = NetworkTotals {
                    received: data.total_received(),
                    transmitted: data.total_transmitted(),
                };
                (name.clone(), totals)
            })
            .collect()
    }

    /// Adds the rate of the network to the store.
    ///
    /// A network card reports a total, and a panel draws a rate. The reader
    /// therefore keeps the totals of each interface of the last sample. It
    /// divides the difference by the time between the two samples. The first
    /// sample of an interface gives no rate, because one total gives no rate.
    ///
    /// The series `network.rx` and `network.tx` hold the sum of the rates of
    /// the interfaces. An interface that joins or leaves the list therefore
    /// does not change the sum by its whole total. The sum also counts the
    /// loopback interface and each tunnel, so it can count one byte two times.
    ///
    /// After [`Sampler::start_interfaces`], the reader also adds the rate of
    /// each interface that has carried a byte since the machine started. An
    /// interface that leaves the list of the machine loses its last totals, so
    /// its return gives no rate from the totals of before. ADR 0169 and ADR
    /// 0224 in `docs/contributor/adr` record the rules.
    fn sample_network(&mut self, history: &mut History, at: Timestamp) {
        let interfaces = self.read_networks();
        let seconds = self
            .last_at
            .map(|last_at| at.saturating_sub(last_at) as f64 / 1000.0)
            .filter(|seconds| *seconds > 0.0);
        let (mut sum_rx, mut sum_tx) = (0.0, 0.0);
        let mut now = BTreeMap::new();
        for (name, each) in interfaces {
            // An interface that never carried a byte would only make the list
            // of the groups longer. The reader still keeps its totals, so its
            // first bytes give a rate.
            let carried = each.received > 0 || each.transmitted > 0;
            if let (Some(last), Some(seconds)) = (self.last_each.get(&name), seconds) {
                let (rx, tx) = rate(*last, each, seconds);
                sum_rx += rx;
                sum_tx += tx;
                if self.interfaces && carried {
                    history.push(&format!("{RX_PREFIX}{name}"), at, rx);
                    history.push(&format!("{TX_PREFIX}{name}"), at, tx);
                }
            }
            now.insert(name, each);
        }
        if seconds.is_some() {
            history.push("network.rx", at, sum_rx);
            history.push("network.tx", at, sum_tx);
        }
        self.last_each = now;
        self.last_at = Some(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a store that holds one sample for each of twelve cores.
    fn twelve_cores() -> History {
        let mut history = History::new();
        for index in 0..12 {
            history.push(&format!("{CORE_PREFIX}{index}"), 1_000, 1.0);
        }
        history
    }

    /// A machine of twelve cores gives the store the names `cpu.core.0` to
    /// `cpu.core.11`. The store orders those names by the text. A person
    /// therefore read `core 0, core 1, core 10, core 11, core 2` before this
    /// rule.
    #[test]
    fn the_cores_come_in_the_order_of_their_position() {
        let names = Signal::CpuCores.series_names(&twelve_cores());
        let positions: Vec<String> = names
            .iter()
            .map(|name| Signal::CpuCores.field_name(name))
            .collect();
        assert_eq!(
            positions,
            vec!["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"],
            "A person reads the cores in the order of their position."
        );
    }

    #[test]
    fn each_series_of_the_temperature_signal_carries_the_position_of_its_core() {
        let labels = Signal::TemperatureCores.series_labels("temperature.core.7", &[]);
        assert_eq!(
            labels,
            vec![
                (CORE_LABEL, "7".to_string()),
                (CORE_TYPE_LABEL, "C".to_string())
            ],
            "The labels must have the same values as the labels of cpu.cores."
        );
        assert_eq!(Signal::TemperatureCores.unit(), Some("celsius"));
    }

    #[test]
    fn the_temperatures_come_in_the_order_of_their_position() {
        let mut history = History::new();
        for index in [10, 2, 1] {
            history.push(&format!("{TEMPERATURE_PREFIX}{index}"), 1_000, 1.0);
        }
        let positions: Vec<String> = Signal::TemperatureCores
            .series_names(&history)
            .iter()
            .map(|name| Signal::TemperatureCores.field_name(name))
            .collect();
        assert_eq!(positions, vec!["1", "2", "10"]);
    }

    #[test]
    fn a_core_name_of_linux_gives_its_number() {
        assert_eq!(logical_number("cpu3"), Some(3));
        assert_eq!(logical_number("7"), Some(7));
        assert_eq!(logical_number("cpu"), None);
    }

    #[test]
    fn a_sampler_reads_no_sensor_until_a_query_asks_for_one() {
        let mut sampler = Sampler::new();
        let mut history = History::new();
        sampler.sample(&mut history, 1_000);
        assert!(!sampler.reads_sensors());
        assert!(
            history.names_with_prefix(TEMPERATURE_PREFIX).is_empty(),
            "A dashboard with no temperature query must not pay for the sensors."
        );
        assert!(sampler.start_sensors());
        assert!(!sampler.start_sensors(), "The second call starts nothing.");
        sampler.sample(&mut history, 2_000);
        assert!(sampler.reads_sensors());
        let cores = sampler.system.cpus().len();
        assert_eq!(
            history.names_with_prefix(TEMPERATURE_PREFIX).len(),
            cores,
            "The store must hold one series for each core."
        );
    }

    #[test]
    fn the_sampler_writes_the_last_temperature_again_between_two_reads() {
        let mut sampler = Sampler::new();
        let mut history = History::new();
        sampler.start_sensors();
        // Four samples, one second apart, fall inside one interval of 5 s.
        for second in 0..4 {
            sampler.sample(&mut history, second * 1_000);
        }
        let name = format!("{TEMPERATURE_PREFIX}0");
        let points = history.range(&name, i64::MIN, i64::MAX, u32::MAX);
        assert_eq!(points.len(), 4, "Each sample must write a number.");
        for point in &points {
            assert_eq!(
                point.1.to_bits(),
                points[0].1.to_bits(),
                "Between two reads the number must not change. {points:?}"
            );
        }
    }

    #[test]
    fn each_series_of_the_cores_signal_carries_the_position_of_its_core() {
        let labels = Signal::CpuCores.series_labels("cpu.core.7", &[]);
        assert_eq!(
            labels,
            vec![
                (CORE_LABEL, "7".to_string()),
                (CORE_TYPE_LABEL, "C".to_string())
            ],
            "The label core must separate one core from another."
        );
    }

    /// The store orders the names by the text, so the type must follow the
    /// number of the core and not the place of the name.
    #[test]
    fn each_core_carries_the_letter_of_its_own_type() {
        let mut types = vec![Some(CoreType::Performance); 11];
        types[2] = Some(CoreType::Efficiency);
        types[3] = None;
        for (signal, prefix) in [
            (Signal::CpuCores, CORE_PREFIX),
            (Signal::TemperatureCores, TEMPERATURE_PREFIX),
        ] {
            // The core 11 stands outside the list, as a core of an older store
            // file can.
            for (core, letter) in [(1, "P"), (2, "E"), (3, "C"), (10, "P"), (11, "C")] {
                let labels = signal.series_labels(&format!("{prefix}{core}"), &types);
                assert_eq!(
                    labels,
                    vec![
                        (CORE_LABEL, core.to_string()),
                        (CORE_TYPE_LABEL, letter.to_string())
                    ]
                );
            }
        }
    }

    #[test]
    fn the_sampler_gives_one_number_for_each_core() {
        let sampler = Sampler::new();
        assert_eq!(sampler.core_numbers().len(), sampler.system.cpus().len());
    }

    #[test]
    fn a_signal_that_returns_one_series_carries_no_label() {
        for signal in [
            Signal::Cpu,
            Signal::Memory,
            Signal::MemoryBytes,
            Signal::MemoryCache,
            Signal::MemoryFree,
            Signal::Swap,
            Signal::SwapBytes,
            Signal::SwapIn,
            Signal::SwapOut,
            Signal::MemoryPressure,
            Signal::NetworkRx,
            Signal::NetworkTx,
        ] {
            assert!(
                signal.series_labels("anything", &[]).is_empty(),
                "A label must separate two series. This signal returns one. {signal:?}"
            );
        }
    }

    /// The store can hold a name that carries no position. The order must then
    /// stay stable, and the name must come last.
    #[test]
    fn a_name_that_holds_no_position_comes_last() {
        let mut history = twelve_cores();
        history.push("cpu.core.spare", 1_000, 1.0);
        let names = Signal::CpuCores.series_names(&history);
        assert_eq!(
            names.last().map(String::as_str),
            Some("cpu.core.spare"),
            "A name that holds no position must come last. {names:?}"
        );
    }

    #[test]
    fn a_set_of_numbers_gives_the_store_one_sample_for_each_layer() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 1000,
            used: 600,
            free: 100,
            swap_total: 400,
            swap_used: 100,
            ..Default::default()
        };
        let totals = record_memory(&mut history, 5_000, numbers);
        let last = |name: &str| history.range(name, i64::MIN, i64::MAX, 10)[0].1;
        assert_eq!(last("memory.bytes"), 600.0);
        assert_eq!(last("memory.cache"), 300.0);
        assert_eq!(last("memory.free"), 100.0);
        assert_eq!(last("memory"), 60.0);
        assert_eq!(last("swap.bytes"), 100.0);
        assert_eq!(last("swap"), 25.0);
        assert_eq!(
            totals,
            Totals {
                memory: 1000,
                swap: 400
            }
        );
    }

    #[test]
    fn a_set_of_numbers_with_no_swap_area_adds_no_swap_sample() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 1000,
            used: 600,
            free: 100,
            ..Default::default()
        };
        let totals = record_memory(&mut history, 5_000, numbers);
        assert!(history.range("swap", i64::MIN, i64::MAX, 10).is_empty());
        assert!(
            history
                .range("swap.bytes", i64::MIN, i64::MAX, 10)
                .is_empty()
        );
        assert_eq!(totals.swap, 0);
    }

    #[test]
    fn a_set_of_numbers_where_used_and_free_overlap_still_adds_up_to_the_total() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 100,
            used: 90,
            free: 20,
            ..Default::default()
        };
        record_memory(&mut history, 5_000, numbers);
        let last = |name: &str| history.range(name, i64::MIN, i64::MAX, 10)[0].1;
        assert_eq!(last("memory.cache"), 0.0, "The cache must not be below 0.");
        assert_eq!(
            last("memory.bytes") + last("memory.cache") + last("memory.free"),
            100.0
        );
    }

    #[test]
    fn numbers_with_a_given_cache_take_the_free_memory_from_what_the_other_layers_leave() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 1000,
            used: 600,
            free: 999,
            cache: Some(150),
            ..Default::default()
        };
        record_memory(&mut history, 5_000, numbers);
        let last = |name: &str| history.range(name, i64::MIN, i64::MAX, 10)[0].1;
        assert_eq!(last("memory.bytes"), 600.0);
        assert_eq!(last("memory.cache"), 150.0);
        assert_eq!(last("memory.free"), 250.0, "The field free must not count.");
    }

    #[test]
    fn numbers_with_a_split_add_a_sample_for_each_part() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 1000,
            used: 600,
            split: Some(MemorySplit {
                apps: 300,
                wired: 200,
                compressed: 100,
            }),
            ..Default::default()
        };
        record_memory(&mut history, 5_000, numbers);
        let last = |name: &str| history.range(name, i64::MIN, i64::MAX, 10)[0].1;
        assert_eq!(last("memory.apps"), 300.0);
        assert_eq!(last("memory.wired"), 200.0);
        assert_eq!(last("memory.compressed"), 100.0);
        assert_eq!(
            last("memory.apps") + last("memory.wired") + last("memory.compressed"),
            last("memory.bytes"),
            "The three parts must add up to the memory in use."
        );
    }

    #[test]
    fn record_memory_cuts_a_split_above_the_memory_in_use_in_the_order_programs_wired_compressed() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 1000,
            used: 600,
            split: Some(MemorySplit {
                apps: 300,
                wired: 200,
                compressed: 5_000,
            }),
            ..Default::default()
        };
        record_memory(&mut history, 5_000, numbers);
        let last = |name: &str| history.range(name, i64::MIN, i64::MAX, 10)[0].1;
        assert_eq!(last("memory.apps"), 300.0);
        assert_eq!(last("memory.wired"), 200.0);
        assert_eq!(
            last("memory.compressed"),
            100.0,
            "A part must not count a byte that an earlier part counts."
        );
    }

    #[test]
    fn a_memory_in_use_above_the_total_cuts_the_parts_to_the_total() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 1000,
            used: 1200,
            split: Some(MemorySplit {
                apps: 800,
                wired: 300,
                compressed: 100,
            }),
            ..Default::default()
        };
        record_memory(&mut history, 5_000, numbers);
        let last = |name: &str| history.range(name, i64::MIN, i64::MAX, 10)[0].1;
        assert_eq!(last("memory.bytes"), 1000.0);
        assert_eq!(last("memory.apps"), 800.0);
        assert_eq!(last("memory.wired"), 200.0);
        assert_eq!(last("memory.compressed"), 0.0);
    }

    #[test]
    fn numbers_with_the_meminfo_of_linux_hold_a_split_of_the_memory_in_use() {
        let numbers = MemoryNumbers {
            total: 1000,
            used: 600,
            ..Default::default()
        }
        .with_meminfo(crate::memory::Meminfo {
            anon_pages: 300,
            zswap: 50,
        });
        assert_eq!(
            numbers.split,
            Some(MemorySplit {
                apps: 300,
                wired: 250,
                compressed: 50
            })
        );
        assert_eq!(numbers.used, 600, "The memory in use stays as it was.");
    }

    #[test]
    fn numbers_with_no_split_add_no_sample_for_a_part() {
        let mut history = History::new();
        record_memory(
            &mut history,
            5_000,
            MemoryNumbers {
                total: 10,
                ..Default::default()
            },
        );
        for name in ["memory.apps", "memory.wired", "memory.compressed"] {
            assert!(range_of(&history, name).is_empty(), "{name}");
        }
    }

    #[test]
    fn the_counts_of_macos_replace_the_memory_in_use_and_the_cache() {
        let counts = VmCounts {
            page_size: 10,
            wired: 4,
            internal: 20,
            purgeable: 5,
            external: 7,
            compressor: 3,
            ..Default::default()
        };
        let numbers = MemoryNumbers {
            total: 1000,
            used: 1,
            free: 2,
            ..Default::default()
        }
        .with_vm(&counts);
        assert_eq!(numbers.used, (15 + 4 + 3) * 10);
        assert_eq!(numbers.cache, Some((7 + 5) * 10));
        assert_eq!(
            numbers.split,
            Some(MemorySplit {
                apps: 150,
                wired: 40,
                compressed: 30
            })
        );
    }

    #[test]
    fn the_parts_of_the_memory_state_their_unit_and_their_limits() {
        let totals = Totals {
            memory: 1000,
            swap: 400,
        };
        for signal in [
            Signal::MemoryApps,
            Signal::MemoryWired,
            Signal::MemoryCompressed,
        ] {
            assert_eq!(signal.unit(), Some("bytes"));
            assert_eq!(signal.min(), Some(0.0));
            assert_eq!(signal.declared_max(totals), Some(1000.0), "{signal:?}");
            assert_eq!(signal.declared_max(Totals::default()), None);
            assert!(signal.series_labels("x", &[]).is_empty());
        }
        for name in ["memory.apps", "memory.wired", "memory.compressed"] {
            assert!(Signal::names().contains(&name), "{name}");
            assert!(Signal::parse(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn a_swap_in_use_above_the_swap_total_is_cut_to_the_total() {
        let mut history = History::new();
        let numbers = MemoryNumbers {
            total: 100,
            swap_total: 10,
            swap_used: 15,
            ..Default::default()
        };
        record_memory(&mut history, 5_000, numbers);
        assert_eq!(
            history.range("swap.bytes", i64::MIN, i64::MAX, 10)[0].1,
            10.0
        );
    }

    #[test]
    fn a_count_of_bytes_with_a_total_declares_that_total() {
        let totals = Totals {
            memory: 1000,
            swap: 400,
        };
        for signal in [Signal::MemoryBytes, Signal::MemoryCache, Signal::MemoryFree] {
            assert_eq!(signal.declared_max(totals), Some(1000.0), "{signal:?}");
        }
        assert_eq!(Signal::SwapBytes.declared_max(totals), Some(400.0));
        assert_eq!(Signal::Memory.declared_max(totals), Some(100.0));
        assert_eq!(Signal::Swap.declared_max(totals), Some(100.0));
        assert_eq!(Signal::NetworkRx.declared_max(totals), None);
        assert_eq!(Signal::SwapBytes.declared_max(Totals::default()), None);
        assert_eq!(Signal::MemoryFree.declared_max(Totals::default()), None);
    }

    fn counters(pages_in: u64, pages_out: u64) -> SwapCounters {
        SwapCounters {
            pages_in,
            pages_out,
        }
    }

    fn range_of(history: &History, name: &str) -> Vec<(Timestamp, f64)> {
        history.range(name, i64::MIN, i64::MAX, 100)
    }

    #[test]
    fn the_first_kernel_sample_adds_a_pressure_and_no_swap_rate() {
        let mut history = History::new();
        let mut last = None;
        let numbers = KernelNumbers {
            swap: Some(counters(10, 20)),
            pressure: Some(4.5),
        };
        record_kernel(&mut history, 1_000, numbers, &mut last, 4096);
        assert_eq!(range_of(&history, "memory.pressure"), vec![(1_000, 4.5)]);
        assert!(range_of(&history, "swap.in").is_empty());
        assert!(range_of(&history, "swap.out").is_empty());
        assert_eq!(last, Some((1_000, counters(10, 20))));
    }

    #[test]
    fn the_second_kernel_sample_adds_a_swap_rate_in_bytes_for_each_second() {
        let mut history = History::new();
        let mut last = None;
        for (at, pages_in, pages_out) in [(1_000, 10, 20), (3_000, 110, 40)] {
            let numbers = KernelNumbers {
                swap: Some(counters(pages_in, pages_out)),
                pressure: None,
            };
            record_kernel(&mut history, at, numbers, &mut last, 4096);
        }
        assert_eq!(
            range_of(&history, "swap.in"),
            vec![(3_000, 100.0 * 4096.0 / 2.0)]
        );
        assert_eq!(
            range_of(&history, "swap.out"),
            vec![(3_000, 20.0 * 4096.0 / 2.0)]
        );
        assert!(range_of(&history, "memory.pressure").is_empty());
    }

    #[test]
    fn a_counter_that_goes_back_adds_no_point_and_starts_a_new_baseline() {
        let mut history = History::new();
        let mut last = None;
        for (at, pages_in) in [(1_000, 500), (2_000, 5), (3_000, 15)] {
            let numbers = KernelNumbers {
                swap: Some(counters(pages_in, 0)),
                pressure: None,
            };
            record_kernel(&mut history, at, numbers, &mut last, 1);
        }
        assert_eq!(
            range_of(&history, "swap.in"),
            vec![(3_000, 10.0)],
            "The step after the restart must add no point."
        );
    }

    #[test]
    fn a_system_with_no_kernel_numbers_adds_no_point() {
        let mut history = History::new();
        let mut last = Some((0, counters(1, 1)));
        record_kernel(
            &mut history,
            1_000,
            KernelNumbers::default(),
            &mut last,
            4096,
        );
        for name in ["swap.in", "swap.out", "memory.pressure"] {
            assert!(range_of(&history, name).is_empty(), "{name}");
        }
        assert_eq!(last, None, "A lost number must drop the baseline.");
    }

    fn times(user: u64, system: u64, total: u64) -> CpuTimes {
        CpuTimes {
            user,
            system,
            total,
        }
    }

    #[test]
    fn the_first_cpu_sample_adds_no_share() {
        let mut history = History::new();
        let mut last = None;
        record_cpu(&mut history, 1_000, Some(times(10, 5, 100)), &mut last);
        assert!(range_of(&history, "cpu.user").is_empty());
        assert!(range_of(&history, "cpu.system").is_empty());
        assert_eq!(last, Some(times(10, 5, 100)));
    }

    #[test]
    fn the_second_cpu_sample_adds_the_two_shares_of_the_difference() {
        let mut history = History::new();
        let mut last = None;
        record_cpu(&mut history, 1_000, Some(times(10, 5, 100)), &mut last);
        record_cpu(&mut history, 2_000, Some(times(40, 15, 200)), &mut last);
        assert_eq!(range_of(&history, "cpu.user"), vec![(2_000, 30.0)]);
        assert_eq!(range_of(&history, "cpu.system"), vec![(2_000, 10.0)]);
    }

    #[test]
    fn a_cpu_count_that_goes_back_adds_no_point_and_starts_a_new_baseline() {
        let mut history = History::new();
        let mut last = None;
        for (at, user, total) in [(1_000, 500, 1000), (2_000, 5, 20), (3_000, 15, 120)] {
            record_cpu(&mut history, at, Some(times(user, 0, total)), &mut last);
        }
        assert_eq!(range_of(&history, "cpu.user"), vec![(3_000, 10.0)]);
    }

    #[test]
    fn a_system_with_no_cpu_times_adds_no_point_and_drops_the_baseline() {
        let mut history = History::new();
        let mut last = Some(times(1, 1, 10));
        record_cpu(&mut history, 1_000, None, &mut last);
        assert!(range_of(&history, "cpu.user").is_empty());
        assert!(range_of(&history, "cpu.system").is_empty());
        assert_eq!(last, None);
        record_cpu(&mut history, 2_000, Some(times(5, 5, 50)), &mut last);
        assert!(
            range_of(&history, "cpu.user").is_empty(),
            "A step after a lost read must add no point."
        );
    }

    #[test]
    fn the_shares_of_the_processor_state_their_unit_and_their_limits() {
        for signal in [Signal::CpuUser, Signal::CpuSystem] {
            assert_eq!(signal.unit(), Some("percent"));
            assert_eq!(signal.min(), Some(0.0));
            assert_eq!(signal.declared_max(Totals::default()), Some(100.0));
            assert!(signal.series_labels("x", &[]).is_empty());
        }
        for name in ["cpu.user", "cpu.system"] {
            assert!(Signal::names().contains(&name), "{name}");
            assert!(Signal::parse(name).is_ok(), "{name}");
        }
    }

    #[test]
    fn the_signals_of_the_kernel_state_their_unit_and_their_limits() {
        let totals = Totals::default();
        for signal in [Signal::SwapIn, Signal::SwapOut] {
            assert_eq!(signal.unit(), Some("bytes/s"));
            assert_eq!(signal.min(), Some(0.0));
            assert_eq!(signal.declared_max(totals), None);
        }
        assert_eq!(Signal::MemoryPressure.unit(), Some("percent"));
        assert_eq!(Signal::MemoryPressure.min(), Some(0.0));
        assert_eq!(Signal::MemoryPressure.declared_max(totals), Some(100.0));
        for name in ["swap.in", "swap.out", "memory.pressure"] {
            assert!(Signal::names().contains(&name), "{name}");
            assert!(Signal::parse(name).is_ok(), "{name}");
        }
    }

    /// The moment of a sample comes from the request, so it can be any number.
    #[test]
    fn sample_does_not_panic_for_moments_at_the_limits_of_the_number() {
        let mut sampler = Sampler::new();
        let mut history = History::new();
        for at in [i64::MAX, i64::MIN, i64::MAX, 0, i64::MIN] {
            sampler.sample(&mut history, at);
        }
        // The rule of time drops each sample that is later than a new sample,
        // and each sample that is older than the history. The series therefore
        // holds the last sample alone.
        let kept = history.range("cpu", i64::MIN, i64::MAX, 100);
        assert_eq!(
            kept.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            vec![i64::MIN],
            "The series must hold the sample of the last moment alone."
        );
    }

    /// Returns one made-up interface: its name, the bytes that it received,
    /// and the bytes that it sent since the machine started.
    fn interface(name: &str, received: u64, sent: u64) -> (String, u64, u64) {
        (name.to_string(), received, sent)
    }

    /// Returns the moment and the value of each sample of one series.
    fn samples(history: &History, name: &str) -> Vec<(Timestamp, f64)> {
        history.range(name, i64::MIN, i64::MAX, u32::MAX)
    }

    /// Returns a sampler that records each interface, and two samples of
    /// three made-up interfaces one second apart. The interface `wlan0` has
    /// carried no byte.
    fn two_samples() -> (Sampler, History) {
        let mut sampler = Sampler::new();
        assert!(
            sampler.start_interfaces(),
            "The first call starts the records."
        );
        let mut history = History::new();
        sampler.network_override = Some(vec![
            interface("eth0", 1_000, 500),
            interface("wlan0", 0, 0),
            interface("tun0", 10, 0),
        ]);
        sampler.sample_network(&mut history, 1_000);
        sampler.network_override = Some(vec![
            interface("eth0", 3_000, 1_500),
            interface("wlan0", 0, 0),
            interface("tun0", 30, 0),
        ]);
        sampler.sample_network(&mut history, 2_000);
        (sampler, history)
    }

    #[test]
    fn each_interface_that_carried_a_byte_gets_a_series_of_its_rate() {
        let (_, history) = two_samples();
        assert_eq!(
            samples(&history, "network.rx.interface.eth0"),
            vec![(2_000, 2_000.0)]
        );
        assert_eq!(
            samples(&history, "network.tx.interface.eth0"),
            vec![(2_000, 1_000.0)]
        );
        assert_eq!(
            samples(&history, "network.rx.interface.tun0"),
            vec![(2_000, 20.0)]
        );
        assert_eq!(
            samples(&history, "network.tx.interface.tun0"),
            vec![(2_000, 0.0)]
        );
        assert!(
            samples(&history, "network.rx.interface.wlan0").is_empty(),
            "An interface that carried no byte gets no series."
        );
    }

    #[test]
    fn the_sum_of_the_network_counts_every_interface() {
        let (_, history) = two_samples();
        assert_eq!(samples(&history, "network.rx"), vec![(2_000, 2_020.0)]);
        assert_eq!(samples(&history, "network.tx"), vec![(2_000, 1_000.0)]);
    }

    #[test]
    fn the_sampler_records_no_interface_until_a_query_asks_for_one() {
        let mut sampler = Sampler::new();
        let mut history = History::new();
        for (at, received) in [(1_000, 100), (2_000, 300)] {
            sampler.network_override = Some(vec![interface("eth0", received, 0)]);
            sampler.sample_network(&mut history, at);
        }
        assert!(!sampler.records_interfaces());
        assert!(
            history.names_with_prefix(RX_PREFIX).is_empty(),
            "A dashboard that asks for no interface must not pay for them."
        );
        assert_eq!(samples(&history, "network.rx"), vec![(2_000, 200.0)]);
        assert!(sampler.start_interfaces());
        assert!(
            !sampler.start_interfaces(),
            "The second call starts nothing."
        );
        assert!(sampler.records_interfaces());
    }

    #[test]
    fn an_interface_that_leaves_and_returns_starts_its_rate_again() {
        let (mut sampler, mut history) = two_samples();
        sampler.network_override = Some(vec![interface("tun0", 40, 0)]);
        sampler.sample_network(&mut history, 3_000);
        // The interface eth0 returns with new totals, as after a restart of
        // the interface. One total gives no rate.
        sampler.network_override = Some(vec![interface("eth0", 200, 0), interface("tun0", 50, 0)]);
        sampler.sample_network(&mut history, 4_000);
        assert_eq!(
            samples(&history, "network.rx.interface.eth0"),
            vec![(2_000, 2_000.0)],
            "The return gives no rate from the totals of before."
        );
        sampler.network_override = Some(vec![interface("eth0", 1_200, 0)]);
        sampler.sample_network(&mut history, 5_000);
        assert_eq!(
            samples(&history, "network.rx.interface.eth0"),
            vec![(2_000, 2_000.0), (5_000, 1_000.0)]
        );
    }

    /// Gives the sampler one read of the made-up interfaces of `list`.
    fn read(
        sampler: &mut Sampler,
        history: &mut History,
        at: Timestamp,
        list: &[(&str, u64, u64)],
    ) {
        let list = list
            .iter()
            .map(|(name, received, sent)| interface(name, *received, *sent))
            .collect();
        sampler.network_override = Some(list);
        sampler.sample_network(history, at);
    }

    /// Returns the newest sample of the two sums: the bytes received and the
    /// bytes sent in each second.
    fn newest_sums(history: &History) -> (Option<f64>, Option<f64>) {
        let newest = |name| samples(history, name).last().map(|(_, value)| *value);
        (newest("network.rx"), newest("network.tx"))
    }

    #[test]
    fn an_interface_that_leaves_the_list_takes_no_rate_from_the_sum_of_the_others() {
        let (mut sampler, mut history) = two_samples();
        read(&mut sampler, &mut history, 3_000, &[("tun0", 40, 5)]);
        assert_eq!(newest_sums(&history), (Some(10.0), Some(5.0)));
    }

    #[test]
    fn an_interface_that_returns_with_its_totals_gives_the_sum_no_peak() {
        let (mut sampler, mut history) = two_samples();
        read(&mut sampler, &mut history, 3_000, &[("tun0", 40, 5)]);
        let list = [("eth0", 3_000, 1_500), ("tun0", 60, 6)];
        read(&mut sampler, &mut history, 4_000, &list);
        assert_eq!(newest_sums(&history), (Some(20.0), Some(1.0)));
        let list = [("eth0", 3_300, 1_600), ("tun0", 60, 6)];
        read(&mut sampler, &mut history, 5_000, &list);
        assert_eq!(newest_sums(&history), (Some(300.0), Some(100.0)));
    }

    #[test]
    fn a_total_that_goes_back_takes_no_rate_from_the_sum_of_the_others() {
        let (mut sampler, mut history) = two_samples();
        let list = [("eth0", 100, 1_600), ("tun0", 50, 0)];
        read(&mut sampler, &mut history, 3_000, &list);
        assert_eq!(newest_sums(&history), (Some(20.0), Some(100.0)));
    }

    #[test]
    fn the_first_bytes_of_an_idle_interface_give_its_series_a_rate() {
        let (mut sampler, mut history) = two_samples();
        read(&mut sampler, &mut history, 3_000, &[("wlan0", 4_000, 70)]);
        assert_eq!(
            samples(&history, "network.rx.interface.wlan0"),
            vec![(3_000, 4_000.0)]
        );
        assert_eq!(
            samples(&history, "network.tx.interface.wlan0"),
            vec![(3_000, 70.0)]
        );
    }

    /// The reads hold the loopback interface, a link, and a tunnel. An
    /// interface joins, leaves, returns, carries its first bytes, and starts
    /// its totals again. One read holds no interface.
    #[test]
    fn the_series_of_the_interfaces_add_up_to_the_sum_at_each_sample() {
        type Read<'a> = (Timestamp, &'a [(&'a str, u64, u64)], Option<(f64, f64)>);
        let reads: [Read; 9] = [
            (1_000, &[("eth0", 900, 90), ("lo", 50, 50)], None),
            // The tunnel joins, and it carried bytes before this read.
            (
                2_000,
                &[("eth0", 1_000, 100), ("lo", 60, 60), ("tun0", 7_000, 700)],
                Some((110.0, 20.0)),
            ),
            (
                4_000,
                &[("eth0", 3_000, 200), ("lo", 60, 60), ("tun0", 9_000, 800)],
                Some((2_000.0, 100.0)),
            ),
            // The link leaves, and an idle interface joins.
            (
                5_000,
                &[("lo", 70, 70), ("tun0", 9_100, 900), ("wlan0", 0, 0)],
                Some((110.0, 110.0)),
            ),
            // The link returns with its totals, and wlan0 carries its first
            // bytes.
            (
                5_500,
                &[
                    ("eth0", 3_000, 200),
                    ("lo", 70, 70),
                    ("tun0", 9_100, 900),
                    ("wlan0", 400, 0),
                ],
                Some((800.0, 0.0)),
            ),
            // The totals of the tunnel start again.
            (
                6_500,
                &[
                    ("eth0", 3_500, 300),
                    ("lo", 70, 70),
                    ("tun0", 5, 950),
                    ("wlan0", 400, 8),
                ],
                Some((500.0, 158.0)),
            ),
            (7_500, &[], Some((0.0, 0.0))),
            (8_500, &[("eth0", 9_000, 900)], Some((0.0, 0.0))),
            (9_500, &[("eth0", 9_010, 920)], Some((10.0, 20.0))),
        ];
        let mut sampler = Sampler::new();
        let mut history = History::new();
        for (index, (at, list, sums)) in reads.into_iter().enumerate() {
            if index == 1 {
                sampler.start_interfaces();
            }
            read(&mut sampler, &mut history, at, list);
            let sides = [
                ("network.rx", RX_PREFIX, sums.map(|(rx, _)| rx)),
                ("network.tx", TX_PREFIX, sums.map(|(_, tx)| tx)),
            ];
            for (sum, prefix, expected) in sides {
                let now = |name: &str| {
                    let found = samples(&history, name);
                    found
                        .into_iter()
                        .find_map(|(moment, value)| (moment == at).then_some(value))
                };
                let names = history.names_with_prefix(prefix);
                let parts: f64 = names.iter().filter_map(|name| now(name)).sum();
                assert_eq!(now(sum), expected, "The sum {sum} at {at}.");
                assert_eq!(
                    parts,
                    expected.unwrap_or(0.0),
                    "The parts of {sum} at {at}."
                );
            }
        }
    }

    #[test]
    fn the_interfaces_come_in_the_order_of_their_names() {
        let mut history = History::new();
        for name in ["lo", "eth10", "eth2", "eth0"] {
            history.push(&format!("{RX_PREFIX}{name}"), 1_000, 1.0);
        }
        history.push("network.rx", 1_000, 4.0);
        let names: Vec<String> = Signal::NetworkRxInterfaces
            .series_names(&history)
            .iter()
            .map(|name| Signal::NetworkRxInterfaces.field_name(name))
            .collect();
        assert_eq!(names, vec!["eth0", "eth2", "eth10", "lo"]);
    }

    #[test]
    fn each_series_of_an_interface_carries_the_label_interface() {
        for (signal, prefix) in [
            (Signal::NetworkRxInterfaces, RX_PREFIX),
            (Signal::NetworkTxInterfaces, TX_PREFIX),
        ] {
            let series = format!("{prefix}eth0");
            assert_eq!(
                signal.series_labels(&series, &[]),
                vec![(INTERFACE_LABEL, "eth0".to_string())]
            );
            assert_eq!(signal.field_name(&series), "eth0");
            assert_eq!(signal.unit(), Some("bytes/s"));
            assert_eq!(signal.max(), None, "A rate has no fixed limit.");
        }
    }

    #[test]
    fn the_signals_of_the_interfaces_have_names_that_a_query_can_use() {
        for (name, signal) in [
            ("network.rx.interfaces", Signal::NetworkRxInterfaces),
            ("network.tx.interfaces", Signal::NetworkTxInterfaces),
        ] {
            assert!(Signal::names().contains(&name), "{name}");
            assert_eq!(Signal::parse(name).ok(), Some(signal), "{name}");
        }
        let message = Signal::parse("network.interfaces").unwrap_err().to_string();
        assert!(
            message.contains("network.rx.interfaces, network.tx.interfaces"),
            "The error must list the new signals. {message}"
        );
    }

    /// The own reader of macOS and the crate `sysinfo` read the same counters
    /// of the kernel. A read of the crate before and after the own read
    /// encloses each total of the own read, because a counter only grows.
    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_sampler_reads_the_interfaces_and_the_totals_that_the_crate_sysinfo_reads() {
        let mut networks = sysinfo::Networks::new_with_refreshed_list();
        let theirs = |networks: &sysinfo::Networks| -> BTreeMap<String, (u64, u64)> {
            networks
                .iter()
                .map(|(name, data)| {
                    let totals = (data.total_received(), data.total_transmitted());
                    (name.clone(), totals)
                })
                .collect()
        };
        let mut sampler = Sampler::new();
        for _ in 0..5 {
            networks.refresh(true);
            let before = theirs(&networks);
            sampler.refresh_networks();
            let ours = sampler.read_networks();
            networks.refresh(true);
            let after = theirs(&networks);
            if before.keys().ne(after.keys()) {
                // An interface came or left between the reads. Read again.
                continue;
            }
            let names: Vec<&String> = ours.iter().map(|(name, _)| name).collect();
            assert_eq!(
                names,
                before.keys().collect::<Vec<_>>(),
                "The names must agree."
            );
            for (name, totals) in &ours {
                let (low_in, low_out) = before[name];
                let (high_in, high_out) = after[name];
                assert!(
                    (low_in..=high_in).contains(&totals.received),
                    "The interface {name} received {}, and the crate read {low_in} and then \
                     {high_in}.",
                    totals.received
                );
                assert!(
                    (low_out..=high_out).contains(&totals.transmitted),
                    "The interface {name} sent {}, and the crate read {low_out} and then \
                     {high_out}.",
                    totals.transmitted
                );
            }
            assert!(
                ours.iter().any(|(_, totals)| totals.received > 0),
                "The interface lo0 carries bytes on each Mac."
            );
            return;
        }
        panic!("The list of the interfaces changed in each of 5 tries.");
    }
}
