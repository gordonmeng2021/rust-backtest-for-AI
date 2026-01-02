//! Strategy module defining trading strategy traits and implementations.
//! Implements the 1-2-3 Pipeline: Universe Selection -> Signal -> Risk Management.

use crate::config::StrategyParams;
use crate::data_loader::Bar;
use std::collections::HashMap;

/// Trading signal enumeration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    /// Buy signal
    Buy,
    /// Sell signal
    Sell,
    /// Hold/No action signal
    Hold,
}

/// Position information for risk management
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Position {
    /// Symbol of the position
    pub symbol: String,
    /// Entry price
    pub entry_price: f64,
    /// Number of shares
    pub shares: f64,
    /// Entry date
    pub entry_date: chrono::NaiveDate,
}

/// Risk management action
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RiskAction {
    /// Close position due to stop loss
    StopLoss,
    /// Close position due to take profit
    TakeProfit,
    /// No risk action needed
    None,
}

/// Strategy trait defining the 1-2-3 pipeline
pub trait Strategy: Send + Sync {
    /// Step 1: Universe Selection
    /// Filter which symbols to trade from the available symbols
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String>;
    
    /// Step 2: Signal Generation
    /// Generate a trading signal for a given symbol at the current bar index
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal;
    
    /// Step 3: Risk Management
    /// Check SL/TP levels for an open position
    fn risk_management(&self, position: &Position, current_bar: &Bar, params: &StrategyParams) -> RiskAction;
    
    /// Get strategy name
    fn name(&self) -> &str;
    
    /// Reset internal state
    fn reset(&mut self);
}

/// Moving Average Crossover Strategy
/// Generates buy signals when short MA crosses above long MA,
/// and sell signals when short MA crosses below long MA.
pub struct MovingAverageCrossover {
    /// Short window size for moving average
    short_window: usize,
    /// Long window size for moving average
    long_window: usize,
    /// Track previous MA values for crossover detection
    prev_short_ma: HashMap<String, f64>,
    prev_long_ma: HashMap<String, f64>,
}

impl MovingAverageCrossover {
    /// Create a new MA Crossover strategy
    pub fn new(short_window: usize, long_window: usize) -> Self {
        Self {
            short_window,
            long_window,
            prev_short_ma: HashMap::new(),
            prev_long_ma: HashMap::new(),
        }
    }
    
    /// Create from strategy parameters
    pub fn from_params(params: &StrategyParams) -> Self {
        Self::new(params.short_window, params.long_window)
    }
    
    /// Calculate Simple Moving Average
    fn calculate_sma(prices: &[f64], window: usize) -> Option<f64> {
        if prices.len() < window || window == 0 {
            return None;
        }
        
        let start = prices.len() - window;
        let sum: f64 = prices[start..].iter().sum();
        Some(sum / window as f64)
    }
    
    /// Get closing prices up to a given index
    fn get_close_prices(bars: &[Bar], up_to_index: usize) -> Vec<f64> {
        bars[..=up_to_index.min(bars.len() - 1)]
            .iter()
            .map(|b| b.close)
            .collect()
    }
}

impl Strategy for MovingAverageCrossover {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        // Filter symbols that have enough data for the long window
        symbols
            .iter()
            .filter(|s| {
                data.get(*s)
                    .map(|bars| bars.len() >= self.long_window)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        // Need enough data for long window
        if current_index < self.long_window {
            return Signal::Hold;
        }
        
        // Get prices up to current index
        let prices = Self::get_close_prices(bars, current_index);
        
        // Calculate MAs
        let short_ma = match Self::calculate_sma(&prices, self.short_window) {
            Some(ma) => ma,
            None => return Signal::Hold,
        };
        
        let long_ma = match Self::calculate_sma(&prices, self.long_window) {
            Some(ma) => ma,
            None => return Signal::Hold,
        };
        
        // Get previous MAs
        let prev_short = self.prev_short_ma.get(symbol).copied();
        let prev_long = self.prev_long_ma.get(symbol).copied();
        
        // Update stored MAs
        self.prev_short_ma.insert(symbol.to_string(), short_ma);
        self.prev_long_ma.insert(symbol.to_string(), long_ma);
        
        // Check for crossover
        let signal = match (prev_short, prev_long) {
            (Some(ps), Some(pl)) => {
                // Bullish crossover: short was below long, now above
                if ps <= pl && short_ma > long_ma {
                    Signal::Buy
                }
                // Bearish crossover: short was above long, now below
                else if ps >= pl && short_ma < long_ma {
                    Signal::Sell
                }
                else {
                    Signal::Hold
                }
            }
            _ => Signal::Hold,
        };
        
        signal
    }
    
    fn risk_management(&self, position: &Position, current_bar: &Bar, params: &StrategyParams) -> RiskAction {
        let current_price = current_bar.close;
        let entry_price = position.entry_price;
        
        // Calculate P&L percentage
        let pnl_pct = (current_price - entry_price) / entry_price;
        
        // Check stop loss (negative P&L exceeds threshold)
        if pnl_pct <= -params.stop_loss_pct {
            return RiskAction::StopLoss;
        }
        
        // Check take profit (positive P&L exceeds threshold)
        if pnl_pct >= params.take_profit_pct {
            return RiskAction::TakeProfit;
        }
        
        RiskAction::None
    }
    
    fn name(&self) -> &str {
        "Moving Average Crossover"
    }
    
    fn reset(&mut self) {
        self.prev_short_ma.clear();
        self.prev_long_ma.clear();
    }
}

/// RSI Mean Reversion Strategy (additional strategy option)
pub struct RSIMeanReversion {
    /// RSI period
    period: usize,
    /// Oversold threshold (buy when RSI below this)
    oversold: f64,
    /// Overbought threshold (sell when RSI above this)
    overbought: f64,
    /// Track previous RSI for each symbol
    prev_rsi: HashMap<String, f64>,
}

impl RSIMeanReversion {
    /// Create a new RSI Mean Reversion strategy
    pub fn new(period: usize, oversold: f64, overbought: f64) -> Self {
        Self {
            period,
            oversold,
            overbought,
            prev_rsi: HashMap::new(),
        }
    }
    
