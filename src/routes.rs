//! HTTP routes module
//!
//! Defines all API endpoints and serves the web dashboard.

use crate::config::Config;
use crate::metrics::MetricsCache;
use crate::utils::{format_bytes, format_uptime, metrics_to_csv, to_prometheus_format};
use log::{error, info};
use std::convert::Infallible;
use warp::http::Response;
use warp::{Filter, Rejection, Reply};

/// Create all application routes
pub fn routes(
    cache: MetricsCache,
    config: Config,
) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    dashboard(config.clone())
        .or(static_files())
        .or(metrics_current(cache.clone()))
        .or(health(cache.clone()))
        .or(processes(cache.clone()))
        .or(disk(cache.clone()))
        .or(network(cache.clone()))
        .or(export_json(cache.clone()))
        .or(export_csv(cache.clone()))
        .or(metrics_plain(cache.clone()))
        .or(selftest(cache.clone()))
}

/// GET / - Dashboard HTML
fn dashboard(config: Config) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path::end()
        .and(warp::get())
        .map(move || {
            info!("Dashboard accessed");
            let html = include_str!("../templates/index.html");
            let html = html.replace("{{ACCENT_COLOR}}", &config.theme.accent_color);
            Response::builder()
                .header("content-type", "text/html; charset=utf-8")
                .body(html)
        })
}

/// Serve static files
fn static_files() -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("static").and(warp::path("style.css")).and(warp::get()).map(|| {
        info!("Serving style.css");
        let css = include_str!("../static/style.css");
        Response::builder()
            .header("content-type", "text/css; charset=utf-8")
            .header("cache-control", "public, max-age=3600")
            .body(css)
    })
}

/// GET /metrics - Current metrics
fn metrics_current(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("metrics")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_metrics_current)
}

/// GET /health - Health check
fn health(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("health")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_health)
}

/// GET /processes - Top processes
fn processes(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("processes")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_processes)
}

/// GET /disk - Disk usage
fn disk(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("disk")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_disk)
}

/// GET /network - Network stats
fn network(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("network")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_network)
}

/// GET /export/json - Export all cached metrics as JSON
fn export_json(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path!("export" / "json")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_export_json)
}

/// GET /export/csv - Export metrics as CSV
fn export_csv(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path!("export" / "csv")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_export_csv)
}

/// GET /metrics_plain - Prometheus-compatible format
fn metrics_plain(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("metrics_plain")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_metrics_plain)
}

/// GET /selftest - System diagnostics
fn selftest(cache: MetricsCache) -> impl Filter<Extract = impl Reply, Error = Rejection> + Clone {
    warp::path("selftest")
        .and(warp::get())
        .and(with_cache(cache))
        .and_then(handle_selftest)
}

/// Inject cache into handlers
fn with_cache(
    cache: MetricsCache,
) -> impl Filter<Extract = (MetricsCache,), Error = Infallible> + Clone {
    warp::any().map(move || cache.clone())
}

// Handler implementations

async fn handle_metrics_current(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /metrics");
    let mut collector = cache.lock().await;
    
    match collector.collect() {
        Ok(metrics) => Ok(warp::reply::json(&metrics)),
        Err(e) => {
            error!("Failed to collect metrics: {}", e);
            Ok(warp::reply::json(&serde_json::json!({
                "error": "Failed to collect metrics",
                "details": e.to_string()
            })))
        }
    }
}

async fn handle_health(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /health");
    let mut collector = cache.lock().await;
    
    match collector.collect() {
        Ok(metrics) => Ok(warp::reply::json(&serde_json::json!({
            "status": "healthy",
            "service": "secure-metrics-agent",
            "version": env!("CARGO_PKG_VERSION"),
            "uptime": format_uptime(metrics.system.uptime_seconds),
            "timestamp": metrics.timestamp_iso,
        }))),
        Err(e) => {
            error!("Health check failed: {}", e);
            Ok(warp::reply::json(&serde_json::json!({
                "status": "unhealthy",
                "error": e.to_string()
            })))
        }
    }
}

async fn handle_processes(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /processes");
    let mut collector = cache.lock().await;
    
    match collector.collect() {
        Ok(metrics) => {
            if let Some(processes) = metrics.processes {
                Ok(warp::reply::json(&serde_json::json!({
                    "timestamp": metrics.timestamp_iso,
                    "processes": processes
                })))
            } else {
                Ok(warp::reply::json(&serde_json::json!({
                    "error": "Process monitoring is disabled"
                })))
            }
        }
        Err(e) => {
            error!("Failed to get processes: {}", e);
            Ok(warp::reply::json(&serde_json::json!({
                "error": "Failed to retrieve processes"
            })))
        }
    }
}

