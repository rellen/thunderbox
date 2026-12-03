//! The rules that turn the numbers of the memory into layers.
//!
//! The crate `sysinfo` gives the total memory, the memory in use, and the free
//! memory, in bytes. A chart of the memory stacks three layers under the total:
//! the memory in use, the cache, and the free memory. The functions of this
//! module read no machine, so a test gives them made-up numbers.
//!
//! The module also holds the parser of the file `/proc/meminfo`. It holds the rule
//! that splits the memory in use into three parts on Linux. ADR 0153 in
//! `docs/contributor/adr` records both.

use crate::sample::MemorySplit;

/// The three layers of the memory, in bytes.
///
/// The three numbers add up to the total that [`layers`] received.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layers {
    /// The memory that the system cannot give to a new program without a cost.
    pub used: u64,
    /// The memory that holds data of files, and that the system can take back.
    pub cache: u64,
    /// The memory that holds nothing.
    pub free: u64,
}

/// Returns the three layers of a memory of `total` bytes.
///
/// The cache is what the memory in use and the free memory leave:
/// `total - used - free`. The two numbers `used` and `free` can together hold
/// more than `total`, because the crate computes them by two separate rules.
/// The cache is then 0, and the function cuts the free memory so that the sum
/// stays equal to `total`. The function never cuts the memory in use, unless
/// that memory alone is larger than `total`.
pub fn layers(total: u64, used: u64, free: u64) -> Layers {
    let used = used.min(total);
    let free = free.min(total - used);
    Layers {
        used,
        cache: total - used - free,
        free,
    }
}

/// Returns the three layers of a memory of `total` bytes, when the system
/// gives the cache.
///
/// The free memory is what the memory in use and the cache leave:
/// `total - used - cache`. The function cuts the memory in use to `total`, and
/// the cache to what the memory in use leaves. The three layers therefore add
/// up to `total`, and no layer is below 0.
pub fn layers_from_cache(total: u64, used: u64, cache: u64) -> Layers {
    let used = used.min(total);
    let cache = cache.min(total - used);
    Layers {
        used,
        cache,
        free: total - used - cache,
    }
}

/// The two numbers of `/proc/meminfo` that split the memory in use, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meminfo {
    /// The memory of programs that no file backs (`AnonPages`).
    pub anon_pages: u64,
    /// The memory that the zswap backend occupies (`Zswap`). It is 0 when the
    /// text holds no such line.
    pub zswap: u64,
}

/// Returns the two numbers of the text of `/proc/meminfo`.
///
/// Each line of the file holds a name, a number, and the unit `kB`, which
/// counts 1024 bytes. The function returns `None` when the text holds no line
/// `AnonPages`, and when a line that it reads holds no whole number of `kB`.
/// A text with no line `Zswap` gives a zswap of 0, because a kernel that
/// holds no zswap writes no such line.
// Only the version of `read_memory` for Linux calls this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn parse_meminfo(text: &str) -> Option<Meminfo> {
    let mut anon_pages = None;
    let mut zswap = None;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let slot = match parts.next() {
            Some("AnonPages:") => &mut anon_pages,
            Some("Zswap:") => &mut zswap,
            _ => continue,
        };
        let number: u64 = parts.next()?.parse().ok()?;
        if parts.next() != Some("kB") {
            return None;
        }
        *slot = Some(number.checked_mul(1024)?);
    }
    Some(Meminfo {
        anon_pages: anon_pages?,
        zswap: zswap.unwrap_or(0),
    })
}

