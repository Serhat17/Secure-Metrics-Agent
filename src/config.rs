//! Configuration management module
//!
//! Handles loading and parsing of the application configuration from TOML files.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;

/// Application configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub metrics: MetricsConfig,
    pub theme: ThemeConfig,
    pub monitoring: MonitoringConfig,
}

/// Server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

/// Metrics collection configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsConfig {
    pub refresh_interval: u64,
    pub cache_size: usize,
}

/// UI theme configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub accent_color: String,
    pub dark_mode: bool,
}

/// Monitoring features configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoringConfig {
    pub track_processes: bool,
    pub top_processes: usize,
    pub track_network: bool,
    pub track_disk: bool,
}

impl Config {
    /// Load configuration from a TOML file
    pub fn from_file(path: &str) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("Failed to read config file: {}", path))?;
        
        let config: Config = toml::from_str(&contents)
            .with_context(|| "Failed to parse config file")?;
        
        Ok(config)
    }

    /// Load configuration with fallback to default
    pub fn load() -> Self {
        Self::from_file("config.toml").unwrap_or_else(|e| {
            eprintln!("Warning: Failed to load config.toml: {}. Using defaults.", e);
            Self::default()
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 8080,
            },
            metrics: MetricsConfig {
                refresh_interval: 5,
                cache_size: 10,
            },
            theme: ThemeConfig {
                accent_color: "#00AEEF".to_string(),
                dark_mode: true,
            },
            monitoring: MonitoringConfig {
                track_processes: true,
                top_processes: 5,
                track_network: true,
                track_disk: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.server.port, 8080);
        assert_eq!(config.metrics.refresh_interval, 5);
        assert_eq!(config.monitoring.top_processes, 5);
    }
}
