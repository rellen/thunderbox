//! The code that reads the machine and adds samples to the store.

use sysinfo::{MemoryRefreshKind, Networks, RefreshKind, System};
use thunderbox_core::{Error, Result, Timestamp};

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

/// The first part of the name that the store gives to one core.
const CORE_PREFIX: &str = "cpu.core.";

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
}

impl Signal {
    /// Returns the name of every signal, for a message and for a variable.
    pub fn names() -> &'static [&'static str] {
        &[
            "cpu",
            "cpu.cores",
            "cpu.user",
            "cpu.system",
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
    pub fn series_names(self, history: &History) -> Vec<String> {
        match self {
            Self::CpuCores | Self::TemperatureCores => {
                let prefix = self.key();
                let mut names = history.names_with_prefix(prefix);
                names.sort_by_key(|name| core_position(name, prefix));
                names
            }
            other => vec![other.key().to_string()],
        }
    }

    /// Returns the labels of one series of this signal.
    ///
    /// A label states one property that separates one series of a signal from
    /// another series of the same signal. The signals `cpu.cores` and
    /// `temperature.cores` return more than one series, so every other signal
    /// returns an empty list.
    ///
    /// The value of the label [`CORE_LABEL`] is the position of the core in the
    /// list that the machine reported.
    pub fn series_labels(self, series: &str) -> Vec<(&'static str, String)> {
        match self {
            Self::CpuCores | Self::TemperatureCores => {
                vec![(CORE_LABEL, self.field_name(series))]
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
        }
    }

    /// Returns the name of the column that this signal draws for one series.
    pub fn field_name(self, series: &str) -> String {
        match self {
            Self::CpuCores | Self::TemperatureCores => {
                series.trim_start_matches(self.key()).to_string()
            }
            _ => series.to_string(),
        }
    }

    /// Returns the name of the unit that a panel uses to format a value.
    pub fn unit(self) -> &'static str {
        match self {
            Self::Cpu
            | Self::CpuCores
            | Self::CpuUser
            | Self::CpuSystem
            | Self::Memory
            | Self::Swap
            | Self::MemoryPressure => "percent",
            Self::TemperatureCores => "celsius",
            Self::MemoryBytes
            | Self::MemoryCache
            | Self::MemoryFree
            | Self::MemoryApps
            | Self::MemoryWired
            | Self::MemoryCompressed
            | Self::SwapBytes => "bytes",
            Self::NetworkRx | Self::NetworkTx | Self::SwapIn | Self::SwapOut => "bytes/s",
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

/// The reader that takes one sample of the machine.
pub struct Sampler {
    system: System,
    networks: Networks,
    /// The totals of the last sample, so that the next one can report a rate.
    last: Option<NetworkTotals>,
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
    /// The numbers that a test states in place of the machine.
    #[cfg(test)]
    pub(crate) memory_override: Option<MemoryNumbers>,
}

/// The bytes that every network card had carried at one moment.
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
            networks: Networks::new_with_refreshed_list(),
            last: None,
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
            memory_override: None,
        }
    }

    /// Returns the totals of the last sample.
    pub fn totals(&self) -> Totals {
        self.totals
    }

    /// Reads the ticks of the processor, or the ticks that a test stated.
    fn read_cpu_times(&self) -> Option<CpuTimes> {
        #[cfg(test)]
        if let Some(times) = self.cpu_override {
            return times;
        }
        crate::cpu_times::read()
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

    /// Reads the machine once and adds a sample to each series.
    pub fn sample(&mut self, history: &mut History, at: Timestamp) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks.refresh(true);

        history.push("cpu", at, f64::from(self.system.global_cpu_usage()));
        let times = self.read_cpu_times();
        record_cpu(history, at, times, &mut self.last_cpu);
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

    /// Adds the rate of the network to the store.
    ///
    /// A network card reports a total, and a panel draws a rate. The reader
    /// therefore keeps the total of the last sample, and it divides the
    /// difference by the time between the two samples. The first sample adds
    /// nothing, because one total gives no rate.
    fn sample_network(&mut self, history: &mut History, at: Timestamp) {
        let mut totals = NetworkTotals {
            received: 0,
            transmitted: 0,
        };
        for data in self.networks.values() {
            totals.received = totals.received.saturating_add(data.total_received());
            totals.transmitted = totals.transmitted.saturating_add(data.total_transmitted());
        }

        if let (Some(last), Some(last_at)) = (self.last, self.last_at) {
            let seconds = at.saturating_sub(last_at) as f64 / 1000.0;
            if seconds > 0.0 {
                let rx = totals.received.saturating_sub(last.received) as f64 / seconds;
                let tx = totals.transmitted.saturating_sub(last.transmitted) as f64 / seconds;
                history.push("network.rx", at, rx);
                history.push("network.tx", at, tx);
            }
        }
        self.last = Some(totals);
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
        let labels = Signal::TemperatureCores.series_labels("temperature.core.7");
        assert_eq!(
            labels,
            vec![(CORE_LABEL, "7".to_string())],
            "The label must have the same values as the label of cpu.cores."
        );
        assert_eq!(Signal::TemperatureCores.unit(), "celsius");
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
        let labels = Signal::CpuCores.series_labels("cpu.core.7");
        assert_eq!(
            labels,
            vec![(CORE_LABEL, "7".to_string())],
            "The label must separate one core from another."
        );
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
                signal.series_labels("anything").is_empty(),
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
            assert_eq!(signal.unit(), "bytes");
            assert_eq!(signal.min(), Some(0.0));
            assert_eq!(signal.declared_max(totals), Some(1000.0), "{signal:?}");
            assert_eq!(signal.declared_max(Totals::default()), None);
            assert!(signal.series_labels("x").is_empty());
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
            assert_eq!(signal.unit(), "percent");
            assert_eq!(signal.min(), Some(0.0));
            assert_eq!(signal.declared_max(Totals::default()), Some(100.0));
            assert!(signal.series_labels("x").is_empty());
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
            assert_eq!(signal.unit(), "bytes/s");
            assert_eq!(signal.min(), Some(0.0));
            assert_eq!(signal.declared_max(totals), None);
        }
        assert_eq!(Signal::MemoryPressure.unit(), "percent");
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
}
