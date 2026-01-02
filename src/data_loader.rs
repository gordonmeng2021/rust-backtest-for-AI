//! Data Loader module for fetching and caching market data.
//! Handles Polygon.io API requests and local CSV caching.

use crate::config::BacktestConfig;
use chrono::{NaiveDate, DateTime, Utc};
use colored::Colorize;
use csv::{Reader, Writer};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::Path;

/// OHLCV bar data structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bar {
    /// Timestamp/Date of the bar
    pub date: NaiveDate,
    /// Opening price
    pub open: f64,
    /// Highest price
    pub high: f64,
    /// Lowest price
    pub low: f64,
    /// Closing price
    pub close: f64,
    /// Trading volume
    pub volume: f64,
}

/// Raw bar data from Polygon.io API
#[derive(Debug, Deserialize)]
struct PolygonBar {
    /// Open price
    o: f64,
    /// High price
    h: f64,
    /// Low price
    l: f64,
    /// Close price
    c: f64,
    /// Volume
    v: f64,
    /// Timestamp in milliseconds
    t: i64,
}

/// Polygon.io API response structure
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct PolygonResponse {
    /// Status of the request
    status: Option<String>,
    /// Results array containing bars
    results: Option<Vec<PolygonBar>>,
    /// Next URL for pagination
    #[serde(rename = "next_url")]
    next_url: Option<String>,
    /// Error message if any
    error: Option<String>,
    /// Result count
    #[serde(rename = "resultsCount")]
    results_count: Option<i32>,
}

/// Data loader for fetching and caching market data
pub struct DataLoader {
    api_key: String,
    cache_dir: String,
}

impl DataLoader {
    /// Create a new DataLoader instance
    pub fn new() -> anyhow::Result<Self> {
        dotenv::dotenv().ok();
        
        let api_key = std::env::var("POLYGON_API_KEY")
            .unwrap_or_else(|_| "G871cV6A9lqtfjMolr9Wq2v7gP6Q1dJH".to_string());
        
        let cache_dir = std::env::var("DATA_CACHE_DIR")
            .unwrap_or_else(|_| "data".to_string());
        
        // Ensure cache directory exists
        fs::create_dir_all(&cache_dir)?;
        
        Ok(Self { api_key, cache_dir })
    }
    
    /// Get the cache file path for a symbol and interval
    fn get_cache_path(&self, symbol: &str, interval: &str) -> String {
        format!("{}/{}_{}.csv", self.cache_dir, symbol.to_uppercase(), interval)
    }
    
    /// Check if cached data exists and is valid for the date range
    fn check_cache(&self, symbol: &str, interval: &str, start: NaiveDate, end: NaiveDate) -> Option<Vec<Bar>> {
        let cache_path = self.get_cache_path(symbol, interval);
        
        if !Path::new(&cache_path).exists() {
            return None;
        }
        
        // Try to load cached data
        match self.load_from_csv(&cache_path) {
            Ok(bars) => {
                if bars.is_empty() {
                    return None;
                }
                
                // Check if cached data covers the required range
                // Allow some tolerance for market holidays (up to 7 days)
                let cached_start = bars.first().map(|b| b.date)?;
                let cached_end = bars.last().map(|b| b.date)?;
                
                let start_tolerance = chrono::Duration::days(7);
                let end_tolerance = chrono::Duration::days(7);
                
                // Cache is valid if it covers approximately the requested range
                if cached_start <= start + start_tolerance && cached_end + end_tolerance >= end {
                    // Filter to requested range
                    let filtered: Vec<Bar> = bars
                        .into_iter()
                        .filter(|b| b.date >= start && b.date <= end)
                        .collect();
                    
                    if !filtered.is_empty() {
                        return Some(filtered);
                    }
                }
                
                None
            }
            Err(_) => None,
        }
    }
    
    /// Load bars from a CSV file
    fn load_from_csv(&self, path: &str) -> anyhow::Result<Vec<Bar>> {
        let file = File::open(path)?;
        let mut reader = Reader::from_reader(file);
        let mut bars = Vec::new();
        
        for result in reader.records() {
            let record = result?;
            if record.len() >= 6 {
                let bar = Bar {
                    date: NaiveDate::parse_from_str(&record[0], "%Y-%m-%d")?,
                    open: record[1].parse()?,
                    high: record[2].parse()?,
                    low: record[3].parse()?,
                    close: record[4].parse()?,
                    volume: record[5].parse()?,
                };
                bars.push(bar);
            }
        }
        
        // Sort by date
        bars.sort_by(|a, b| a.date.cmp(&b.date));
        
        Ok(bars)
    }
    
    /// Save bars to a CSV file
    fn save_to_csv(&self, path: &str, bars: &[Bar]) -> anyhow::Result<()> {
        let file = File::create(path)?;
        let mut writer = Writer::from_writer(file);
        
        // Write header
        writer.write_record(["Date", "Open", "High", "Low", "Close", "Volume"])?;
        
        // Write data
        for bar in bars {
            writer.write_record([
                bar.date.format("%Y-%m-%d").to_string(),
                bar.open.to_string(),
                bar.high.to_string(),
                bar.low.to_string(),
                bar.close.to_string(),
                bar.volume.to_string(),
            ])?;
        }
        
        writer.flush()?;
        Ok(())
    }
    
    /// Convert interval string to Polygon.io timespan format
    fn get_polygon_timespan(&self, interval: &str) -> (&str, i32) {
        match interval {
            "1m" => ("minute", 1),
            "5m" => ("minute", 5),
            "15m" => ("minute", 15),
            "30m" => ("minute", 30),
            "1h" | "hour" => ("hour", 1),
            "4h" => ("hour", 4),
            "day" | "1d" => ("day", 1),
            "week" | "1w" => ("week", 1),
            "month" | "1M" => ("month", 1),
            _ => ("day", 1),
        }
    }
    
