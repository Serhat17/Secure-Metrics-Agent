//! Utility functions module
//!
//! Helper functions for formatting, conversion, and common operations.

use crate::metrics::SystemMetrics;
use anyhow::Result;
use csv::Writer;

/// Format bytes to human-readable format
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    let mut size = bytes as f64;
    let mut unit_index = 0;

    while size >= 1024.0 && unit_index < UNITS.len() - 1 {
        size /= 1024.0;
        unit_index += 1;
    }

    format!("{:.2} {}", size, UNITS[unit_index])
}

/// Format uptime to human-readable format
pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let minutes = (seconds % 3600) / 60;

    let mut parts = Vec::new();
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 {
        parts.push(format!("{}h", hours));
    }
    if minutes > 0 {
        parts.push(format!("{}m", minutes));
    }

    if parts.is_empty() {
        "< 1m".to_string()
    } else {
        parts.join(" ")
    }
}

/// Convert metrics to CSV format
pub fn metrics_to_csv(metrics: &[SystemMetrics]) -> Result<String> {
    let mut writer = Writer::from_writer(vec![]);

    // Write header
    writer.write_record(&[
        "timestamp",
        "timestamp_iso",
        "hostname",
        "cpu_usage",
        "memory_usage_percent",
        "total_memory",
        "used_memory",
        "uptime_seconds",
    ])?;

    // Write data
    for metric in metrics {
        writer.write_record(&[
            metric.timestamp.to_string(),
            metric.timestamp_iso.clone(),
            metric.system.hostname.clone(),
            format!("{:.2}", metric.system.cpu_usage),
            format!("{:.2}", metric.system.memory_usage_percent),
            metric.system.total_memory.to_string(),
            metric.system.used_memory.to_string(),
            metric.system.uptime_seconds.to_string(),
        ])?;
    }

    writer.flush()?;
    let csv_data = String::from_utf8(writer.into_inner()?)?;
    Ok(csv_data)
}

/// Generate Prometheus-compatible metrics format
pub fn to_prometheus_format(metrics: &SystemMetrics) -> String {
    let mut output = String::new();

    // System metrics
    output.push_str(&format!("# HELP cpu_usage_percent Current CPU usage percentage\n"));
    output.push_str(&format!("# TYPE cpu_usage_percent gauge\n"));
    output.push_str(&format!("cpu_usage_percent {}\n\n", metrics.system.cpu_usage));

    output.push_str(&format!("# HELP memory_usage_percent Current memory usage percentage\n"));
    output.push_str(&format!("# TYPE memory_usage_percent gauge\n"));
    output.push_str(&format!("memory_usage_percent {}\n\n", metrics.system.memory_usage_percent));

    output.push_str(&format!("# HELP memory_total_bytes Total system memory in bytes\n"));
    output.push_str(&format!("# TYPE memory_total_bytes gauge\n"));
    output.push_str(&format!("memory_total_bytes {}\n\n", metrics.system.total_memory));

    output.push_str(&format!("# HELP memory_used_bytes Used system memory in bytes\n"));
    output.push_str(&format!("# TYPE memory_used_bytes gauge\n"));
    output.push_str(&format!("memory_used_bytes {}\n\n", metrics.system.used_memory));

    output.push_str(&format!("# HELP system_uptime_seconds System uptime in seconds\n"));
    output.push_str(&format!("# TYPE system_uptime_seconds counter\n"));
    output.push_str(&format!("system_uptime_seconds {}\n\n", metrics.system.uptime_seconds));

    // Network metrics
    if let Some(ref network) = metrics.network {
        output.push_str(&format!("# HELP network_bytes_received_total Total bytes received\n"));
        output.push_str(&format!("# TYPE network_bytes_received_total counter\n"));
        output.push_str(&format!("network_bytes_received_total {}\n\n", network.total_bytes_received));

        output.push_str(&format!("# HELP network_bytes_transmitted_total Total bytes transmitted\n"));
        output.push_str(&format!("# TYPE network_bytes_transmitted_total counter\n"));
        output.push_str(&format!("network_bytes_transmitted_total {}\n\n", network.total_bytes_transmitted));
    }

    // Disk metrics
    if let Some(ref disk) = metrics.disk {
        output.push_str(&format!("# HELP disk_usage_percent Disk usage percentage\n"));
        output.push_str(&format!("# TYPE disk_usage_percent gauge\n"));
        output.push_str(&format!("disk_usage_percent {}\n\n", disk.usage_percent));

        output.push_str(&format!("# HELP disk_total_bytes Total disk space in bytes\n"));
        output.push_str(&format!("# TYPE disk_total_bytes gauge\n"));
        output.push_str(&format!("disk_total_bytes {}\n", disk.total_space));
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512), "512.00 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(1048576), "1.00 MB");
        assert_eq!(format_bytes(1073741824), "1.00 GB");
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime(30), "< 1m");
        assert_eq!(format_uptime(120), "2m");
        assert_eq!(format_uptime(3600), "1h");
        assert_eq!(format_uptime(90000), "1d 1h");
    }
}
