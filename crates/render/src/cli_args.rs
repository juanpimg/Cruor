//! CLI argument parsing for the `render` binary (split from `main.rs`
//! for the per-file size cap).

use std::path::PathBuf;

use crate::{
    Args, CliError, DEFAULT_HEIGHT, DEFAULT_WIDTH, ExecutionProfile, ScriptBudgetProfile, USAGE,
};

pub(crate) fn parse_args(args: impl Iterator<Item = String>) -> Result<Args, CliError> {
    let mut positionals: Vec<String> = Vec::new();
    let mut width = DEFAULT_WIDTH;
    let mut height = DEFAULT_HEIGHT;
    let mut base = None;
    let mut no_network = false;
    let mut sw_offline = false;
    let mut no_scripting = false;
    let mut system_fonts = false;
    let mut cookies = false;
    let mut origin = None;
    let mut json = false;
    let mut max_image_dim = None;
    let mut time_ms = None;
    let mut script_budget = ScriptBudgetProfile::Real;
    let mut max_script_bytes: Option<usize> = None;
    let mut parallel_threads: Option<usize> = None;
    let mut color_scheme = "light".to_string();
    // Sequential execution is the default: on 2-vCPU hosts the parallel
    // cascade/paint profile measured slower than deterministic (paired A/B),
    // while producing byte-identical output. `--profile performance` opts in.
    let mut execution_profile = ExecutionProfile::Deterministic;
    let mut profile_explicit = false;
    let mut args = args;
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "--no-network" => no_network = true,
            "--sw-offline" => sw_offline = true,
            "--no-scripting" => no_scripting = true,
            "--system-fonts" => system_fonts = true,
            "--color-scheme" => {
                let value = args.next().ok_or_else(|| {
                    CliError::Usage("--color-scheme requires light|dark".to_owned())
                })?;
                color_scheme = match value.as_str() {
                    "light" | "dark" => value,
                    _ => {
                        return Err(CliError::Usage(
                            "unknown --color-scheme value (use light|dark)".to_owned(),
                        ));
                    }
                };
            }
            "--parallel-threads" => {
                let value = args.next().ok_or_else(|| {
                    CliError::Usage("--parallel-threads requires a worker count".to_owned())
                })?;
                let count: usize = value.parse().map_err(|_| {
                    CliError::Usage("--parallel-threads must be a positive worker count".to_owned())
                })?;
                if count == 0 {
                    return Err(CliError::Usage(
                        "--parallel-threads must be a positive worker count".to_owned(),
                    ));
                }
                parallel_threads = Some(count);
            }
            "--max-script-bytes" => {
                let value = args.next().ok_or_else(|| {
                    CliError::Usage("--max-script-bytes requires a byte count".to_owned())
                })?;
                max_script_bytes = Some(value.parse::<usize>().map_err(|_| {
                    CliError::Usage("--max-script-bytes must be a positive byte count".to_owned())
                })?);
            }
            "--script-budget" => {
                let value = args.next().ok_or_else(|| {
                    CliError::Usage("--script-budget requires small|real".to_owned())
                })?;
                script_budget = match value.as_str() {
                    "small" => ScriptBudgetProfile::Small,
                    "real" => ScriptBudgetProfile::Real,
                    other => {
                        return Err(CliError::Usage(format!(
                            "unknown --script-budget profile `{other}` (use small|real)"
                        )));
                    }
                };
            }
            "--profile" => {
                let value = args.next().ok_or_else(|| {
                    CliError::Usage("--profile requires deterministic|performance".to_owned())
                })?;
                execution_profile = match value.as_str() {
                    "deterministic" => ExecutionProfile::Deterministic,
                    "performance" => ExecutionProfile::Performance,
                    other => {
                        return Err(CliError::Usage(format!(
                            "unknown --profile value `{other}` (use deterministic|performance)"
                        )));
                    }
                };
                profile_explicit = true;
            }
            "--cookies" => cookies = true,
            "--origin" => {
                origin = Some(
                    args.next()
                        .ok_or_else(|| CliError::Usage("--origin requires a URL".to_string()))?,
                );
            }
            "--json" => json = true,
            "--max-image-dim" => {
                max_image_dim = Some(parse_dimension(&mut args, "--max-image-dim")?);
            }
            "--time" => {
                let value = args
                    .next()
                    .ok_or_else(|| CliError::Usage("--time requires a number".to_string()))?;
                let parsed: f64 = value
                    .parse()
                    .map_err(|_| CliError::Usage(format!("invalid --time value `{value}`")))?;
                if !parsed.is_finite() {
                    return Err(CliError::Usage(format!("invalid --time value `{value}`")));
                }
                time_ms = Some(parsed);
            }
            "--width" => {
                width = parse_dimension(&mut args, "--width")?;
            }
            "--height" => {
                height = parse_dimension(&mut args, "--height")?;
            }
            "--base" => {
                let value = args
                    .next()
                    .ok_or_else(|| CliError::Usage("--base requires a URL".to_string()))?;
                base = Some(value);
            }
            other if other.starts_with('-') => {
                return Err(CliError::Usage(format!("unknown option `{other}`")));
            }
            other => positionals.push(other.to_string()),
        }
    }
    if positionals.len() != 2 {
        return Err(CliError::Usage(format!(
            "expected <url|file> <out.png>, got {} positional argument(s)",
            positionals.len()
        )));
    }
    let output = PathBuf::from(&positionals[1]);
    Ok(Args {
        input: positionals[0].clone(),
        output,
        width,
        height,
        base,
        no_network,
        sw_offline,
        no_scripting,
        system_fonts,
        cookies,
        origin,
        json,
        script_budget,
        max_script_bytes,
        parallel_threads,
        color_scheme,
        execution_profile,
        profile_explicit,
        max_image_dim,
        time_ms,
    })
}

pub(crate) fn parse_dimension(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<u32, CliError> {
    let value = args
        .next()
        .ok_or_else(|| CliError::Usage(format!("{flag} requires a pixel value")))?;
    value
        .parse::<u32>()
        .map_err(|_| CliError::Usage(format!("invalid {flag} value `{value}`")))
}
