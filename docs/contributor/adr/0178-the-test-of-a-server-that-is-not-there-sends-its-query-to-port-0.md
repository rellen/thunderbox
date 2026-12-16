# ADR 0178: The test of a server that is not there sends its query to port 0

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. |
| Code | `crates/thunderbox-source-prometheus/tests/server.rs`, the constants `NO_SERVER` and `NO_SERVER_LIMIT` |
| Tests | `a_server_that_is_not_there_becomes_an_error_of_the_panel` in `crates/thunderbox-source-prometheus/tests/server.rs` |
| Related | [ADR 0064](0064-plain-http-needs-no-ca-file.md), [ADR 0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0175](0175-a-test-fails-when-a-file-of-the-repository-holds-a-line-of-a-conflict-marker.md) |

## Context

A race is a fault in which the result depends on the order of two actions
that run at the same time.

The test `a_server_that_is_not_there_becomes_an_error_of_the_panel` bound
`127.0.0.1:0`, read the port, and dropped the listener. It then sent a query
to that port, and it expected an error. Its comment said: "The port is closed,
because the test drops the listener at once."

`FakeServer::start` in the same file also binds `127.0.0.1:0`. `cargo test`
runs the 13 tests of the file on several threads of one process. The
operating system can give the freed port to the server of another test before
the query arrives. The query then reaches that server, and two tests fail:
this test, and the test that owns the server. The failure of the second test
names a test that has no fault.

## Measurements before the change

Each loop below ran the program of the test file again and again, and it
counted each exit code other than 0. `cargo test -p
thunderbox-source-prometheus --test server --no-run` builds that program in
the `dev` profile.

| platform | runs | failures | failures of the race |
|---|---|---|---|
| Linux aarch64, kernel 6.8, 4 processors, a virtual machine of Colima on macOS, release 1.100.1 | 5,000 | 7 | 7 |
| macOS arm64, release 1.100.1, a pause of 0.1 seconds after each run | 5,000 | 0 | 0 |
| macOS arm64, release 1.100.1, no pause | 5,000 | 414 | 0 |

- The range of free ports of the Linux kernel was 32768 to 60999.
- Each Linux failure held this test and the test
  `a_panel_that_is_half_as_wide_asks_for_half_the_points`, with the text "The
  steps were 2 and 15". This test asks for 160 points over 300 seconds, and
  that request gives the step 2. The query of this test therefore reached the
  server of the narrow panel. The first failure came at run 231, and the last
  at run 2,279.
- The author of the request measured 435 failures in 5,000 runs on Linux
  x86_64, kernel 6.18, with 4 processors. Each failure held this test.
- The loop of macOS with no pause failed for another cause. From run 1,130,
  410 runs could not bind a port at all: `FakeServer::start` panicked with
  "The test must be able to take a port." In the other 4 failures, a server
  of a test received no request. No failure of macOS held the race.
- The cause of those failures is not confirmed. The value of
  `net.inet.tcp.msl` on that Mac is 15,000 milliseconds, so macOS keeps a
  closed port for 30 seconds. Its range of free ports holds 16,384 ports. The
  loop with no pause probably takes ports faster than macOS frees them.
- The two loops of macOS therefore did not show the race. Nobody can say from
  these runs that macOS never shows it.

## Decision

1. The test sends its query to `127.0.0.1:0`. The constant `NO_SERVER` of
   `tests/server.rs` holds that address.
2. A program that binds port 0 receives another free port from the operating
   system. No process of the machine therefore listens on port 0, and that
   includes the process of the test. No server of another test can receive
   the query.
3. The test waits at most 5 seconds for the error, the constant
   `NO_SERVER_LIMIT`. A query that waits longer returns an error of the test,
   and not a wait of 30 seconds.
4. The test still checks that `Prometheus::query` returns an error, and that
   it does not panic. The text of the error stays as it is. Issue #37 records
   a fault of that text.
5. Each later test that needs an address where no server listens uses port 0
   of `127.0.0.1`, as `NO_SERVER` does.

## The answer to each trap

- **A port that the test frees goes back to the operating system at once.**
  The test frees no port. It binds no socket at all.
- **A listener that the test keeps, and never accepts on, does not stop the
  connection.** The test keeps no listener. The probe below measured that
  wait on macOS: no answer came in 5 seconds.
- **A connection to port 0.** The probe below measured it through
  `Prometheus::new` and `Prometheus::query`. On macOS, the error came in 44
  milliseconds. On Linux, the test passed in each of the 5,000 runs below.
- **An address outside the loopback network depends on the network of the
  machine.** The test uses the loopback address alone.
- **A fixed port number can hold a real server on another machine.** Port 0
  can hold no server on any machine.

## Consequences

- The file holds 13 tests, as before.
- The test binds no socket, so it takes no port from the pool of the
  operating system.
- A platform that does not refuse a connection to port 0 at once makes the
  test fail after 5 seconds, with a message that names the cause. Such a
  platform does not make the test wait for the timeout of 30 seconds.
- The loop of a test program on macOS can also fail for another cause. The
  measurements below name it. That cause is not a fault of this test.

## Measurements after the change

| platform | runs | failures |
|---|---|---|
| Linux aarch64, the same virtual machine | 5,000 | 0 |
| macOS arm64, a pause of 0.1 seconds after each run | 5,000 | 0 |

- The whole test file took 0.09 seconds on macOS and 0.23 seconds in the
  virtual machine of Linux.
- Release 1.88.0 passed the 69 tests of `thunderbox-source-prometheus` on
  macOS.

The probe of the three addresses ran through `Prometheus::new` and
`Prometheus::query` on macOS arm64, with a limit of 5 seconds:

| address | result |
|---|---|
| `127.0.0.1:0` | an error after 44 milliseconds |
| a port of a socket that is bound and does not listen | no answer in 5 seconds |
| a port of a listener that never accepts | no answer in 5 seconds |

The check of section 4.3 of `CLAUDE.md`:

| change | result |
|---|---|
| `Prometheus::query` returns an empty answer for an error of the client. | `a_server_that_is_not_there_becomes_an_error_of_the_panel` failed. |
| The old address: bind `127.0.0.1:0`, and drop the listener. | The program of `main` holds that test file. Its loop on Linux failed 7 times in 5,000 runs, as the table before the change states. |

The old loop on Linux failed 7 times in 5,000 runs, and the new loop failed
0 times. A loop with the old rate gives 0 failures in 5,000 runs about once
in 1,100 tries. The rate on this virtual machine is lower than the rate of
the author of the request. A loop of fewer runs therefore proves nothing.

## Designs that the project rejected

- **Bind port 0, read the port, and drop the listener (the form of before).**
  The server of another test can receive the freed port. The measurements
  above give the count of the failures.
- **Bind a socket, and do not call `listen`.** The socket keeps its port, so
  no other test can take it. The probe on macOS sent a query to such a port,
  and no answer came in 5 seconds.
- **Keep a listener, and never accept on it.** The connection opens, and the
  query waits for the timeout of the settings, 30 seconds. The probe on macOS
  received no answer in 5 seconds.
- **An address outside the loopback network, such as an address of a
  documentation range.** The result depends on the network of the machine.
  The sandbox of `nix flake check` holds no network other than the loopback
  address.
- **A fixed port number.** Another program of the machine can listen on it.
