# Find where the program spends its processor time

The processor time of a program is the sum of its user time and its system
time. `scripts/measure.py` measures the processor time of a whole run. The
script `scripts/profile.py` tells which function of the program uses that
time. [ADR 0193](adr/0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md)
records the decisions of the script.

A profiler is a program that stops another program many times each second and
records the stack of each thread. One such record is a sample. A back-end is
the profiler that the script runs. The script knows three back-ends:

| back-end | systems | the best use |
|---|---|---|
| xctrace | macOS | A program that wakes often for a short time, as thunderbox does. |
| samply | macOS and Linux | The start of the program, which the other two back-ends do not record. |
| perf | Linux | The time of the kernel, with the names of its functions. |

The script starts the program in a pseudo-terminal, which is a terminal that a
program simulates for another program. It sends no key for a stated time, and
it then sends `q` and `y`. It writes Markdown tables to the standard output.
The text at the start of the script states each option and each exit code.

## Build the program

The tables are as good as the names in the build. A release build with the
tables of the source lines gives the name of each inlined function. This
command writes such a build into a folder of its own, so the build of the
workspace stays as it is:

```
CARGO_TARGET_DIR=target/profile \
CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
nix develop -c cargo build --release -p thunderbox
```

A debug build inlines no function, and it adds checks that a release build
does not hold. Its hot functions are therefore not the hot functions of a
release build.

## Keep the files of the machine safe

The built-in dashboard writes a store file of the samples of this machine.
Give it `--no-store`, or give it `--state-dir` with a folder that you can
remove. The script never attaches a back-end to a process that it did not
start.

## Profile on macOS

### With xctrace

xctrace is the command-line tool of Instruments, and Xcode holds it. Accept
the licence of Xcode one time. Then select the Xcode of xctrace with the
variable `DEVELOPER_DIR`, so the selection of the machine stays as it is:

```
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
xcrun xctrace version
```

The second command writes the release of xctrace. It writes a sentence about
the licence when the licence still waits.

This command records the program with the file `dashboards/variables.toml`
for 60 seconds:

```
python3 scripts/profile.py --backend xctrace \
    target/profile/release/thunderbox -- dashboards/variables.toml
```

This command records the built-in dashboard:

```
python3 scripts/profile.py --backend xctrace \
    target/profile/release/thunderbox -- --no-store
```

The template Time Profiler of xctrace sets its own rate, so xctrace takes no
`--rate`. xctrace attaches after the start of the program, so its tables do
not hold the start. xctrace gives a program that it starts no terminal, so the
script starts the program itself.

The script uses the template Time Profiler, and not the template CPU Profiler.
CPU Profiler records no time of a system call, and this program spends a large
part of its processor time in system calls. ADR 0193 gives the measurement.

### With samply

The shell of the flake holds no samply. This command takes samply from the
nixpkgs that `flake.lock` pins:

```
nix shell --inputs-from . nixpkgs#samply -c \
    python3 scripts/profile.py target/profile/release/thunderbox \
    -- dashboards/variables.toml
```

samply on macOS samples a thread that sleeps too. It can give the processor
time of a short wake to the next sample, which waits again. The tables can
then put a large share on a wait call, such as `kevent`. The report writes a
note when more than 10 percent of the processor time has a wait call at the
top. Record again with xctrace when the note shows.

## Profile on Linux

### With perf

perf must match the kernel of the machine. Debian holds it in the package
`linux-perf`, and Ubuntu holds it in the package `linux-tools-generic`. A
user that is not root needs the value 2 or lower in the file
`/proc/sys/kernel/perf_event_paranoid`. The value 2 lets a user record a
process of its own without the functions of the kernel. The value 1 also
records the functions of the kernel. Debian and Ubuntu can set a higher value,
which stops each record of a user that is not root.

```
python3 scripts/profile.py --backend perf \
    target/profile/release/thunderbox -- dashboards/variables.toml
```

perf attaches after the start of the program, as xctrace does. Install the
package of the debug names of the C library, such as `libc6-dbg` of Debian.
The tables then name each function of that library. Without it, a frame of the
library shows as an address, such as `0x7f3a12 in libc.so.6`.

On one Linux machine of the architecture aarch64, perf lost the part of the
stack above a system call of the C library. The total time of each function of
the program that made the call was then too low. samply on the same machine
kept those stacks. Record with both back-ends when a system call takes a large
share.

### With samply

samply needs the value 1 or lower in the file
`/proc/sys/kernel/perf_event_paranoid`. samply checks that value even for the
user root. With a higher value, it writes a sentence about the value and
returns an error.

```
python3 scripts/profile.py --backend samply \
    target/profile/release/thunderbox -- dashboards/variables.toml
```

### In a Linux virtual machine of Colima

Colima runs a Linux virtual machine for containers on macOS. The machine
mounts the home folder, so a checkout under the home folder is visible in a
container. The folder `/tmp` of macOS is not visible there. A build of macOS
does not run in the container, so put the build of Linux in a docker volume.

