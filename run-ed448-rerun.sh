#!/usr/bin/env bash

# Reruns the interactive measurements that still need Ed448 data from the
# c5.xlarge server: memory, party-delay, coord-delay and coord-delay --deviate.
# The traffic measurement (network-size.csv) and the non-interactive benchmarks
# already have Ed448 data and are not rerun. Use run-all.sh to run everything.
#
# Usage: ./run-ed448-rerun.sh
#
# The results are written to the usual places under interactive/ and are also
# collected in ed448-rerun-results.tar.gz, laid out like the csv/ directory of
# the submission.

set -euo pipefail
cd "$(dirname "$0")"

die() {
    echo "$1" >&2
    exit 1
}
is_executable() {
    command -v "$1" &>/dev/null
}

is_executable cargo || die "'cargo' not found - can't build rust code"
# select a haskell runner among available
if is_executable nix-shell; then
    run_benchmark() {
        ./run.hs "$@"
    }
    echo "Using 'nix' to run haskell"
elif is_executable stack; then
    run_benchmark() {
        stack runghc --package=shh --package=async run.hs -- "$@"
    }
    echo "Using 'stack' to run haskell"
elif is_executable cabal; then
    run_benchmark() {
        cabal run run.hs -- "$@"
    }
    echo "Using 'cabal' to run haskell"
else
    die "No way to run haskell: you need either 'nix', 'cabal-install' or 'stack'"
fi

# The largest run starts 1000 party processes that all connect to one
# coordinator, so the default limit on open files is too low.
ulimit -n 8192 2>/dev/null || echo "Warning: could not raise the open file limit; large runs may fail"

# The coordinator listens on a fixed port. A process left over from an earlier
# run would make every measurement fail.
if is_executable ss && ss -ltn 2>/dev/null | grep -q ':1337 '; then
    die "Port 1337 is already in use - stop the process that holds the port first"
fi

results=ed448-rerun-results
archive="$PWD/$results.tar.gz"

pushd interactive >/dev/null
cargo build --release

# A failed run must not leave old data behind that looks like a new result
rm -rf coordinator-measurements coordinator-measurements-deviate party-measurements
rm -f max-memory.csv

echo "------ interactive/max-memory.csv ------"
run_benchmark memory
echo "------ interactive/party-measurements/ ------"
run_benchmark party-delay
echo "------ interactive/coordinator-measurements/ ------"
run_benchmark coord-delay
echo "------ interactive/coordinator-measurements-deviate/ ------"
run_benchmark coord-delay --deviate

# Every measurement covers 31 values of t
expected=31
for dir in coordinator-measurements coordinator-measurements-deviate party-measurements; do
    count=$(find "$dir" -name 't=*.csv' -size +0c | wc -l | tr -d ' ')
    [ "$count" -eq "$expected" ] || die "$dir has $count result files, expected $expected"
done
rows=$(($(wc -l < max-memory.csv) - 1))
[ "$rows" -eq "$expected" ] || die "max-memory.csv has $rows rows, expected $expected"

tar -czf "$archive" \
    max-memory.csv \
    coordinator-measurements \
    coordinator-measurements-deviate \
    party-measurements
popd >/dev/null

echo "Done. The results are in interactive/ and in $archive"
echo "To update the submission, unpack the archive inside m1/csv/ and rebuild."
