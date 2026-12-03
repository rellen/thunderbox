//! The memory statistics of macOS, as plain numbers, and the rules that turn
//! them into bytes.
//!
//! The module `macos_vm` reads the counts from the kernel, and it is the only
//! module that holds `unsafe` code. This module holds no `unsafe` code, and it
//! compiles on every system, so a test gives it made-up counts. ADR 0148 in
//! `docs/contributor/adr` records the rules.

use crate::kernel::SwapCounters;

/// The counts of one call to `host_statistics64`.
///
/// Each field that counts pages holds a number of pages. The field `page_size`
/// holds the size of one page in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VmCounts {
    /// The size of one page, in bytes.
    pub page_size: u64,
    /// The pages that hold nothing, with the speculative pages.
    pub free: u64,
    /// The pages in the active list.
    pub active: u64,
    /// The pages in the inactive list.
    pub inactive: u64,
    /// The pages that the system read ahead of a request.
    pub speculative: u64,
    /// The pages that the system throttled.
    pub throttled: u64,
    /// The pages that the system must keep in place.
    pub wired: u64,
    /// The pages that the system can drop at once.
    pub purgeable: u64,
    /// The pages that hold the memory of programs, and that no file backs.
    pub internal: u64,
    /// The pages that a file backs.
    pub external: u64,
    /// The pages that the compressor occupies.
    pub compressor: u64,
    /// The pages that the system read from the swap area since the start.
    pub swapins: u64,
    /// The pages that the system wrote to the swap area since the start.
    pub swapouts: u64,
}

/// The categories of the memory that macOS gives, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VmBytes {
    /// The memory of programs: `internal - purgeable`.
    pub apps: u64,
    /// The memory that the system must keep in place.
    pub wired: u64,
    /// The memory that the compressor occupies.
    pub compressed: u64,
    /// The memory that holds data of files: `external + purgeable`.
    pub cache: u64,
}

impl VmCounts {
    /// Returns the categories in bytes.
    ///
    /// The rules follow Activity Monitor. The crate `sysinfo` and the program
    /// `htop` compute the memory of programs as `internal - purgeable`. The cache
    /// is `external + purgeable`, and that rule is INFERRED, because Apple does
    /// not publish the formulas. A count that would go below 0 stays at 0.
    pub fn bytes(&self) -> VmBytes {
        let page = self.page_size;
        VmBytes {
            apps: self
                .internal
                .saturating_sub(self.purgeable)
                .saturating_mul(page),
            wired: self.wired.saturating_mul(page),
            compressed: self.compressor.saturating_mul(page),
            cache: self
                .external
                .saturating_add(self.purgeable)
                .saturating_mul(page),
        }
    }

    /// Returns the memory in use, in bytes: the memory of programs, the wired
    /// memory, and the compressed memory. This is Memory Used of Activity
    /// Monitor.
    pub fn used_bytes(&self) -> u64 {
        let bytes = self.bytes();
        bytes
            .apps
            .saturating_add(bytes.wired)
            .saturating_add(bytes.compressed)
    }

    /// Returns the counters of the swap traffic, in pages.
    pub fn swap_counters(&self) -> SwapCounters {
        SwapCounters {
            pages_in: self.swapins,
            pages_out: self.swapouts,
        }
    }

    /// Returns the sum of the pages that stand in a category of `vm_stat`.
    ///
    /// The sum can be larger than the pages of a virtual machine. The macOS
    /// machine of the workflow of GitHub reported such a sum.
    #[cfg(test)]
    pub fn counted_pages(&self) -> u64 {
        [
            self.free,
            self.active,
            self.inactive,
            self.speculative,
            self.throttled,
            self.wired,
            self.compressor,
        ]
        .iter()
        .fold(0, |sum, pages| sum.saturating_add(*pages))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made-up counts of a machine with pages of 16 KiB.
    fn counts() -> VmCounts {
        VmCounts {
            page_size: 16_384,
            free: 1_000,
            active: 20_000,
            inactive: 15_000,
            speculative: 500,
            throttled: 0,
            wired: 10_000,
            purgeable: 100,
            internal: 30_000,
            external: 5_000,
            compressor: 8_000,
            swapins: 70,
            swapouts: 90,
        }
    }

    #[test]
    fn the_memory_of_programs_is_internal_less_purgeable_in_bytes() {
        assert_eq!(counts().bytes().apps, (30_000 - 100) * 16_384);
    }

    #[test]
    fn the_wired_memory_and_the_compressed_memory_are_their_pages_in_bytes() {
        let bytes = counts().bytes();
        assert_eq!(bytes.wired, 10_000 * 16_384);
        assert_eq!(bytes.compressed, 8_000 * 16_384);
    }

    #[test]
    fn the_cache_is_external_plus_purgeable_in_bytes() {
        assert_eq!(counts().bytes().cache, (5_000 + 100) * 16_384);
    }

    #[test]
    fn the_memory_in_use_is_programs_plus_wired_plus_compressed() {
        assert_eq!(
            counts().used_bytes(),
            (29_900 + 10_000 + 8_000) * 16_384,
            "This is the rule of Activity Monitor."
        );
    }

    #[test]
    fn purgeable_pages_above_internal_pages_leave_zero_for_programs() {
        let odd = VmCounts {
            internal: 10,
            purgeable: 50,
            ..counts()
        };
        assert_eq!(odd.bytes().apps, 0, "A count must not go below 0.");
    }

    #[test]
    fn the_counts_at_the_limits_of_the_number_do_not_panic() {
        let big = VmCounts {
            page_size: u64::MAX,
            free: u64::MAX,
            active: u64::MAX,
            inactive: u64::MAX,
            speculative: u64::MAX,
            throttled: u64::MAX,
            wired: u64::MAX,
            purgeable: u64::MAX,
            internal: u64::MAX,
            external: u64::MAX,
            compressor: u64::MAX,
            swapins: u64::MAX,
            swapouts: u64::MAX,
        };
        let _ = (big.bytes(), big.used_bytes(), big.counted_pages());
    }

    #[test]
    fn the_swap_counters_are_the_swapins_and_the_swapouts() {
        assert_eq!(
            counts().swap_counters(),
            SwapCounters {
                pages_in: 70,
                pages_out: 90
            }
        );
    }

    #[test]
    fn the_counted_pages_add_up_the_categories_of_vm_stat() {
        assert_eq!(
            counts().counted_pages(),
            1_000 + 20_000 + 15_000 + 500 + 10_000 + 8_000
        );
    }
}