/// Returns the memory in use as three parts that add up to `used`.
///
/// This is the rule for Linux. The programs hold `anon_pages`, and the
/// compressed memory holds `zswap`. The wired memory is what both leave of the
/// memory in use: the kernel, the shared memory, and every other page that the
/// system cannot take back. The function cuts the programs to `used`, and it
/// cuts the compressed memory to what the programs leave. No part is below 0,
/// and no byte stands in two parts.
// Only the version of `read_memory` for Linux calls this function. Its tests run on every system.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn split_of_used(used: u64, anon_pages: u64, zswap: u64) -> MemorySplit {
    let apps = anon_pages.min(used);
    let compressed = zswap.min(used - apps);
    MemorySplit {
        apps,
        wired: used - apps - compressed,
        compressed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GI: u64 = 1 << 30;

    /// The text has the shape of `/proc/meminfo`, and the numbers are made up.
    /// Each number counts kibibytes, and the file writes the unit `kB`.
    const MEMINFO: &str = "MemTotal:       16384000 kB\n\
        MemFree:         1000000 kB\n\
        MemAvailable:    9000000 kB\n\
        AnonPages:       4000000 kB\n\
        Shmem:            300000 kB\n\
        Zswap:            200000 kB\n\
        Zswapped:         600000 kB\n";

    #[test]
    fn the_text_of_meminfo_gives_the_anonymous_pages_and_the_zswap_in_bytes() {
        assert_eq!(
            parse_meminfo(MEMINFO),
            Some(Meminfo {
                anon_pages: 4_000_000 * 1024,
                zswap: 200_000 * 1024
            })
        );
    }

    #[test]
    fn a_text_of_meminfo_with_no_zswap_line_gives_a_zswap_of_zero() {
        let text = "MemTotal: 100 kB\nAnonPages: 40 kB\n";
        assert_eq!(
            parse_meminfo(text),
            Some(Meminfo {
                anon_pages: 40 * 1024,
                zswap: 0
            })
        );
    }

    #[test]
    fn a_text_of_meminfo_with_no_anonymous_pages_gives_nothing() {
        assert_eq!(parse_meminfo("MemTotal: 100 kB\nZswap: 5 kB\n"), None);
        assert_eq!(parse_meminfo(""), None);
    }

    #[test]
    fn a_name_that_only_starts_like_a_line_of_meminfo_is_not_that_line() {
        let text = "AnonHugePages: 99 kB\nZswapped: 77 kB\nAnonPages: 40 kB\n";
        assert_eq!(
            parse_meminfo(text),
            Some(Meminfo {
                anon_pages: 40 * 1024,
                zswap: 0
            }),
            "AnonHugePages and Zswapped are other lines."
        );
    }

    #[test]
    fn a_line_of_meminfo_that_is_not_a_number_gives_nothing() {
        assert_eq!(parse_meminfo("AnonPages: many kB\n"), None);
        assert_eq!(parse_meminfo("AnonPages: 40 kB\nZswap: -5 kB\n"), None);
        assert_eq!(parse_meminfo("AnonPages:\n"), None);
        assert_eq!(
            parse_meminfo("AnonPages: 99999999999999999999999 kB\n"),
            None
        );
    }

    #[test]
    fn the_programs_and_the_compressed_memory_leave_the_rest_of_the_memory_in_use_as_wired() {
        let got = split_of_used(10 * GI, 6 * GI, GI / 2);
        assert_eq!(
            got,
            MemorySplit {
                apps: 6 * GI,
                wired: 10 * GI - 6 * GI - GI / 2,
                compressed: GI / 2
            }
        );
    }

    #[test]
    fn split_of_used_cuts_programs_above_the_memory_in_use_and_leaves_nothing_for_the_other_parts()
    {
        let got = split_of_used(100, 150, 20);
        assert_eq!(
            got,
            MemorySplit {
                apps: 100,
                wired: 0,
                compressed: 0
            },
            "The rest must not go below 0."
        );
    }

    #[test]
    fn split_of_used_cuts_a_zswap_above_what_the_programs_leave() {
        let got = split_of_used(100, 90, 50);
        assert_eq!(
            got,
            MemorySplit {
                apps: 90,
                wired: 0,
                compressed: 10
            }
        );
    }

    #[test]
    fn the_three_parts_add_up_to_the_memory_in_use_for_every_input() {
        let parts = [0, 1, 7, 50, 99, 100, 101, 400, 16 * GI, u64::MAX];
        for used in parts {
            for anon in parts {
                for zswap in parts {
                    let got = split_of_used(used, anon, zswap);
                    assert_eq!(
                        got.apps as u128 + got.wired as u128 + got.compressed as u128,
                        used as u128,
                        "The parts must add up to the memory in use. used {used}, anon {anon}, zswap {zswap}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_free_memory_is_what_the_memory_in_use_and_the_given_cache_leave() {
        assert_eq!(
            layers_from_cache(16 * GI, 6 * GI, 4 * GI),
            Layers {
                used: 6 * GI,
                cache: 4 * GI,
                free: 6 * GI
            }
        );
    }

    #[test]
    fn the_layers_with_a_given_cache_add_up_to_the_total_for_every_input() {
        let parts = [0, 1, 7, 50, 99, 100, 101, 400, 16 * GI, u64::MAX];
        for total in [0, 1, 100, 16 * GI] {
            for used in parts {
                for cache in parts {
                    let got = layers_from_cache(total, used, cache);
                    assert_eq!(
                        got.used + got.cache + got.free,
                        total,
                        "total {total}, used {used}, cache {cache}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_given_cache_above_what_the_memory_in_use_leaves_is_cut() {
        let got = layers_from_cache(100, 90, 50);
        assert_eq!(
            got,
            Layers {
                used: 90,
                cache: 10,
                free: 0
            }
        );
    }

    #[test]
    fn the_cache_is_what_the_memory_in_use_and_the_free_memory_leave() {
        let got = layers(16 * GI, 6 * GI, 4 * GI);
        assert_eq!(
            got,
            Layers {
                used: 6 * GI,
                cache: 6 * GI,
                free: 4 * GI
            },
            "The cache must be total - used - free."
        );
    }

    #[test]
    fn the_three_layers_add_up_to_the_total_for_every_input() {
        let totals = [0, 1, 100, 16 * GI];
        let parts = [0, 1, 7, 50, 99, 100, 101, 400, 16 * GI, 20 * GI, u64::MAX];
        for total in totals {
            for used in parts {
                for free in parts {
                    let got = layers(total, used, free);
                    assert_eq!(
                        got.used + got.cache + got.free,
                        total,
                        "The layers must add up to the total. total {total}, used {used}, free {free}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_cache_below_zero_becomes_zero_and_the_free_memory_is_cut() {
        let got = layers(100, 90, 20);
        assert_eq!(got.cache, 0, "The cache must not be below 0.");
        assert_eq!(got.used, 90, "The function must keep the memory in use.");
        assert_eq!(got.free, 10, "The function must cut the free memory.");
    }

    #[test]
    fn a_memory_in_use_above_the_total_is_cut_to_the_total() {
        let got = layers(100, 120, 5);
        assert_eq!(
            got,
            Layers {
                used: 100,
                cache: 0,
                free: 0
            }
        );
    }

    #[test]
    fn a_machine_with_no_memory_gives_three_empty_layers() {
        assert_eq!(layers(0, 0, 0), Layers::default());
        assert_eq!(layers(0, 5, 5), Layers::default());
    }

    /// The numbers have the shape of a read of a Mac, and they are made up. The
    /// crate gives the free memory as `free - speculative`, so the cache holds
    /// the speculative pages and the pages that stand in no category.
    #[test]
    fn a_set_of_numbers_with_a_small_free_memory_gives_a_large_cache() {
        let got = layers(32 * GI, 26 * GI, GI / 10);
        assert_eq!(got.cache, 32 * GI - 26 * GI - GI / 10);
        assert!(got.cache > 5 * GI);
    }
}
