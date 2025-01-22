use std::collections::BTreeMap;

use anyhow::{bail, Context, Result};
use plotters::prelude::*;

const PALLETE: &[RGBColor] = &[RED, BLUE, MAGENTA, CYAN];

#[derive(serde::Deserialize, Clone, Debug)]
pub struct BenchmarkComplete<Id = String> {
    id: Id,
    mean: Measurement,
}

#[derive(serde::Deserialize, Clone, Debug)]
pub struct Measurement {
    estimate: f64,
    lower_bound: f64,
    upper_bound: f64,
    unit: String,
}

fn parse_completed_benchmarks<'a>(
    raw_json: impl serde_json::de::Read<'a>,
) -> Result<Vec<BenchmarkComplete>> {
    #[derive(serde::Deserialize)]
    pub struct CriterionOut {
        reason: String,
        #[serde(flatten)]
        data: serde_json::Value,
    }

    serde_json::Deserializer::new(raw_json)
        .into_iter::<CriterionOut>()
        .flat_map(|x| match x {
            Ok(out) if out.reason == "benchmark-complete" => {
                Some(serde_json::from_value::<BenchmarkComplete>(out.data))
            }
            Ok(_) => {
                // `reason` isn't what we looking for - just ignore
                None
            }
            Err(err) => Some(Err(err)),
        })
        .collect::<Result<_, _>>()
        .context("parse raw json")
}

fn draw_commit_plot(benchmarks_results: &[BenchmarkComplete]) -> Result<()> {
    eprintln!("Draw commits plot");
    const OUT: &str = "results/commit.svg";

    let mut benchmarks_results = benchmarks_results
        .iter()
        .filter(|res| res.id.starts_with("commit/"))
        .cloned()
        .collect::<Vec<_>>();
    if benchmarks_results.is_empty() {
        eprintln!("- no data, skipping");
        return Ok(());
    }

    let (half_max_error, half_max_error_unit) = calculate_half_max_error(&benchmarks_results)?;

    prettify_units(&mut benchmarks_results)?;

    // Prettify IDs
    for result in &mut benchmarks_results {
        let parts = result.id.split('/').collect::<Vec<_>>();
        assert_eq!(parts[0], "commit");

        let new_id = parts[2].to_owned() + "/" + parts[1];
        result.id = new_id;
    }

    let ids = benchmarks_results
        .iter()
        .map(|res| res.id.clone())
        .collect::<Vec<_>>();

    let all_benchmarks_have_same_unit = benchmarks_results
        .iter()
        .skip(1)
        .all(|res| benchmarks_results[0].mean.unit == res.mean.unit);
    if !all_benchmarks_have_same_unit {
        anyhow::bail!("benchmarks have different units - you need to adjust the code")
    }
    let unit = &benchmarks_results[0].mean.unit;

    let root = SVGBackend::new(OUT, (1280, 960)).into_drawing_area();
    root.fill(&WHITE)?;

    let mut range_y =
        plotters::data::fitting_range(benchmarks_results.iter().map(|r| &r.mean.estimate));
    range_y.start = 0.;

    let mut chart = ChartBuilder::on(&root)
        .x_label_area_size(60)
        .y_label_area_size(60)
        .margin(5)
        .caption(
            format!("Round 1 - Commit, max error ±{half_max_error:.1}{half_max_error_unit}"),
            ("sans-serif", 30.0),
        )
        .build_cartesian_2d(ids.as_slice().into_segmented(), range_y)?;

    chart
        .configure_mesh()
        .disable_x_mesh()
        .bold_line_style(WHITE.mix(0.3))
        .x_desc("Protocol")
        .y_desc(format!("Mean, {unit}"))
        .axis_desc_style(("sans-serif", 25))
        .label_style(("sans-serif", 20))
        .y_label_formatter(&|y| y.to_string())
        .draw()?;

    let data = benchmarks_results
        .iter()
        .map(|res| (&res.id, res.mean.estimate))
        .collect::<Vec<_>>();

    chart.draw_series(
        Histogram::vertical(&chart)
            .style(RED.mix(0.5).filled())
            .data(data),
    )?;

    root.present().context("unable write results to file")
}

