# ADR 0104: The temperature of a core is its own sensor, or the average of the processor sensors

| field | value |
|---|---|
| Status | Accepted. [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md) replaces the rule for the first query of a temperature, for a store that takes its samples on a clock. |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox-source-sysinfo/src/temperature.rs`, `crates/thunderbox-source-sysinfo/src/sample.rs`, `crates/thunderbox-source-sysinfo/src/lib.rs`, `crates/thunderbox-source-testdata/src/lib.rs` |
| Tests | `each_core_takes_the_sensor_of_its_physical_core`, `a_machine_with_cluster_sensors_gives_each_core_their_average`, `a_machine_with_die_sensors_alone_gives_each_core_their_average`, `a_machine_with_a_driver_sensor_gives_each_core_that_number`, `a_machine_with_no_processor_sensor_gives_each_core_no_number`, `a_core_with_no_sensor_of_its_own_takes_the_average`, `a_sampler_reads_no_sensor_until_a_query_asks_for_one`, `a_query_of_the_cpu_reads_no_sensor`, `a_query_of_the_temperature_reads_the_sensors_and_answers_at_once`, `a_number_that_is_not_a_number_becomes_a_hole_of_the_answer`, `the_physical_core_comes_from_the_file_core_id_of_the_logical_core`, `the_first_read_comes_at_once`, `no_read_comes_before_the_interval_has_passed`, `a_read_comes_when_the_interval_has_passed`, `a_read_comes_when_the_clock_went_back`, `the_numbers_of_the_last_read_repeat_between_two_reads`, `the_sampler_writes_the_last_temperature_again_between_two_reads`, `the_temperature_of_the_cores_has_the_label_and_the_unit_of_a_core`, `the_temperature_of_a_core_moves_slowly` |
| Related | [ADR 0103](0103-a-temperature-has-the-unit-celsius-and-a-panel-writes-it-as-49c.md) |

## Context

The user asked for a grid with one cell for each core, and each cell shows the
temperature of the core. The data source `sysinfo` held no temperature. The
crate `sysinfo` 0.38.4 offers a list of sensors, and each sensor has a label and
a number.

One machine measured the facts. It is a Mac with an M1 Max processor. It has 10
cores and 28 sensors. No label names a core. The processor sensors are
`PMU tdie0` to `PMU tdie10`, and each one reads near 43 degrees. That is 11
sensors for 10 cores, and no text says which sensor belongs to which core. One
read of the sensors took 61 ms, and one sample without the sensors took less
than 1 ms.

The user said how to treat a core that no sensor names. The program btop shows
one average temperature of the processor, and each core takes that number.

## Decision

1. The data source `sysinfo` gains the query `temperature.cores`. It returns
   one series for each core. Each series has the label `core`, with the same
   values as `cpu.cores`, and the unit `celsius`. The store holds a history of
   it, as the store holds one for `cpu.cores`.
2. The rule is the function `core_temperatures`. It reads nothing from the
   machine. It takes the sensors as labels and numbers, and the physical core
   of each core. A core takes the first step that gives it a number:
   1. **The sensor of the core.** The sensor `coretemp Core N` belongs to the
      physical core `N`. A core on that physical core takes the sensor.
   2. **The average of the processor sensors.** These are the sensors that start
      with `pACC` or `eACC`. When none exists, they are the sensors that start
      with `PMU tdie`. When none exists, they are the sensors that start with
      one prefix of the short list: `k10temp`, `zenpower`, `cpu_thermal`, and
      `coretemp Package`.
   3. **No number.** The series holds a hole. A panel shows the symbol `—` for
      a hole.
3. The type `SensorReader` holds each read of the machine, apart from the
   rule. It reads the sensors with the crate `sysinfo`. It learns the physical
   core of each core from the file
   `/sys/devices/system/cpu/cpuN/topology/core_id`. A system with no such file
   gives no physical core, and each core then takes the average.
4. The store holds a hole as `f64::NAN`. The query turns each such value into a
   hole of the answer.
5. The sampler reads the sensors only after a query asked for
   `temperature.cores`. It then reads them one time each 5 seconds. The constant
   `SENSOR_INTERVAL_MS` holds the interval, and no field of the dashboard file
   sets it. A sample in between writes the last temperature again, so the
   history holds a number for each sample. The function `read_is_due` decides
   from the moment of the last read. It also asks for a read when the clock went
   back. The first such query forces a sample and a read, so that its answer
   holds a point. A dashboard with no temperature query never reads a sensor.
6. The data source `testdata` gains the query `temperature.cores`, with the
   label `core`, the unit `celsius`, and values that move slowly between 35 and
   95. The option `series` sets the number of cores. The query `cpu.cores` does
   not exist in `testdata`, so a load series of that data source keeps the label
   `series`.

## What nobody measured

Each fact below is INFERRED. A reader of the source of the crate `sysinfo` 0.38.4
or of a document found it, and no machine measured it.

- The label `coretemp Core N`. The crate builds the label from the name of the
  driver and the label of the sensor. An Intel machine reports `coretemp` and
  `Core N`.
- What `core_id` holds. Two streams of one physical core hold the same
  number. A machine with two processor packages repeats the numbers, and the
  rule then takes the first sensor of that label.
- The names `pACC` and `eACC`. The program btop reads them. This Mac has none.
- Each prefix of the short list:
  - `k10temp` is the driver of an AMD processor;
  - `zenpower` is another driver of an AMD processor;
  - `cpu_thermal` is the sensor of the processor on many boards with an ARM
    processor;
  - `coretemp Package` is the sensor of one whole Intel package.

## Consequences

- On the Mac that measured the rule, each core shows the same number, about
  55 degrees under load, from the average of the 11 `PMU tdie` sensors.
- One read of the sensors took 61 ms on that Mac, against less than 1 ms for a
  sample without it (release build). The mean of 10 samples at a refresh of 1
  second, with 2 reads, fell from 68 ms to between 14 ms and 22 ms.
- A temperature can be 5 seconds old. A chart of it moves in steps.
- The Linux rule ships as it is, marked as not measured. The reference page of
  the data source asks a person with a Linux machine to report the labels of
  the sensors.
- A machine that reports no processor sensor gives a hole for each core. The
  grid then shows the symbol `—` for each core.
- A person who owns a Linux machine can correct the INFERRED facts. Each
  correction changes one constant of `temperature.rs`.

## Designs that the project rejected

- **The sensor `PMU tdie n` for the core `n`.** This is a guess. This Mac has 11
  sensors for 10 cores, and nothing says which sensor sits on which core.
- **A hole on a machine with no core sensor.** The user chose the
  method of btop, and the average shows a number that a person can read.
- **A read at each sample.** One read costs 61 ms. A refresh of 1 second would
  then spend 6 percent of one core on the sensors.
- **A field of the dashboard file for the interval.** Nobody asked for it.
  A constant holds the 5 seconds, and a later change can add a field.
- **A grid of sensors.** One cell for each sensor shows 28 cells on this Mac,
  and most of them are not cores. The user asked for a cell for each core.