    /// Fetch data from Polygon.io API
    fn fetch_from_polygon(&self, symbol: &str, interval: &str, start: NaiveDate, end: NaiveDate) -> anyhow::Result<Vec<Bar>> {
        let (timespan, multiplier) = self.get_polygon_timespan(interval);
        
        // Format dates for API
        let start_str = start.format("%Y-%m-%d").to_string();
        let end_str = end.format("%Y-%m-%d").to_string();
        
        // Build API URL
        let url = format!(
            "https://api.polygon.io/v2/aggs/ticker/{}/range/{}/{}/{}/{}?adjusted=true&sort=asc&limit=50000&apiKey={}",
            symbol.to_uppercase(),
            multiplier,
            timespan,
            start_str,
            end_str,
            self.api_key
        );
        
        println!("  {} Fetching {} from Polygon.io...", "→".cyan(), symbol.yellow());
        
        // Make blocking request
        let response: PolygonResponse = reqwest::blocking::get(&url)?
            .json()?;
        
        // Check for errors
        if let Some(error) = response.error {
            anyhow::bail!("Polygon API error: {}", error);
        }
        
        // Parse results
        let polygon_bars = response.results.unwrap_or_default();
        
        if polygon_bars.is_empty() {
            println!("  {} No data returned for {}", "⚠".yellow(), symbol);
            return Ok(Vec::new());
        }
        
        // Convert to our Bar format
        let bars: Vec<Bar> = polygon_bars
            .into_iter()
            .map(|pb| {
                // Convert timestamp from milliseconds to date
                let datetime = DateTime::<Utc>::from_timestamp_millis(pb.t)
                    .map(|dt| dt.naive_utc())
                    .unwrap_or_else(|| DateTime::<Utc>::from_timestamp(0, 0).unwrap().naive_utc());
                
                Bar {
                    date: datetime.date(),
                    open: pb.o,
                    high: pb.h,
                    low: pb.l,
                    close: pb.c,
                    volume: pb.v,
                }
            })
            .collect();
        
        println!("  {} Fetched {} bars for {}", "✓".green(), bars.len(), symbol);
        
        Ok(bars)
    }
    
    /// Load data for a single symbol (with caching)
    pub fn load_symbol(&self, symbol: &str, interval: &str, start: NaiveDate, end: NaiveDate) -> anyhow::Result<Vec<Bar>> {
        // Check cache first
        if let Some(cached_bars) = self.check_cache(symbol, interval, start, end) {
            println!("  {} Loaded {} bars for {} from cache", "✓".green(), cached_bars.len(), symbol.yellow());
            return Ok(cached_bars);
        }
        
        // Fetch from API
        let bars = self.fetch_from_polygon(symbol, interval, start, end)?;
        
        if !bars.is_empty() {
            // Save to cache
            let cache_path = self.get_cache_path(symbol, interval);
            self.save_to_csv(&cache_path, &bars)?;
            println!("  {} Cached data to {}", "→".cyan(), cache_path);
        }
        
        // Filter to requested range
        let filtered: Vec<Bar> = bars
            .into_iter()
            .filter(|b| b.date >= start && b.date <= end)
            .collect();
        
        Ok(filtered)
    }
    
    /// Load data for all symbols in the config
    pub fn load_all(&self, config: &BacktestConfig) -> anyhow::Result<HashMap<String, Vec<Bar>>> {
        let start = config.get_start_date();
        let end = config.get_end_date();
        
        println!("\n{}", "📊 Loading Market Data".bright_blue().bold());
        println!("   Date Range: {} to {}", start.to_string().cyan(), end.to_string().cyan());
        println!("   Symbols: {:?}", config.symbols);
        println!("   Interval: {}\n", config.interval);
        
        let mut data: HashMap<String, Vec<Bar>> = HashMap::new();
        
        for symbol in &config.symbols {
            match self.load_symbol(symbol, &config.interval, start, end) {
                Ok(bars) => {
                    if !bars.is_empty() {
                        data.insert(symbol.clone(), bars);
                    } else {
                        println!("  {} No data for {}, skipping", "⚠".yellow(), symbol);
                    }
                }
                Err(e) => {
                    println!("  {} Error loading {}: {}", "✗".red(), symbol, e);
                }
            }
        }
        
        if data.is_empty() {
            anyhow::bail!("No data loaded for any symbol");
        }
        
        println!("\n  {} Loaded data for {} symbols", "✓".green().bold(), data.len());
        
        Ok(data)
    }
}

impl Default for DataLoader {
    fn default() -> Self {
        Self::new().expect("Failed to create DataLoader")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_path() {
        let loader = DataLoader {
            api_key: "test".to_string(),
            cache_dir: "data".to_string(),
        };
        
        let path = loader.get_cache_path("aapl", "day");
        assert_eq!(path, "data/AAPL_day.csv");
    }

    #[test]
    fn test_polygon_timespan() {
        let loader = DataLoader {
            api_key: "test".to_string(),
            cache_dir: "data".to_string(),
        };
        
        assert_eq!(loader.get_polygon_timespan("1m"), ("minute", 1));
        assert_eq!(loader.get_polygon_timespan("15m"), ("minute", 15));
        assert_eq!(loader.get_polygon_timespan("day"), ("day", 1));
        assert_eq!(loader.get_polygon_timespan("1h"), ("hour", 1));
    }
}

