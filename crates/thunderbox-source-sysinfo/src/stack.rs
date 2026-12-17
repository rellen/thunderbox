//! The stack groups of this data source.
//!
//! A stack group is a set of series that one sample of the machine records
//! together, and whose values a chart can stack. The parts of one group then
//! add up to a whole. The user time and the system time add up to the share
//! of the processor in use. The parts of the memory add up to the total
//! memory. The sum of the parts of one sample never passes that whole.
//!
//! A query of a long range reduces the samples of each step of a
//! [`thunderbox_core::TimeGrid`] to one point ([`crate::history::History::range_until`]).
//! A series in a group takes the values of one sample of each step, and each
//! series of the group takes the same sample. The sum of the parts of a step
//! is then the sum of one sample. ADR 0192 in `docs/contributor/adr` records
//! the rule and the groups.

/// A set of series that one sample records together, and that a chart can
/// stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackGroup {
    /// The name of the group. The messages of the tests name it.
    pub name: &'static str,
    /// The name of each series of the group in the store.
    pub members: &'static [&'static str],
    /// The series whose sum ranks the samples of one step. The sample with
    /// the largest sum gives the point of the step for each member.
    pub ranked_by: &'static [&'static str],
}

/// The stack groups.
///
/// - `cpu`: the user time and the system time. Their sum is the share of the
///   processor in use, and the chart `user+system` of the built-in dashboard
///   stacks them under 100 percent.
/// - `memory`: the three parts of the memory in use, the memory in use, the
///   cache, and the free memory. The chart `ram` of the built-in dashboard
///   stacks the three parts and the cache under the total memory. The memory
///   in use, the cache, and the free memory add up to the total memory in
///   each sample. That sum is the same in each sample, so it cannot rank the
///   samples. The rank is therefore the memory in use plus the cache, which
///   is the memory that is not free. The three parts add up to the memory in
///   use or less, so the rank is never below the sum of the chart `ram`.
///
/// Each other signal is in no group, and it keeps the largest sample of each
/// step by itself. ADR 0192 in `docs/contributor/adr` states why each other
/// signal that one sample records is in no group.
pub const GROUPS: [StackGroup; 2] = [
    StackGroup {
        name: "cpu",
        members: &["cpu.user", "cpu.system"],
        ranked_by: &["cpu.user", "cpu.system"],
    },
    StackGroup {
        name: "memory",
        members: &[
            "memory.apps",
            "memory.wired",
            "memory.compressed",
            "memory.bytes",
            "memory.cache",
            "memory.free",
        ],
        ranked_by: &["memory.bytes", "memory.cache"],
    },
];

/// Returns the position in [`GROUPS`] of the group that holds a series, or
/// `None` for a series in no group.
pub fn group_of(series: &str) -> Option<usize> {
    GROUPS
        .iter()
        .position(|group| group.members.contains(&series))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::Signal;

    #[test]
    fn each_series_of_a_group_is_a_signal_of_this_data_source() {
        for group in GROUPS {
            for name in group.members.iter().chain(group.ranked_by) {
                assert!(
                    Signal::names().contains(name),
                    "The group {} names {name:?}, and no signal has that name.",
                    group.name
                );
            }
        }
    }

    #[test]
    fn each_series_that_ranks_a_group_is_a_member_of_that_group() {
        for group in GROUPS {
            for name in group.ranked_by {
                assert!(
                    group.members.contains(name),
                    "The group {} ranks by {name:?}, which is not a member.",
                    group.name
                );
            }
        }
    }

    #[test]
    fn no_series_is_in_two_groups() {
        let mut seen = Vec::new();
        for group in GROUPS {
            for name in group.members {
                assert!(!seen.contains(name), "{name:?} is in two groups.");
                seen.push(*name);
            }
        }
    }

    #[test]
    fn the_user_time_and_the_system_time_are_in_one_group_and_the_share_of_use_is_in_none() {
        assert_eq!(group_of("cpu.user"), Some(0));
        assert_eq!(group_of("cpu.system"), Some(0));
        assert_eq!(group_of("memory.apps"), Some(1));
        assert_eq!(group_of("memory.cache"), Some(1));
        for alone in ["cpu", "cpu.core.0", "memory", "swap.bytes", "network.rx"] {
            assert_eq!(group_of(alone), None, "{alone} is in no group.");
        }
    }
}
