//! Backtesting Engine module.
//! Handles the main event loop, portfolio management, and trade execution.

use crate::config::BacktestConfig;
use crate::data_loader::Bar;
use crate::strategy::{create_strategy, Position, RiskAction, Signal, Strategy};
use chrono::NaiveDate;
use colored::Colorize;
use std::collections::HashMap;

/// Trade record for analysis
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Trade {
    /// Symbol traded
    pub symbol: String,
    /// Entry date
    pub entry_date: NaiveDate,
    /// Entry price
    pub entry_price: f64,
    /// Exit date
    pub exit_date: NaiveDate,
    /// Exit price
    pub exit_price: f64,
    /// Number of shares
    pub shares: f64,
    /// Profit/Loss amount
    pub pnl: f64,
    /// Profit/Loss percentage
    pub pnl_pct: f64,
    /// Exit reason
    pub exit_reason: String,
}

/// Portfolio state
#[derive(Debug)]
pub struct Portfolio {
    /// Available cash
    pub cash: f64,
    /// Open positions by symbol
    pub positions: HashMap<String, Position>,
    /// Trade history
    pub trades: Vec<Trade>,
    /// Daily portfolio values for analysis
    pub daily_values: Vec<(NaiveDate, f64)>,
    /// Initial capital
    pub initial_capital: f64,
}

impl Portfolio {
    /// Create a new portfolio with initial capital
    pub fn new(initial_capital: f64) -> Self {
        Self {
            cash: initial_capital,
            positions: HashMap::new(),
            trades: Vec::new(),
            daily_values: Vec::new(),
            initial_capital,
        }
    }
    
    /// Get current portfolio value
    pub fn total_value(&self, current_prices: &HashMap<String, f64>) -> f64 {
        let positions_value: f64 = self.positions
            .iter()
            .map(|(symbol, pos)| {
                current_prices.get(symbol).unwrap_or(&pos.entry_price) * pos.shares
            })
            .sum();
        
        self.cash + positions_value
    }
    
    /// Check if we have an open position for a symbol
    pub fn has_position(&self, symbol: &str) -> bool {
        self.positions.contains_key(symbol)
    }
    
    /// Open a new position
    pub fn open_position(&mut self, symbol: &str, price: f64, shares: f64, date: NaiveDate) {
        let cost = price * shares;
        if self.cash >= cost {
            self.cash -= cost;
            self.positions.insert(symbol.to_string(), Position {
                symbol: symbol.to_string(),
                entry_price: price,
                shares,
                entry_date: date,
            });
        }
    }
    
    /// Close a position and record the trade
    pub fn close_position(&mut self, symbol: &str, price: f64, date: NaiveDate, reason: &str) -> Option<Trade> {
        if let Some(position) = self.positions.remove(symbol) {
            let proceeds = price * position.shares;
            self.cash += proceeds;
            
            let pnl = proceeds - (position.entry_price * position.shares);
            let pnl_pct = (price - position.entry_price) / position.entry_price * 100.0;
            
            let trade = Trade {
                symbol: symbol.to_string(),
                entry_date: position.entry_date,
                entry_price: position.entry_price,
                exit_date: date,
                exit_price: price,
                shares: position.shares,
                pnl,
                pnl_pct,
                exit_reason: reason.to_string(),
            };
            
            self.trades.push(trade.clone());
            return Some(trade);
        }
        None
    }
    
    /// Record daily portfolio value
    pub fn record_daily_value(&mut self, date: NaiveDate, current_prices: &HashMap<String, f64>) {
        let value = self.total_value(current_prices);
        self.daily_values.push((date, value));
    }
    
    /// Get daily returns
    pub fn daily_returns(&self) -> Vec<f64> {
        if self.daily_values.len() < 2 {
            return Vec::new();
        }
        
        self.daily_values
            .windows(2)
            .map(|w| (w[1].1 - w[0].1) / w[0].1)
            .collect()
    }
    
    /// Get total return percentage
    pub fn total_return_pct(&self) -> f64 {
        if let Some((_, last_value)) = self.daily_values.last() {
            (*last_value - self.initial_capital) / self.initial_capital * 100.0
        } else {
            0.0
        }
    }
}

/// Backtesting Engine
pub struct Engine {
    /// Configuration
    config: BacktestConfig,
    /// Strategy implementation
    strategy: Box<dyn Strategy>,
    /// Portfolio
    portfolio: Portfolio,
}

impl Engine {
    /// Create a new engine with the given configuration
    pub fn new(config: BacktestConfig) -> Self {
        let strategy = create_strategy(&config.strategy_params);
        let portfolio = Portfolio::new(config.initial_capital);
        
        Self {
            config,
            strategy,
            portfolio,
        }
    }
    
