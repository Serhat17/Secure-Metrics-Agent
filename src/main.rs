//! Secure Metrics Agent - Main Entry Point
//!
//! A comprehensive system monitoring agent with web dashboard and CLI interface.

mod config;
mod metrics;
mod routes;
mod utils;

use anyhow::Result;
use clap::{Parser, Subcommand};
use config::Config;
use log::{error, info};
use metrics::{MetricsCache, MetricsCollector};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::time::{interval, Duration};

#[derive(Parser)]
#[command(name = "secure-metrics-agent")]
#[command(version, about = "System metrics monitoring agent", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the web server
    Serve,
    /// Print current metrics to terminal
    Show,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Serve => serve().await,
        Commands::Show => show().await,
    }
}

/// Start the web server with background metrics collection
async fn serve() -> Result<()> {
    info!("🦀 Starting Secure Metrics Agent v{}", env!("CARGO_PKG_VERSION"));

    // Load configuration
    let config = Config::load();
    info!("Configuration loaded successfully");
    info!("  Server: {}:{}", config.server.host, config.server.port);
    info!("  Refresh interval: {}s", config.metrics.refresh_interval);
    info!("  Cache size: {}", config.metrics.cache_size);

    // Create shared metrics collector
    let collector = MetricsCollector::new(
        config.metrics.cache_size,
        config.monitoring.track_processes,
        config.monitoring.top_processes,
        config.monitoring.track_disk,
        config.monitoring.track_network,
    );
    let cache: MetricsCache = Arc::new(Mutex::new(collector));

    // Collect initial metrics
    {
        let mut collector = cache.lock().await;
        match collector.collect() {
            Ok(_) => info!("Initial metrics collected successfully"),
            Err(e) => error!("Failed to collect initial metrics: {}", e),
        }
    }

    // Start background metrics updater
    let cache_clone = cache.clone();
    let refresh_interval = config.metrics.refresh_interval;
    tokio::spawn(async move {
        background_updater(cache_clone, refresh_interval).await;
    });

    // Build routes
    let api_routes = routes::routes(cache, config.clone());

    // Start server
    let addr = (
        config.server.host.parse::<std::net::IpAddr>()
            .unwrap_or_else(|_| std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1))),
        config.server.port,
    );

    info!("");
    info!("✨ Server running on http://{}:{}", addr.0, addr.1);
    info!("");
    info!("📡 Available endpoints:");
    info!("  GET  /                  - Web dashboard");
    info!("  GET  /metrics           - Current system metrics (JSON)");
    info!("  GET  /health            - Health check");
    info!("  GET  /processes         - Top processes");
    info!("  GET  /disk              - Disk usage");
    info!("  GET  /network           - Network statistics");
    info!("  GET  /export/json       - Export all metrics (JSON)");
    info!("  GET  /export/csv        - Export metrics (CSV)");
    info!("  GET  /metrics_plain     - Prometheus format");
    info!("  GET  /selftest          - System diagnostics");
    info!("");
    info!("Press Ctrl+C to stop the server");

    warp::serve(api_routes).run(addr).await;

    Ok(())
}

/// Background task that updates metrics periodically
async fn background_updater(cache: MetricsCache, interval_seconds: u64) {
    let mut ticker = interval(Duration::from_secs(interval_seconds));
    
    loop {
        ticker.tick().await;
        
        let mut collector = cache.lock().await;
        match collector.collect() {
            Ok(_) => {
                // Metrics collected successfully (silent in background)
            }
            Err(e) => {
                error!("Background metrics collection failed: {}", e);
            }
        }
    }
}

/// Show current metrics in terminal
async fn show() -> Result<()> {
    // Load configuration
    let config = Config::load();

    // Create collector
    let mut collector = MetricsCollector::new(
        1, // Only need one snapshot
        config.monitoring.track_processes,
        config.monitoring.top_processes,
        config.monitoring.track_disk,
        config.monitoring.track_network,
    );

    // Collect metrics
    println!("\n🦀 Secure Metrics Agent v{}", env!("CARGO_PKG_VERSION"));
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

    match collector.collect() {
        Ok(metrics) => {
            println!("\n📊 System Metrics");
            println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
            println!("  Hostname:         {}", metrics.system.hostname);
            println!("  Timestamp:        {}", metrics.timestamp_iso);
            println!("  Uptime:           {}", utils::format_uptime(metrics.system.uptime_seconds));
            println!();
            println!("  CPU Usage:        {:.2}%", metrics.system.cpu_usage);
            println!("  Memory Usage:     {:.2}%", metrics.system.memory_usage_percent);
            println!("  Total Memory:     {}", utils::format_bytes(metrics.system.total_memory));
            println!("  Used Memory:      {}", utils::format_bytes(metrics.system.used_memory));
            println!("  Available Memory: {}", utils::format_bytes(metrics.system.available_memory));

            if let Some(processes) = metrics.processes {
                println!("\n💻 Top {} Processes", processes.len());
                println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
                for (i, proc) in processes.iter().enumerate() {
                    println!("  {}. {} (PID: {})", i + 1, proc.name, proc.pid);
                    println!("     CPU: {:.2}% | Memory: {} ({:.2}%)",
                        proc.cpu_usage,
                        utils::format_bytes(proc.memory),
                        proc.memory_percent
                    );
                }
            }

            if let Some(disk) = metrics.disk {
                println!("\n💾 Disk Usage");
                println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
                println!("  Mount Point:  {}", disk.mount_point);
                println!("  Total Space:  {}", utils::format_bytes(disk.total_space));
                println!("  Used Space:   {}", utils::format_bytes(disk.used_space));
                println!("  Available:    {}", utils::format_bytes(disk.available_space));
                println!("  Usage:        {:.2}%", disk.usage_percent);
            }

            if let Some(network) = metrics.network {
                println!("\n🌐 Network Statistics");
                println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
                println!("  Interfaces:   {}", network.interfaces_count);
                println!("  Received:     {}", utils::format_bytes(network.total_bytes_received));
                println!("  Transmitted:  {}", utils::format_bytes(network.total_bytes_transmitted));
            }

            println!("\n━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");

            Ok(())
        }
        Err(e) => {
            eprintln!("\n❌ Error: Failed to collect metrics: {}\n", e);
            Err(e)
        }
    }
}
