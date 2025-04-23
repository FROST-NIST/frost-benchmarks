# M4: Interactive benchmarks

## Experimental setting

Interactive benchmarks measure computational resources consumed by multiple
parties when running the FROST protocol reference implementation. The parties
are: `t` parties which carry out the protocol, and the coordinator which sends
control messages to each party and relays the messages between them. All
parties connect to the coordinator and exchange messages in a simple JSON-based
protocol implemnted over a TCP connection.

All interactive benchmarks were done on an Apple MacBook Pro with an M1 Pro
chip, and 32 GiB of RAM.

All parties are ran on a single machine, and networking time is simulated. That
is, either the coordinator or each party adds a fixed delay before sending its
message to simulate the time in flight for the message. In each benchmark only
one side of the conversation adds network delay; this way, this delay can be
considered a "ping", or a delay of the round trip - a delay of the packet in
flight is thus `ping / 2`.

All measurements are parameterized by `t` - amount of parties participating in
signing. Some protocols are parameterized by ping - simulated network delay
added before sending a message.

## Measurements

### Perf1. Memory complexity

We measure maximum memory allocated by each party during the protocol. This
measurement is averaged out over each party over 5 runs.

![Memory complexity on mac](./max-memory-mac.svg)
![Memory complexity on ec2](./max-memory-ec2.svg)

### Perf2. Processing time

See <../non_interactive/ExperimentalEvaluation.md>

### Perf3. Communication complexity

Each party measures the amount of bytes it sent during the protocol, and the
amount of bytes it received. This measurement is summed over each party and
averaged over 5 runs.

![Communication complexity on mac](./network-size-mac.svg)
![Communication complexity on ec2](./network-size-ec2.svg)

### Perf4. Networking time

This was measured in two different ways: add simulated network delay to the
coordinator and measure the time to complete the protocol on each party, or add
simulated network delay to the parties and measure the time to complete the
protocol on the coordinator. In each case, the measurements were averaged out
over five runs, and with multiple parties measuring, they were averaged over
each party. The results didn't differ noticably.

![Networking time](./party-measurements-mac.svg)
![Networking time](./party-measurements-ec2.svg)
![Networking time](./coordinator-measurements-mac.svg)
![Networking time](./coordinator-measurements-ec2.svg)

### Perf5. Round complexity

Round complexity is fixed.

## Analysis

Experiments show that memory complexity is hard to analyze because of the
behaviour of the allocator in the implementation: the allocations are done in
big steps.

Communication complexity measurements show that data size sent is linear in the
amount of parties, which is expected as each message is of fixed length. Since
all messages are broadcasted, the total amount of data received in the system
can be expected to be quadratic in the amount of parties, which is shown in the
benchmark.

Networking time measurements show them to be linear, which is expected from a
protocol with fixed-round structure. They also show that the networking time
dominates computation time.
