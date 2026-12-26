# ADR 0224: The sum of the network adds the rate of each interface that two reads hold

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-26 |
| Source | A request of the owner of the project, on 2026-12-26, for the repair of two faults of the network numbers |
| Code | `Sampler::sample_network` and the field `last_each` of `Sampler` in `crates/thunderbox-source-sysinfo/src/sample.rs` |
| Tests | `an_interface_that_leaves_the_list_takes_no_rate_from_the_sum_of_the_others`, `an_interface_that_returns_with_its_totals_gives_the_sum_no_peak`, `a_total_that_goes_back_takes_no_rate_from_the_sum_of_the_others`, `the_first_bytes_of_an_idle_interface_give_its_series_a_rate`, `the_series_of_the_interfaces_add_up_to_the_sum_at_each_sample`, and `each_interface_that_carried_a_byte_gets_a_series_of_its_rate` in `sample.rs`. `a_query_of_the_interfaces_asks_the_collector_for_each_interface` in `crates/thunderbox-source-sysinfo/src/lib.rs`. The file [`0224-network-sum.toml`](../mutants/0224-network-sum.toml) holds the mutants. |
| Related | [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0172](0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md), [ADR 0207](0207-on-macos-the-data-source-sysinfo-reads-the-network-with-its-own-code.md) |

This record replaces the rule of ADR 0169 and ADR 0207 for the sum of the
interfaces. It also replaces the part of rule 13 of ADR 0171 that names the
sample of the first rate. Each other rule of the three records holds.

## Context

The kernel gives two totals for each network interface: the bytes that it
received, and the bytes that it sent. The sampler reads each total one time for
each sample. Two totals and the time between them give a rate.

The sampler had two faults:

- **The sum came from the totals of the whole list.** The sampler added the
  totals of each interface, and it then took the difference of two such sums.
  An interface that left the list took its whole total out of the sum. The sum
  fell, so the rate was 0 while another interface carried data. An interface
  that joined the list with a total added the whole total as one step. The
  chart then showed a peak that no interface carried. ADR 0172 keeps the largest
  sample of a step of time, so a wide window kept that peak.
- **An idle interface had no last totals.** The sampler skipped an interface
  whose two totals were 0 before it kept those totals. The sample of the first
  bytes then had nothing to compare with. The sum held those bytes, and the
  series of the interface did not.

## Decision

The data source `sysinfo` builds `network.rx` and `network.tx` from the rate of
each interface:

1. An interface has a rate when this read and the read before it both hold the
   name of the interface. The rate is the difference of the two totals, divided
   by the time between the two reads.
2. A total that goes back gives the rate 0 for that interface alone.
3. The sum is the sum of those rates.
4. The first read of an interface gives no rate. This rule covers an interface
   that joins the list, and its bytes of before that read reach no sample.
5. An interface that leaves the list loses its last totals, as rule 13 of ADR
   0169 states. Its return is a first read, also when it returns with the
   totals of before.
6. The sampler keeps the last totals of each interface of the list, also of an
   interface that never carried a byte. Such an interface still gets no series.
7. The sampler keeps the last totals also while no query asks for the
   interfaces. The first sample after the first query of
   `network.rx.interfaces` or `network.tx.interfaces` therefore gives a rate.

The series of the interfaces of one sample thus add up to the sum of that
sample. The rule starts at the first sample after the query of rule 7.

The sum still counts the loopback interface, each tunnel, and each bridge, as
ADR 0169 states.

## Consequences

- The sum misses the bytes that an interface carried before its first read. A
  tunnel that starts between two samples loses the bytes of less than one
  interval of the collection.
- The sum also misses the bytes of an interface that leaves the list for one
  read. The bytes between the read before the gap and the first read after it
  reach no sample.
- A sample of a list that shares no interface with the list before it gives the
  sum 0. A failure of the whole read on macOS gives an empty list, so the sum is
  0 for that sample and for the next one.
- The sampler keeps one name and two totals for each interface on each
  dashboard. It writes no series for them, so the store does not grow.
- An interface appears in the menu of the panel one sample earlier than
  before.
- A store file can hold a false peak that an earlier release wrote. The peak
  leaves the store at the end of the kept time.
- A later change must keep the series and the sum on the same rates.

## Designs that the project rejected

- **The first read of a new interface counts from 0.** The first bytes of a new
  tunnel would then reach the sum. The sampler does not know when an interface
  started. An interface that returns after one failed call would then
  give its whole total as one step, which is the false peak of the context.
- **The last totals of an interface stay after it leaves.** The return would
  then give the bytes of several intervals as the rate of one interval. A
  correct rate would need a moment of its own for each interface. A new interface can also
  take the name of an old one, and its totals then say nothing about the old
  totals. The sampler would also keep the name of each interface that ever
  existed.
- **The series of an idle interface holds the value 0.** Many virtual
  interfaces never carry a byte. Each would then take a row in the menu of the
  groups, and rule 10 of ADR 0169 keeps them out.