    /// Run the backtest
    pub fn run(&mut self, data: &HashMap<String, Vec<Bar>>) -> anyhow::Result<EngineResult> {
        println!("\n{}", "🚀 Starting Backtest Engine".bright_green().bold());
        println!("   Strategy: {}", self.strategy.name().cyan());
        println!("   Initial Capital: ${:.2}", self.config.initial_capital);
        println!();
        
        // Reset strategy state
        self.strategy.reset();
        
        // Step 1: Universe Selection
        let symbols: Vec<String> = self.config.symbols.iter().cloned().collect();
        let tradeable = self.strategy.universe_selection(&symbols, data);
        
        if tradeable.is_empty() {
            anyhow::bail!("No tradeable symbols after universe selection");
        }
        
        println!("   {} Tradeable symbols: {:?}", "→".cyan(), tradeable);
        
        // Build a unified timeline from all data
        let timeline = self.build_timeline(data, &tradeable);
        
        if timeline.is_empty() {
            anyhow::bail!("No valid trading dates in the specified range");
        }
        
        println!("   {} Trading days: {}", "→".cyan(), timeline.len());
        println!();
        
        // Main event loop
        for (bar_index, date) in timeline.iter().enumerate() {
            // Get current prices for portfolio valuation
            let current_prices = self.get_current_prices(data, &tradeable, *date);
            
            // Step 3: Check Risk Management for open positions
            self.check_risk_management(data, *date, &current_prices);
            
            // Step 2: Generate signals and execute trades
            for symbol in &tradeable {
                if let Some(bars) = data.get(symbol) {
                    // Find the bar index for this date in this symbol's data
                    if let Some(symbol_bar_index) = self.find_bar_index(bars, *date) {
                        // Generate signal
                        let signal = self.strategy.on_bar(symbol, bars, symbol_bar_index);
                        
                        // Execute trades based on signal
                        self.execute_signal(symbol, signal, &bars[symbol_bar_index], *date);
                    }
                }
            }
            
            // Record daily portfolio value
            self.portfolio.record_daily_value(*date, &current_prices);
            
            // Progress output every 20 bars
            if bar_index % 20 == 0 && bar_index > 0 {
                let value = self.portfolio.total_value(&current_prices);
                let return_pct = (value - self.config.initial_capital) / self.config.initial_capital * 100.0;
                println!(
                    "   {} Day {}: Portfolio ${:.2} ({:+.2}%)",
                    "→".dimmed(),
                    bar_index,
                    value,
                    return_pct
                );
            }
        }
        
        // Close any remaining positions at the end
        let last_date = timeline.last().copied().unwrap_or(self.config.get_end_date());
        let final_prices = self.get_current_prices(data, &tradeable, last_date);
        
        for symbol in self.portfolio.positions.keys().cloned().collect::<Vec<_>>() {
            if let Some(price) = final_prices.get(&symbol) {
                self.portfolio.close_position(&symbol, *price, last_date, "End of Backtest");
            }
        }
        
        // Final portfolio value
        self.portfolio.record_daily_value(last_date, &final_prices);
        
        let final_value = self.portfolio.total_value(&final_prices);
        let total_return = self.portfolio.total_return_pct();
        
        println!();
        println!("{}", "📈 Backtest Complete".bright_green().bold());
        println!("   Final Value: ${:.2}", final_value);
        println!("   Total Return: {:+.2}%", total_return);
        println!("   Total Trades: {}", self.portfolio.trades.len());
        
        Ok(EngineResult {
            portfolio: std::mem::replace(&mut self.portfolio, Portfolio::new(self.config.initial_capital)),
        })
    }
    
    /// Build a unified timeline of trading dates
    fn build_timeline(&self, data: &HashMap<String, Vec<Bar>>, symbols: &[String]) -> Vec<NaiveDate> {
        let start = self.config.get_start_date();
        let end = self.config.get_end_date();
        
        let mut dates: std::collections::HashSet<NaiveDate> = std::collections::HashSet::new();
        
        for symbol in symbols {
            if let Some(bars) = data.get(symbol) {
                for bar in bars {
                    if bar.date >= start && bar.date <= end {
                        dates.insert(bar.date);
                    }
                }
            }
        }
        
        let mut timeline: Vec<NaiveDate> = dates.into_iter().collect();
        timeline.sort();
        timeline
    }
    
    /// Get current prices for all symbols on a given date
    fn get_current_prices(&self, data: &HashMap<String, Vec<Bar>>, symbols: &[String], date: NaiveDate) -> HashMap<String, f64> {
        let mut prices = HashMap::new();
        
        for symbol in symbols {
            if let Some(bars) = data.get(symbol) {
                // Find the most recent bar on or before this date
                if let Some(bar) = bars.iter().rev().find(|b| b.date <= date) {
                    prices.insert(symbol.clone(), bar.close);
                }
            }
        }
        
        prices
    }
    