fn prettify_units<Id>(results: &mut [BenchmarkComplete<Id>]) -> Result<()> {
    // We expect every result to be in `ns`
    if results.iter().any(|res| res.mean.unit != "ns") {
        anyhow::bail!("mean is not in ns")
    }

    // if every result is more than `1000`, then we can "upgrade" to μs
    for unit in ["μs", "ms"] {
        // if amount of measurements that surpass 1000 are more than 60%, we advance unit
        if results
            .iter()
            .filter(|res| res.mean.estimate > 1000.0)
            .count()
            * 10
            >= results.len() * 6
        {
            results.iter_mut().for_each(|res| {
                res.mean.unit = unit.into();
                res.mean.estimate /= 1000.0;
                res.mean.lower_bound /= 1000.0;
                res.mean.upper_bound /= 1000.0;
            });
        } else {
            break;
        }
    }

    Ok(())
}

fn prettify_unit(time_in_ns: f64) -> (f64, &'static str) {
    let mut time = time_in_ns;
    let mut unit = "ns";
    for next_unit in ["μs", "ms"] {
        if time >= 1000. {
            time /= 1000.;
            unit = next_unit;
        } else {
            break;
        }
    }
    (time, unit)
}

fn calculate_half_max_error<Id>(results: &[BenchmarkComplete<Id>]) -> Result<(f64, &'static str)> {
    if results.iter().any(|res| res.mean.unit != "ns") {
        anyhow::bail!("mean is not in ns");
    }

    let max_error = results
        .iter()
        .map(|res| (res.mean.upper_bound - res.mean.lower_bound).abs())
        .max_by(|a, b| a.total_cmp(b))
        .unwrap();
    let half_max_error = max_error / 2.;
    Ok(prettify_unit(half_max_error))
}

/// Either sign or aggregate id
#[derive(Debug, Clone)]
struct BenchmarkId {
    operation: Operation,
    curve: String,
    t: u32,
    n: u32,
    backend: String,
}
impl std::str::FromStr for BenchmarkId {
    type Err = anyhow::Error;
    fn from_str(id: &str) -> Result<Self> {
        let regex = regex::Regex::new(r"^(\w+?)/([^/]+?)/t(\d+)n(\d+)/([^#]+?)$")
            .context("construct regex")?;
        let captures = regex
            .captures(id)
            .with_context(|| format!("id `{id}` doesn't match regex"))?;
        let (_, [operation, curve, t, n, backend]) = captures.extract();

        Ok(Self {
            operation: match operation {
                "sign" => Operation::Sign,
                "aggregate" => Operation::Aggregate,
                _ => bail!("unknown operation {operation}"),
            },
            curve: curve.to_owned(),
            t: t.parse().context("invalid t")?,
            n: n.parse().context("invalid n")?,
            backend: backend.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Sign,
    Aggregate,
}
impl std::fmt::Display for Operation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if !f.alternate() {
            match self {
                Self::Sign => "sign",
                Self::Aggregate => "aggregate",
            }
        } else {
            match self {
                Self::Sign => "Round 2 - Sign",
                Self::Aggregate => "Signature Aggregation",
            }
        })
    }
}

