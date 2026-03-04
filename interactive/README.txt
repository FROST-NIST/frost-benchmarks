Interactive benchmarks
======================

The interactive benchmarks can measure time taken to complete the signing
phase, and they can measure network traffic and resident memory usage by one
party.

The protocol takes place between several parties and one coordinator. The
coordinator sends the signing requests to parties, and it relays their messages
to each other.

Compiling
---------

Compile the benchmark binary:

```
cargo build --release
```

Running everything manually
---------------------------

To generate the keys:

    ./target/release/frost-online-benchmark keygen [n] [t]

Where `[n]` is the number of participants and `[t]` is the threshold. This will
generate keys in `temp-keys/`. These are to be supplied to signers on startup.

Each participant is spawned as a separate process. To run the coordinator, use:

    ./target/release/frost-online-benchmark coordinator [subcommand] [t]

Where `[subcommand]` is one of the listed below, and `[t]` is the threshold.
This will create a TCP server listening on localhost port 1337. As soon as t
parties are connected, it will send multiple commands to them to carry out a
signing protocol and will record benchmarks of performance, averaging them over
each party and each run. The result is printed out in CSV format.

The available subcommands to the coordinator are:

* `party-delay` - add varying network delay on each party, and record the
  protocol time from the coordinator POV.

* `coord-delay` - add varying network delay on coordinator, and record the
  protocol time from the party POV.

* `transfer` - record the data received and transmitted to all parties.

* `memory` - record the memory allocated by each party.

To start a party:

    ./target/release/frost-online-benchmark party [key]

Where `[key]` is the path of a key file produced with the `keygen` command. This
will attempt to connect to 127.0.0.1:1337 and will await commands from the
coordinator.


Using a script to automate benchmarks
-------------------------------------

There is a script to run the benchmarks for multiple n-t values. It supports the
same subcommands as the coordinator. The results for each subcommand will be
written into `party-measurements/`, `coordinator-measurements/`,
`network-size.csv`, `max-memory.csv` (given in the order corresponding to
subcommands above).

To run the script you need `runhaskell` provided by `ghc` or `stack`, and you
need its non-base dependencies of `shh` and `async`:

    runhaskell ./run.hs [subcommand]

Or if you have nix (see [install
instructions](https://nix.dev/manual/nix/2.18/installation/installing-binary)),
you can run it directly with:

    ./run.hs [subcommand]

Drawing the graphs
------------------

The graphs are drawn from csv files or directories of csv files produced by
`run.hs` script. To run, as above, you can use nix or runhaskell with `Chart`
and `Chart-cairo` dependencies:

    runhaskell ./draw.hs [target]

Target can be a directory like `party-measurements` or a file like
`network-size.csv`. It will produce the chart in `target.svg`. Since tectonic
cannot embed svgs, these need to be converted to a suitable format with
ImageMagick:

    magick -density 100 target.svg target.pdf
