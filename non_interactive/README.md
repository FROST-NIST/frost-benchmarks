# Non-Interactive Benchmark

## Dependencies

- Install Rust and cargo
- Install cargo-criterion, i.e. `cargo install --version=1.0.0-alpha3 cargo-criterion`
- Install libfontconfig, e.g. `sudo apt install libfontconfig1-dev`

## Running

```
cargo criterion --message-format=json | tee benchmark.json
cargo run < benchmark.json
```

Benchmark data will be written to `benchmark.json` while graphs will be
generated in the `results/` folder.