async fn handle_disk(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /disk");
    let mut collector = cache.lock().await;
    
    match collector.collect() {
        Ok(metrics) => {
            if let Some(disk) = metrics.disk {
                Ok(warp::reply::json(&serde_json::json!({
                    "timestamp": metrics.timestamp_iso,
                    "disk": disk,
                    "formatted": {
                        "total": format_bytes(disk.total_space),
                        "used": format_bytes(disk.used_space),
                        "available": format_bytes(disk.available_space)
                    }
                })))
            } else {
                Ok(warp::reply::json(&serde_json::json!({
                    "error": "Disk monitoring is disabled"
                })))
            }
        }
        Err(e) => {
            error!("Failed to get disk info: {}", e);
            Ok(warp::reply::json(&serde_json::json!({
                "error": "Failed to retrieve disk information"
            })))
        }
    }
}

async fn handle_network(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /network");
    let mut collector = cache.lock().await;
    
    match collector.collect() {
        Ok(metrics) => {
            if let Some(network) = metrics.network {
                Ok(warp::reply::json(&serde_json::json!({
                    "timestamp": metrics.timestamp_iso,
                    "network": network,
                    "formatted": {
                        "received": format_bytes(network.total_bytes_received),
                        "transmitted": format_bytes(network.total_bytes_transmitted)
                    }
                })))
            } else {
                Ok(warp::reply::json(&serde_json::json!({
                    "error": "Network monitoring is disabled"
                })))
            }
        }
        Err(e) => {
            error!("Failed to get network info: {}", e);
            Ok(warp::reply::json(&serde_json::json!({
                "error": "Failed to retrieve network information"
            })))
        }
    }
}

async fn handle_export_json(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /export/json");
    let collector = cache.lock().await;
    let all_metrics = collector.get_cache();
    
    Ok(warp::reply::json(&serde_json::json!({
        "export_type": "json",
        "count": all_metrics.len(),
        "metrics": all_metrics
    })))
}

async fn handle_export_csv(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /export/csv");
    let collector = cache.lock().await;
    let all_metrics = collector.get_cache();
    
    match metrics_to_csv(&all_metrics) {
        Ok(csv_data) => {
            Ok(Response::builder()
                .header("content-type", "text/csv")
                .header("content-disposition", "attachment; filename=metrics.csv")
                .body(csv_data)
                .unwrap())
        }
        Err(e) => {
            error!("Failed to generate CSV: {}", e);
            Ok(Response::builder()
                .status(500)
                .body("Failed to generate CSV".to_string())
                .unwrap())
        }
    }
}

async fn handle_metrics_plain(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /metrics_plain");
    let mut collector = cache.lock().await;
    
    match collector.collect() {
        Ok(metrics) => {
            let prometheus_format = to_prometheus_format(&metrics);
            Ok(Response::builder()
                .header("content-type", "text/plain; version=0.0.4")
                .body(prometheus_format)
                .unwrap())
        }
        Err(e) => {
            error!("Failed to generate Prometheus format: {}", e);
            Ok(Response::builder()
                .status(500)
                .body("Failed to generate metrics".to_string())
                .unwrap())
        }
    }
}

async fn handle_selftest(cache: MetricsCache) -> Result<impl Reply, Rejection> {
    info!("GET /selftest");
    let mut collector = cache.lock().await;
    
    let metrics_result = collector.collect();
    let cache_size = collector.get_cache().len();
    
    let (cpu_ok, memory_ok, overall_status) = match metrics_result {
        Ok(ref metrics) => {
            let cpu_ok = metrics.system.cpu_usage < 95.0;
            let memory_ok = metrics.system.memory_usage_percent < 90.0;
            let overall = cpu_ok && memory_ok;
            (cpu_ok, memory_ok, overall)
        }
        Err(_) => (false, false, false),
    };
    
    Ok(warp::reply::json(&serde_json::json!({
        "status": if overall_status { "pass" } else { "warning" },
        "service": "secure-metrics-agent",
        "version": env!("CARGO_PKG_VERSION"),
        "tests": {
            "metrics_collection": metrics_result.is_ok(),
            "cpu_readable": cpu_ok,
            "memory_ok": memory_ok,
            "cache_functional": cache_size > 0,
        },
        "diagnostics": {
            "cache_size": cache_size,
            "timestamp": chrono::Utc::now().to_rfc3339(),
        }
    })))
}
