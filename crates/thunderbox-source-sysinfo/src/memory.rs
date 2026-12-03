//! The rules that turn the numbers of the memory into layers.
//!
//! The crate `sysinfo` gives the total memory, the memory in use, and the free
//! memory, in bytes. A chart of the memory stacks three layers under the total:
//! the memory in use, the cache, and the free memory. The functions of this
//! module read no machine, so a test gives them made-up numbers.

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

#[cfg(test)]
mod tests {
    use super::*;

    const GI: u64 = 1 << 30;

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