1. Start the virtual machine, and read the docker context first:

   ```
   docker context show
   colima start
   ```

   `colima start` can select the docker context of Colima. Select the old
   context again at the end.

2. Write this file as `Dockerfile.profile` outside the checkout:

   ```
   FROM rust:1.100.1
   RUN apt-get update && apt-get install -y --no-install-recommends \
       linux-perf python3 binutils procps libc6-dbg \
       && rm -rf /var/lib/apt/lists/*
   RUN cargo install --locked samply@0.13.1
   ```

   The image name follows the release of `rust-toolchain.toml`. The package
   `binutils` holds `c++filt`, which gives the readable name of a function
   of Rust.

3. Build the image and the program. Run each command from the root of the
   checkout:

   ```
   docker build -t thunderbox-profile - < ../Dockerfile.profile
   docker run --rm -v "$PWD":/src:ro -v thunderbox-profile-target:/target \
       -e CARGO_TARGET_DIR=/target \
       -e CARGO_PROFILE_RELEASE_DEBUG=line-tables-only \
       -w /src thunderbox-profile cargo build --locked --release -p thunderbox
   ```

4. Record the program with perf. perf in a container needs the option
   `--privileged` of docker:

   ```
   docker run --rm --privileged -v "$PWD":/src:ro \
       -v thunderbox-profile-target:/target -w /src thunderbox-profile \
       python3 scripts/profile.py --backend perf \
       /target/release/thunderbox -- dashboards/variables.toml
   ```

5. Record the program with samply. The file
   `/proc/sys/kernel/perf_event_paranoid` belongs to the kernel of the
   virtual machine, so a privileged container can write it. This command
   writes the value 1, records, and then writes the old value again:

   ```
   docker run --rm --privileged -v "$PWD":/src:ro \
       -v thunderbox-profile-target:/target -w /src thunderbox-profile \
       sh -c 'old=$(cat /proc/sys/kernel/perf_event_paranoid)
              echo 1 > /proc/sys/kernel/perf_event_paranoid
              python3 scripts/profile.py --backend samply \
                  /target/release/thunderbox -- dashboards/variables.toml
              echo "$old" > /proc/sys/kernel/perf_event_paranoid'
   ```

6. Remove the volume and the image, and stop the virtual machine:

   ```
   docker volume rm thunderbox-profile-target
   docker image rm thunderbox-profile rust:1.100.1
   colima stop
   ```

   Remove the image `rust:1.100.1` only when the list of `docker image ls`
   did not hold it before your work. Then select the old docker context with
   `docker context use`.

## Read the tables

These tables hold made-up numbers. The first table gives the processor time of
the whole run:

| measure | value |
|---|---|
| seconds from the start of the program to the read of its processor time | 60.00 |
| processor time of the program, seconds | 0.600 |
| processor share of the program, percent | 1.00 |
| context switches | 1200 |
| context switches each second | 20.0 |
| processor time in the samples, seconds | 0.580 |
| samples with processor time | 580 |
| percent of the processor time in the samples with a wait call at the top | 1.2 |

The processor share is the processor time over the time of the wall clock. A
context switch is one stop of a thread, so the count measures the wakes. Each
share in the later tables is a share of the processor time in the samples.

The self time of a function is the time of the samples with that function at
the top of the stack:

| rank | function | milliseconds | percent of the processor time in the samples |
|---|---|---|---|
| 1 | `example::draw_frame` | 116.0 | 20.0 |
| 2 | `example::read_size` | 58.0 | 10.0 |

The total time of a function also holds the time of each function that it
calls. The first rows of that table hold the functions that start each thread,
so give `--top 40` to see further down. The report then gives the same two
tables for each name of a thread.

The script writes a short name of each function. It removes each list of
generic arguments, such as `<T>`, and the hash of each crate. Give
`--full-names` to keep the lists. A closure keeps the name `{closure#0}` that
the tables of the source lines give it. Two different closures can therefore
share one row.

## Make a picture of the stacks

The option `--folded FILE` writes one line for each stack, with its processor
time in microseconds. `inferno-flamegraph` turns that file into a picture:

```
python3 scripts/profile.py --backend xctrace --folded stacks.folded \
    target/profile/release/thunderbox -- dashboards/variables.toml
nix shell --inputs-from . nixpkgs#inferno -c \
    inferno-flamegraph stacks.folded > stacks.svg
```

The option `--keep DIR` keeps the files of the back-end in `DIR`. A person can
then open the profile of samply with `samply load`, or the trace of xctrace in
Instruments.

## Check the script

```
python3 scripts/profile.py --selftest
python3 scripts/mutate.py docs/contributor/mutants/0193-the-script.toml
```

The self test needs no build and no profiler. Section 4 of
[CLAUDE.md](../../CLAUDE.md) runs it with the other checks. The second command
takes each rule out of the script and confirms that the self test fails.
