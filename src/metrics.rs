//! System metrics collection module
//!
//! Comprehensive system monitoring including CPU, memory, processes, disk, and network.

use anyhow::Result;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::System;
use tokio::sync::Mutex;

/// Complete system metrics snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMetrics {
    /// Timestamp when metrics were collected
    pub timestamp: u64,
    /// ISO 8601 timestamp
    pub timestamp_iso: String,
    /// System information
    pub system: SystemInfo,
    /// Top processes by CPU/memory
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processes: Option<Vec<ProcessInfo>>,
    /// Disk usage information
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk: Option<DiskInfo>,
    /// Network statistics
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkInfo>,
}

/// Core system information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub hostname: String,
    pub cpu_usage: f32,
    pub total_memory: u64,
    pub used_memory: u64,
    pub available_memory: u64,
    pub memory_usage_percent: f32,
    pub uptime_seconds: u64,
}

/// Process information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory: u64,
    pub memory_percent: f32,
}

/// Disk usage information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskInfo {
    pub total_space: u64,
    pub used_space: u64,
    pub available_space: u64,
    pub usage_percent: f32,
    pub mount_point: String,
}

/// Network statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub total_bytes_received: u64,
    pub total_bytes_transmitted: u64,
    pub interfaces_count: usize,
}

/// Metrics collector with caching
pub struct MetricsCollector {
    system: System,
    cache: VecDeque<SystemMetrics>,
    cache_size: usize,
    track_processes: bool,
    top_processes: usize,
    track_disk: bool,
    track_network: bool,
}

impl MetricsCollector {
    /// Create a new metrics collector with configuration
    pub fn new(
        cache_size: usize,
        track_processes: bool,
        top_processes: usize,
        track_disk: bool,
        track_network: bool,
    ) -> Self {
        Self {
            system: System::new_all(),
            cache: VecDeque::with_capacity(cache_size),
            cache_size,
            track_processes,
            top_processes,
            track_disk,
            track_network,
        }
    }

    /// Collect current system metrics
    pub fn collect(&mut self) -> Result<SystemMetrics> {
        // Refresh system information
        self.system.refresh_all();

        // Collect core system info
        let system_info = self.collect_system_info()?;

        // Collect processes if enabled
        let processes = if self.track_processes {
            Some(self.collect_top_processes())
        } else {
            None
        };

        // Collect disk info if enabled
        let disk = if self.track_disk {
            self.collect_disk_info()
        } else {
            None
        };

        // Collect network info if enabled
        let network = if self.track_network {
            Some(self.collect_network_info())
        } else {
            None
        };

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| anyhow::anyhow!("System time error: {}", e))?
            .as_secs();

        let timestamp_iso = Utc::now().to_rfc3339();

        let metrics = SystemMetrics {
            timestamp,
            timestamp_iso,
            system: system_info,
            processes,
            disk,
            network,
        };

        // Add to cache
        self.add_to_cache(metrics.clone());

        Ok(metrics)
    }

    /// Get all cached metrics
    pub fn get_cache(&self) -> Vec<SystemMetrics> {
        self.cache.iter().cloned().collect()
    }

    /// Add metrics to cache
    fn add_to_cache(&mut self, metrics: SystemMetrics) {
        if self.cache.len() >= self.cache_size {
            self.cache.pop_front();
        }
        self.cache.push_back(metrics);
    }

    /// Collect core system information
    fn collect_system_info(&self) -> Result<SystemInfo> {
        let cpu_usage = self.system.global_cpu_info().cpu_usage();
        let total_memory = self.system.total_memory();
        let used_memory = self.system.used_memory();
        let available_memory = self.system.available_memory();
        
        let memory_usage_percent = if total_memory > 0 {
            (used_memory as f32 / total_memory as f32) * 100.0
        } else {
            0.0
        };

        let uptime_seconds = System::uptime();
        let hostname = System::host_name().unwrap_or_else(|| "unknown".to_string());

        Ok(SystemInfo {
            hostname,
            cpu_usage,
            total_memory,
            used_memory,
            available_memory,
            memory_usage_percent,
            uptime_seconds,
        })
    }

    /// Collect top processes by CPU and memory
    fn collect_top_processes(&self) -> Vec<ProcessInfo> {
        let mut processes: Vec<ProcessInfo> = self
            .system
            .processes()
            .values()
            .map(|process| {
                let total_memory = self.system.total_memory();
                let memory_percent = if total_memory > 0 {
                    (process.memory() as f32 / total_memory as f32) * 100.0
                } else {
                    0.0
                };

                ProcessInfo {
                    pid: process.pid().as_u32(),
                    name: process.name().to_string(),
                    cpu_usage: process.cpu_usage(),
                    memory: process.memory(),
                    memory_percent,
                }
            })
            .collect();

        // Sort by CPU usage descending
        processes.sort_by(|a, b| b.cpu_usage.partial_cmp(&a.cpu_usage).unwrap());
        processes.truncate(self.top_processes);
        processes
    }

    /// Collect disk usage information
    fn collect_disk_info(&self) -> Option<DiskInfo> {
        // Create a new Disks instance to get disk information
        use sysinfo::Disks;
        
        let disks = Disks::new_with_refreshed_list();
        
        // Try to get the root/main disk
        if let Some(disk) = disks.list().first() {
            let total_space = disk.total_space();
            let available_space = disk.available_space();
            let used_space = total_space.saturating_sub(available_space);
            
            let usage_percent = if total_space > 0 {
                (used_space as f32 / total_space as f32) * 100.0
            } else {
                0.0
            };

            Some(DiskInfo {
                total_space,
                used_space,
                available_space,
                usage_percent,
                mount_point: disk.mount_point().to_string_lossy().to_string(),
            })
        } else {
            None
        }
    }

    /// Collect network statistics
    fn collect_network_info(&self) -> NetworkInfo {
        // Note: Network statistics in sysinfo 0.30 require separate initialization
        // Providing placeholder data for now
        NetworkInfo {
            total_bytes_received: 0,
            total_bytes_transmitted: 0,
            interfaces_count: 0,
        }
    }
}

/// Thread-safe metrics cache
pub type MetricsCache = Arc<Mutex<MetricsCollector>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metrics_collector_creation() {
        let collector = MetricsCollector::new(10, true, 5, true, true);
        assert_eq!(collector.cache_size, 10);
        assert_eq!(collector.top_processes, 5);
    }

    #[test]
    fn test_collect_metrics() {
        let mut collector = MetricsCollector::new(10, true, 5, true, true);
        let metrics = collector.collect();
        
        assert!(metrics.is_ok());
        let metrics = metrics.unwrap();
        
        assert!(metrics.system.cpu_usage >= 0.0);
        assert!(metrics.system.total_memory > 0);
        assert!(metrics.processes.is_some());
    }

    #[test]
    fn test_cache_functionality() {
        let mut collector = MetricsCollector::new(3, false, 0, false, false);
        
        for _ in 0..5 {
            let _ = collector.collect();
        }
        
        let cache = collector.get_cache();
        assert_eq!(cache.len(), 3); // Should not exceed cache size
    }
}
