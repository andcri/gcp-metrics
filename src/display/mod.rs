pub(crate) mod nodes;
pub(crate) mod pods;

use crate::cli::Args;

pub(crate) fn print_run_header(args: &Args) {
    println!("Fetching metrics for project: {}", args.project);
    println!("Time window: last {} minutes", args.minutes);
    if let Some(ref pod) = args.pod {
        println!("Pod filter: *{pod}*");
    }
    if let Some(ref ns) = args.namespace {
        println!("Namespace filter: {ns}");
    }
    if let Some(ref c) = args.cluster {
        println!("Cluster filter: {c}");
    }
}
