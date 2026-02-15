mod analysis;
mod cli;
mod display;
mod fmt;
mod gcp;
mod model;
mod stats;

use anyhow::Result;
use clap::Parser;
use google_cloud_monitoring_v3::client::MetricService;

#[tokio::main]
async fn main() -> Result<()> {
    let args = cli::Args::parse();

    display::print_run_header(&args);

    let client = MetricService::builder().build().await?;
    let interval = gcp::make_interval(args.minutes)?;

    match args.scope {
        cli::Scope::All => {
            display::nodes::fetch_and_display_nodes(&client, &args, interval.clone()).await?;
            display::pods::fetch_and_display_pods(&client, &args, interval).await?;
        }
        cli::Scope::Node => {
            display::nodes::fetch_and_display_nodes(&client, &args, interval).await?;
        }
        cli::Scope::Pod => {
            display::pods::fetch_and_display_pods(&client, &args, interval).await?;
        }
    }

    Ok(())
}