    /// Calculate RSI
    fn calculate_rsi(prices: &[f64]) -> Option<f64> {
        if prices.len() < 2 {
            return None;
        }
        
        let mut gains = Vec::new();
        let mut losses = Vec::new();
        
        for i in 1..prices.len() {
            let change = prices[i] - prices[i - 1];
            if change > 0.0 {
                gains.push(change);
                losses.push(0.0);
            } else {
                gains.push(0.0);
                losses.push(-change);
            }
        }
        
        let avg_gain: f64 = gains.iter().sum::<f64>() / gains.len() as f64;
        let avg_loss: f64 = losses.iter().sum::<f64>() / losses.len() as f64;
        
        if avg_loss == 0.0 {
            return Some(100.0);
        }
        
        let rs = avg_gain / avg_loss;
        Some(100.0 - (100.0 / (1.0 + rs)))
    }
}

impl Strategy for RSIMeanReversion {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        symbols
            .iter()
            .filter(|s| {
                data.get(*s)
                    .map(|bars| bars.len() >= self.period + 1)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        if current_index < self.period {
            return Signal::Hold;
        }
        
        let start = current_index.saturating_sub(self.period);
        let prices: Vec<f64> = bars[start..=current_index]
            .iter()
            .map(|b| b.close)
            .collect();
        
        let rsi = match Self::calculate_rsi(&prices) {
            Some(r) => r,
            None => return Signal::Hold,
        };
        
        let prev_rsi = self.prev_rsi.get(symbol).copied();
        self.prev_rsi.insert(symbol.to_string(), rsi);
        
        match prev_rsi {
            Some(prev) => {
                // Buy when RSI crosses above oversold
                if prev <= self.oversold && rsi > self.oversold {
                    Signal::Buy
                }
                // Sell when RSI crosses below overbought
                else if prev >= self.overbought && rsi < self.overbought {
                    Signal::Sell
                }
                else {
                    Signal::Hold
                }
            }
            None => Signal::Hold,
        }
    }
    
    fn risk_management(&self, position: &Position, current_bar: &Bar, params: &StrategyParams) -> RiskAction {
        let pnl_pct = (current_bar.close - position.entry_price) / position.entry_price;
        
        if pnl_pct <= -params.stop_loss_pct {
            RiskAction::StopLoss
        } else if pnl_pct >= params.take_profit_pct {
            RiskAction::TakeProfit
        } else {
            RiskAction::None
        }
    }
    
    fn name(&self) -> &str {
        "RSI Mean Reversion"
    }
    
    fn reset(&mut self) {
        self.prev_rsi.clear();
    }
}

/// Factory function to create strategy from config
pub fn create_strategy(params: &StrategyParams) -> Box<dyn Strategy> {
    match params.strategy_type.as_str() {
        "rsi_mean_reversion" => Box::new(RSIMeanReversion::new(14, 30.0, 70.0)),
        "moving_average_crossover" | _ => Box::new(MovingAverageCrossover::from_params(params)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn create_test_bars(prices: Vec<f64>) -> Vec<Bar> {
        prices
            .into_iter()
            .enumerate()
            .map(|(i, price)| Bar {
                date: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap() + chrono::Duration::days(i as i64),
                open: price,
                high: price * 1.01,
                low: price * 0.99,
                close: price,
                volume: 1000.0,
            })
            .collect()
    }

    #[test]
    fn test_sma_calculation() {
        let prices = vec![10.0, 11.0, 12.0, 13.0, 14.0];
        let sma = MovingAverageCrossover::calculate_sma(&prices, 3);
        assert_eq!(sma, Some(13.0)); // (12 + 13 + 14) / 3
    }

    #[test]
    fn test_risk_management_stop_loss() {
        let strategy = MovingAverageCrossover::new(10, 30);
        let params = StrategyParams {
            strategy_type: "test".to_string(),
            short_window: 10,
            long_window: 30,
            stop_loss_pct: 0.05,
            take_profit_pct: 0.15,
            position_size_pct: 0.2,
        };
        
        let position = Position {
            symbol: "TEST".to_string(),
            entry_price: 100.0,
            shares: 10.0,
            entry_date: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
        };
        
        // Price dropped 6% -> should trigger stop loss
        let bar = Bar {
            date: NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            open: 95.0,
            high: 95.0,
            low: 94.0,
            close: 94.0, // -6%
            volume: 1000.0,
        };
        
        assert_eq!(strategy.risk_management(&position, &bar, &params), RiskAction::StopLoss);
    }

    #[test]
    fn test_risk_management_take_profit() {
        let strategy = MovingAverageCrossover::new(10, 30);
        let params = StrategyParams {
            strategy_type: "test".to_string(),
            short_window: 10,
            long_window: 30,
            stop_loss_pct: 0.05,
            take_profit_pct: 0.15,
            position_size_pct: 0.2,
        };
        
        let position = Position {
            symbol: "TEST".to_string(),
            entry_price: 100.0,
            shares: 10.0,
            entry_date: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
        };
        
        // Price increased 16% -> should trigger take profit
        let bar = Bar {
            date: NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(),
            open: 115.0,
            high: 116.0,
            low: 115.0,
            close: 116.0, // +16%
            volume: 1000.0,
        };
        
        assert_eq!(strategy.risk_management(&position, &bar, &params), RiskAction::TakeProfit);
    }
}