    /// Find bar index for a specific date
    fn find_bar_index(&self, bars: &[Bar], date: NaiveDate) -> Option<usize> {
        bars.iter().position(|b| b.date == date)
    }
    
    /// Check risk management for all open positions
    fn check_risk_management(&mut self, data: &HashMap<String, Vec<Bar>>, date: NaiveDate, _current_prices: &HashMap<String, f64>) {
        let positions: Vec<String> = self.portfolio.positions.keys().cloned().collect();
        
        for symbol in positions {
            if let Some(bars) = data.get(&symbol) {
                if let Some(bar_index) = self.find_bar_index(bars, date) {
                    let current_bar = &bars[bar_index];
                    
                    if let Some(position) = self.portfolio.positions.get(&symbol) {
                        let action = self.strategy.risk_management(
                            position,
                            current_bar,
                            &self.config.strategy_params,
                        );
                        
                        match action {
                            RiskAction::StopLoss => {
                                if let Some(trade) = self.portfolio.close_position(&symbol, current_bar.close, date, "Stop Loss") {
                                    println!(
                                        "   {} {} SL triggered @ ${:.2} ({:+.2}%)",
                                        "✗".red(),
                                        symbol,
                                        trade.exit_price,
                                        trade.pnl_pct
                                    );
                                }
                            }
                            RiskAction::TakeProfit => {
                                if let Some(trade) = self.portfolio.close_position(&symbol, current_bar.close, date, "Take Profit") {
                                    println!(
                                        "   {} {} TP triggered @ ${:.2} ({:+.2}%)",
                                        "✓".green(),
                                        symbol,
                                        trade.exit_price,
                                        trade.pnl_pct
                                    );
                                }
                            }
                            RiskAction::None => {}
                        }
                    }
                }
            }
        }
    }
    
    /// Execute a trading signal
    fn execute_signal(&mut self, symbol: &str, signal: Signal, bar: &Bar, date: NaiveDate) {
        let params = &self.config.strategy_params;
        
        match signal {
            Signal::Buy => {
                if !self.portfolio.has_position(symbol) {
                    // Calculate position size
                    let position_value = self.portfolio.cash * params.position_size_pct;
                    let shares = (position_value / bar.close).floor();
                    
                    if shares > 0.0 && position_value <= self.portfolio.cash {
                        self.portfolio.open_position(symbol, bar.close, shares, date);
                        println!(
                            "   {} BUY {} {} shares @ ${:.2}",
                            "→".green(),
                            symbol,
                            shares,
                            bar.close
                        );
                    }
                }
            }
            Signal::Sell => {
                if self.portfolio.has_position(symbol) {
                    if let Some(trade) = self.portfolio.close_position(symbol, bar.close, date, "Signal Sell") {
                        println!(
                            "   {} SELL {} @ ${:.2} ({:+.2}%)",
                            "←".red(),
                            symbol,
                            trade.exit_price,
                            trade.pnl_pct
                        );
                    }
                }
            }
            Signal::Hold => {}
        }
    }
}

/// Engine result containing portfolio and trade data
pub struct EngineResult {
    pub portfolio: Portfolio,
}

impl EngineResult {
    /// Get portfolio reference
    pub fn portfolio(&self) -> &Portfolio {
        &self.portfolio
    }
    
    /// Get trades
    pub fn trades(&self) -> &[Trade] {
        &self.portfolio.trades
    }
    
    /// Get daily returns
    pub fn daily_returns(&self) -> Vec<f64> {
        self.portfolio.daily_returns()
    }
    
    /// Get total return percentage
    pub fn total_return_pct(&self) -> f64 {
        self.portfolio.total_return_pct()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_portfolio_creation() {
        let portfolio = Portfolio::new(100_000.0);
        assert_eq!(portfolio.cash, 100_000.0);
        assert!(portfolio.positions.is_empty());
        assert!(portfolio.trades.is_empty());
    }

    #[test]
    fn test_position_open_close() {
        let mut portfolio = Portfolio::new(100_000.0);
        let date = NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        
        // Open position
        portfolio.open_position("AAPL", 150.0, 100.0, date);
        assert_eq!(portfolio.cash, 85_000.0); // 100k - 15k
        assert!(portfolio.has_position("AAPL"));
        
        // Close position with profit
        let exit_date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let trade = portfolio.close_position("AAPL", 165.0, exit_date, "Test");
        
        assert!(trade.is_some());
        let trade = trade.unwrap();
        assert_eq!(trade.pnl, 1500.0); // (165 - 150) * 100
        assert!(!portfolio.has_position("AAPL"));
        assert_eq!(portfolio.cash, 101_500.0);
    }
}

