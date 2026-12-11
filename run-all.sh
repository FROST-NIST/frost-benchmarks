#!/usr/bin/env bash

# Copyright (c) 2027 Nikita Sorokovikov nikita@dfns.co
#
# Permission is hereby granted, free of charge, to any person obtaining a copy of
# this software and associated documentation files (the " Software"), to deal in
# the Software without restriction, including without limitation on the rights to
# use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies
# of the Software, and to permit persons to whom the Software is furnished to do
# so, subject to the following conditions:
#
# The above copyright notice and this permission notice (including the next
# paragraph) shall be included in all copies or substantial portions of the
# Software.
#
# THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
# IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
# FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
# AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
# LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
# OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
# SOFTWARE.

set -e

# Detect dependencies in advance

die() {
    echo "$1"
    exit 1
}
is_executable() {
    command -v "$1" &>/dev/null
}

is_executable cargo || die "'cargo' not found - can't build rust code"
is_executable magick || die "'ImageMagick' not found - can't convert graphs"
# select a haskell runner among available
if is_executable nix-shell; then
    runhaskell() {
        nix-shell "$@"
    }
    echo "Using 'nix' to run haskell"
elif is_executable stack; then
    runhaskell() {
        stack runghc --package=shh --package=async --package=Chart --package=Chart-cairo \
            "$1" -- "${@:2}"
    }
    echo "Using 'stack' to run haskell"
elif is_executable cabal; then
    runhaskell() {
        cabal run "$1" -- "${@:2}"
    }
    echo "Using 'cabal' to run haskell"
else
    die "No way to run haskell: you need either 'nix', 'cabal-install' or 'stack'"
fi

cargo install cargo-criterion
svg_to_pdf() {
    echo "Converting $1 into ${1%.svg}.pdf"
    magick -density 100 "$1" "${1%.svg}.pdf"
}


# Append to this variable for every command that produces a readable result
results=""


pushd non_interactive
echo "====== Running non-interactive benchmarks ======"
cargo criterion --message-format=json | tee results/benchmarks.json
echo "====== Analyzing non-interactive benchmarks ======"
cargo run --bin analyze c5.xlarge results/benchmarks.json
results="$results
- non_interactive/results/aggregate.tex
- non_interactive/results/commit.tex
- non_interactive/results/sign.tex"

# convert the resulting svgs to latex-embeddable pdfs
for file in \
    results/aggregate_nist_all_curves_t10.svg \
    results/aggregate_nist_all_curves_t100.svg \
    results/aggregate_nist_all_curves_t1000.svg \
    results/aggregate_nist-deviant_all_curves_t10.svg \
    results/aggregate_nist-deviant_all_curves_t100.svg \
    results/aggregate_nist-deviant_all_curves_t1000.svg \
    results/commit.svg \
    results/sign_nist_all_curves_t10.svg \
    results/sign_nist_all_curves_t100.svg \
    results/sign_nist_all_curves_t1000.svg; do
        svg_to_pdf $file;
        results="$results
- non_interactive/${file%.svg}.pdf";
done

popd


pushd interactive
echo "====== Running interactive benchmarks ======"
cargo build --release

echo "------ interactive/coordinator-measurements/ ------"
runhaskell run.hs coord-delay
echo "------ interactive/coordinator-measurements-deviate/ ------"
runhaskell run.hs coord-delay --deviate
echo "------ interactive/party-measurements/ ------"
runhaskell run.hs party-delay
echo "------ interactive/network-size.csv ------"
runhaskell run.hs transfer
echo "------ interactive/max-memory.csv ------"
runhaskell run.hs memory

echo "====== Analyzing interactive benchmarks ======"

runhaskell draw.hs coordinator-measurements
results="$results\n- interactive/coordinator-measurements.pdf"
runhaskell draw.hs coordinator-measurements-deviate
results="$results\n- interactive/coordinator-measurements-deviate.pdf"
runhaskell draw.hs party-measurements
results="$results\n- interactive/party-measurements.pdf"
runhaskell draw.hs network-size.csv
results="$results\n- interactive/network-size.pdf"
runhaskell draw.hs max-memory.csv
results="$results\n- interactive/max-memory.pdf"

runhaskell table.hs time > time.tex
results="$results\n- interactive/time.tex"
runhaskell table.hs transfer > network-size.tex
results="$results\n- interactive/network-size.tex"
runhaskell table.hs memory > max-memory.tex
results="$results\n- interactive/max-memory.tex"

popd

echo -e "Done. The results are in:\n$results"