fn draw_plot(mut results: Vec<BenchmarkComplete<BenchmarkId>>) -> Result<()> {
    let (half_max_error, half_max_error_unit) = calculate_half_max_error(&results)?;

    prettify_units(&mut results)?;

    let operation = results[0].id.operation;
    assert!(results.iter().all(|res| res.id.operation == operation));

    let backend = &results[0].id.backend;

    let fixed_n = results[0].id.n;
    assert!(results.iter().all(|res| res.id.n == fixed_n));

    let min_t = results.iter().map(|r| r.id.t).min().unwrap();
    let max_t = results.iter().map(|r| r.id.t).max().unwrap();

    let unit = &results[0].mean.unit;
    assert!(results.iter().all(|res| res.mean.unit == *unit));

    let out_path = format!("results/{operation}_{backend}_all_curves");
    let out_path = format!("{out_path}_t{max_t}.svg");

    let root = SVGBackend::new(&out_path, (640 * 2, 480 * 2)).into_drawing_area();
    root.fill(&WHITE)?;

    let plot_caption = format!(
        "{operation:#}, t = {min_t}..{max_t}, max error ±{half_max_error:.1}{half_max_error_unit}"
    );
    let range_x = plotters::data::fitting_range(results.iter().map(|res| &res.id.t));
    let mut range_y = plotters::data::fitting_range(results.iter().map(|res| &res.mean.estimate));
    range_y.start = 0.;

    let mut chart = ChartBuilder::on(&root)
        .x_label_area_size(60)
        .y_label_area_size(100)
        .margin(20)
        .caption(plot_caption, ("sans-serif", 30.0))
        .build_cartesian_2d(range_x, range_y)?;

    chart
        .configure_mesh()
        .x_desc("t")
        .y_desc(format!("Mean, {unit}"))
        .axis_desc_style(("sans-serif", 25))
        .label_style(("sans-serif", 20))
        .draw()?;

    // Maps curve name -> [(x, y)]
    let mut data: BTreeMap<&str, Vec<(u32, Measurement)>> = BTreeMap::new();
    for result in &results {
        let curve_data = data.entry(&result.id.curve).or_default();
        let x = result.id.t;
        curve_data.push((x, result.mean.clone()));
    }

    // Sort the `data` so the line above appears first in the list
    let mut data = data.into_iter().collect::<Vec<_>>();
    data.sort_by_cached_key(|(_curve, data)| {
        TotalF64(-data.iter().max_by_key(|(x, _y)| x).unwrap().1.estimate)
    });

    for (i, (backend, data)) in data.iter().enumerate() {
        let color = PALLETE[i];
        chart
            .draw_series(LineSeries::new(
                data.iter().map(|(x, y)| (*x, y.estimate)),
                color,
            ))?
            .label(*backend)
            .legend(move |(x, y)| PathElement::new(vec![(x, y), (x + 20, y)], &color));
    }

    chart
        .configure_series_labels()
        .background_style(&WHITE.mix(0.8))
        .border_style(&BLACK)
        .label_font(("sans-serif", 20))
        .draw()?;

    root.present()?;

    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stdin = std::io::stdin().lock();
    let stdin = serde_json::de::IoRead::new(stdin);

    let parsed_results = parse_completed_benchmarks(stdin).context("parse completed benchmarks")?;

    // Round 1 - Commit
    draw_commit_plot(&parsed_results).context("build commit plot")?;

    // Round 2 and 3 - Sign and Aggregate
    let results = parsed_results
        .iter()
        .filter(|res| res.id.starts_with("sign/") || res.id.starts_with("aggregate"))
        .cloned()
        .map(|res| {
            Ok(BenchmarkComplete::<BenchmarkId> {
                id: res.id.parse()?,
                mean: res.mean,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    for max_t in [Some(10), Some(100), None] {
        for operation in [Operation::Sign, Operation::Aggregate] {
            eprintln!("Draw a plot for {operation:?}");
            assert!(results.iter().all(|res| res.id.n == results[0].id.n));
            let results_subset = results
                .iter()
                .filter(|res| res.id.operation == operation)
                .filter(|res| {
                    if let Some(max_t) = max_t {
                        res.id.t <= max_t
                    } else {
                        true
                    }
                })
                .cloned()
                .collect::<Vec<_>>();
            if results_subset.is_empty() {
                eprintln!("- it's empty — skip it");
                continue;
            }
            draw_plot(results_subset)?;
        }
    }

    // Build tables
    for operation in [Operation::Sign, Operation::Aggregate] {
        let get_time = |curve: &str, t: u32| {
            let mean = &results
                .iter()
                .find(|res| res.id.operation == operation && res.id.curve == curve && res.id.t == t)
                .unwrap()
                .mean;
            let (time, unit) = prettify_unit(mean.estimate);
            let error_ns = (mean.upper_bound - mean.lower_bound) / 2.;
            let (error, error_unit) = prettify_unit(error_ns);
            format!("{time:.1}{unit} ± {error:.1}{error_unit}")
        };

        let mut table = comfy_table::Table::new();
        table
            .load_preset(comfy_table::presets::ASCII_MARKDOWN)
            .set_header(["", "ed25519", "ed448"])
            .add_row([
                "t=2".to_owned(),
                get_time("ed25519", 2),
                get_time("ed448", 2),
            ])
            .add_row([
                "t=10".to_owned(),
                get_time("ed25519", 10),
                get_time("ed448", 10),
            ])
            .add_row([
                "t=100".to_owned(),
                get_time("ed25519", 100),
                get_time("ed448", 100),
            ])
            .add_row([
                "t=1024".to_owned(),
                get_time("ed25519", 1024),
                get_time("ed448", 1024),
            ]);
        eprintln!();
        eprintln!("op = {operation}");
        eprintln!("{table}");
    }

    Ok(())
}

struct TotalF64(f64);

impl std::cmp::PartialEq for TotalF64 {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl std::cmp::Eq for TotalF64 {}
impl std::cmp::PartialOrd for TotalF64 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl std::cmp::Ord for TotalF64 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
