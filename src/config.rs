//! Configuration module for the backtesting engine.
//! Defines all input structures parsed from config.json.

use serde::{Deserialize, Serialize};
use chrono::NaiveDate;

/// Main configuration structure for the backtest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestConfig {
    /// Start date for the backtest period (YYYY-MM-DD)
    pub start_date: String,
    
    /// End date for the backtest period (YYYY-MM-DD)
    pub end_date: String,
    
    /// List of stock symbols to trade
    pub symbols: Vec<String>,
    
    /// Time interval for bars (e.g., "1m", "5m", "15m", "1h", "day")
    pub interval: String,
    
    /// Initial capital for the portfolio
    #[serde(default = "default_capital")]
    pub initial_capital: f64,
    
    /// Strategy-specific parameters
    pub strategy_params: StrategyParams,
}

fn default_capital() -> f64 {
    100_000.0
}

/// Strategy configuration parameters
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyParams {
    /// Strategy type identifier
    pub strategy_type: String,
    
    /// Short moving average window (for MA crossover)
    #[serde(default = "default_short_window")]
    pub short_window: usize,
    
    /// Long moving average window (for MA crossover)
    #[serde(default = "default_long_window")]
    pub long_window: usize,
    
    /// Stop loss percentage (e.g., 0.05 = 5%)
    #[serde(default = "default_stop_loss")]
    pub stop_loss_pct: f64,
    
    /// Take profit percentage (e.g., 0.15 = 15%)
    #[serde(default = "default_take_profit")]
    pub take_profit_pct: f64,
    
    /// Position size as percentage of portfolio (e.g., 0.2 = 20%)
    #[serde(default = "default_position_size")]
    pub position_size_pct: f64,
}

fn default_short_window() -> usize { 10 }
fn default_long_window() -> usize { 30 }
fn default_stop_loss() -> f64 { 0.05 }
fn default_take_profit() -> f64 { 0.15 }
fn default_position_size() -> f64 { 0.2 }

/// Output structure for backtest results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    /// Annualized Sharpe Ratio
    pub sharpe: f64,
    
    /// Total return as percentage (e.g., 10.0 = 10%)
    pub total_return: f64,
    
    /// Composite score: (0.4 * sharpe) + (0.6 * total_return)
    pub score: f64,
    
    /// Total number of trades executed
    pub trades_count: u32,
}

impl BacktestConfig {
    /// Load configuration from a JSON file
    pub fn from_file(path: &str) -> anyhow::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: BacktestConfig = serde_json::from_str(&content)?;
        config.validate()?;
        Ok(config)
    }
    
    /// Validate the configuration
    pub fn validate(&self) -> anyhow::Result<()> {
        // Parse dates to ensure they're valid
        let start = NaiveDate::parse_from_str(&self.start_date, "%Y-%m-%d")
            .map_err(|_| anyhow::anyhow!("Invalid start_date format. Use YYYY-MM-DD"))?;
        let end = NaiveDate::parse_from_str(&self.end_date, "%Y-%m-%d")
            .map_err(|_| anyhow::anyhow!("Invalid end_date format. Use YYYY-MM-DD"))?;
        
        if start >= end {
            anyhow::bail!("start_date must be before end_date");
        }
        
        if self.symbols.is_empty() {
            anyhow::bail!("At least one symbol is required");
        }
        
        if self.initial_capital <= 0.0 {
            anyhow::bail!("initial_capital must be positive");
        }
        
        // Validate strategy params
        if self.strategy_params.short_window >= self.strategy_params.long_window {
            anyhow::bail!("short_window must be less than long_window");
        }
        
        if self.strategy_params.stop_loss_pct <= 0.0 || self.strategy_params.stop_loss_pct >= 1.0 {
            anyhow::bail!("stop_loss_pct must be between 0 and 1");
        }
        
        if self.strategy_params.take_profit_pct <= 0.0 {
            anyhow::bail!("take_profit_pct must be positive");
        }
        
        if self.strategy_params.position_size_pct <= 0.0 || self.strategy_params.position_size_pct > 1.0 {
            anyhow::bail!("position_size_pct must be between 0 and 1");
        }
        
        Ok(())
    }
    
    /// Get parsed start date
    pub fn get_start_date(&self) -> NaiveDate {
        NaiveDate::parse_from_str(&self.start_date, "%Y-%m-%d").unwrap()
    }
    
    /// Get parsed end date
    pub fn get_end_date(&self) -> NaiveDate {
        NaiveDate::parse_from_str(&self.end_date, "%Y-%m-%d").unwrap()
    }
}

impl BacktestResult {
    /// Calculate the composite score
    pub fn calculate_score(sharpe: f64, total_return: f64) -> f64 {
        // Score = (0.4 * Sharpe_Ratio) + (0.6 * Total_Return_Percentage)
        // total_return is already as percentage (e.g., 10.0 for 10%)
        (0.4 * sharpe) + (0.6 * total_return)
    }
    
    /// Create a new BacktestResult with calculated score
    pub fn new(sharpe: f64, total_return: f64, trades_count: u32) -> Self {
        let score = Self::calculate_score(sharpe, total_return);
        Self {
            sharpe,
            total_return,
            score,
            trades_count,
        }
    }
    
    /// Output as JSON string
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }
    
    /// Output as pretty JSON string
    #[allow(dead_code)]
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_score_calculation() {
        // Example: Sharpe = 1.5, Total Return = 10%
        let score = BacktestResult::calculate_score(1.5, 10.0);
        assert!((score - 6.6).abs() < 0.001); // 0.4 * 1.5 + 0.6 * 10.0 = 0.6 + 6.0 = 6.6
    }

    #[test]
    fn test_result_json() {
        let result = BacktestResult::new(1.5, 10.0, 50);
        let json = result.to_json();
        assert!(json.contains("\"sharpe\":1.5"));
        assert!(json.contains("\"total_return\":10.0"));
        assert!(json.contains("\"trades_count\":50"));
    }
}

