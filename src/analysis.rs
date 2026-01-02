//! Analysis module for calculating performance metrics.
//! Computes Sharpe Ratio, Returns, and the composite Score.

use crate::config::BacktestResult;
use crate::engine::EngineResult;
use colored::Colorize;

/// Performance Analyzer
pub struct Analyzer {
    /// Risk-free rate (annual)
    risk_free_rate: f64,
    /// Trading days per year (for annualization)
    trading_days_per_year: f64,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl Analyzer {
    /// Create a new analyzer with default parameters
    pub fn new() -> Self {
        Self {
            risk_free_rate: 0.0, // 0% as specified
            trading_days_per_year: 252.0,
        }
    }
    
    /// Create analyzer with custom risk-free rate
    #[allow(dead_code)]
    pub fn with_risk_free_rate(risk_free_rate: f64) -> Self {
        Self {
            risk_free_rate,
            trading_days_per_year: 252.0,
        }
    }
    
    /// Calculate mean of daily returns
    fn mean(returns: &[f64]) -> f64 {
        if returns.is_empty() {
            return 0.0;
        }
        returns.iter().sum::<f64>() / returns.len() as f64
    }
    
    /// Calculate standard deviation of daily returns
    fn std_dev(returns: &[f64]) -> f64 {
        if returns.len() < 2 {
            return 0.0;
        }
        
        let mean = Self::mean(returns);
        let variance = returns
            .iter()
            .map(|r| (r - mean).powi(2))
            .sum::<f64>()
            / (returns.len() - 1) as f64;
        
        variance.sqrt()
    }
    
    /// Calculate annualized Sharpe Ratio
    /// Sharpe = (Mean Return - Risk Free Rate) / Std Dev * sqrt(252)
    pub fn calculate_sharpe_ratio(&self, daily_returns: &[f64]) -> f64 {
        if daily_returns.len() < 2 {
            return 0.0;
        }
        
        let mean_return = Self::mean(daily_returns);
        let std_dev = Self::std_dev(daily_returns);
        
        if std_dev == 0.0 || std_dev.is_nan() {
            return 0.0;
        }
        
        // Daily risk-free rate
        let daily_rf = self.risk_free_rate / self.trading_days_per_year;
        
        // Annualized Sharpe Ratio
        let sharpe = ((mean_return - daily_rf) / std_dev) * self.trading_days_per_year.sqrt();
        
        // Clamp to reasonable range to avoid extreme values
        sharpe.clamp(-10.0, 10.0)
    }
    
    /// Calculate total return percentage
    #[allow(dead_code)]
    pub fn calculate_total_return(&self, initial_value: f64, final_value: f64) -> f64 {
        if initial_value == 0.0 {
            return 0.0;
        }
        (final_value - initial_value) / initial_value * 100.0
    }
    
    /// Calculate maximum drawdown
    pub fn calculate_max_drawdown(&self, daily_values: &[(chrono::NaiveDate, f64)]) -> f64 {
        if daily_values.is_empty() {
            return 0.0;
        }
        
        let mut peak = daily_values[0].1;
        let mut max_drawdown = 0.0;
        
        for (_, value) in daily_values {
            if *value > peak {
                peak = *value;
            }
            let drawdown = (peak - *value) / peak;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
        }
        
        max_drawdown * 100.0 // Return as percentage
    }
    
    /// Calculate win rate from trades
    pub fn calculate_win_rate(&self, trades: &[crate::engine::Trade]) -> f64 {
        if trades.is_empty() {
            return 0.0;
        }
        
        let winning_trades = trades.iter().filter(|t| t.pnl > 0.0).count();
        (winning_trades as f64 / trades.len() as f64) * 100.0
    }
    
    /// Calculate profit factor (gross profits / gross losses)
    pub fn calculate_profit_factor(&self, trades: &[crate::engine::Trade]) -> f64 {
        let gross_profit: f64 = trades.iter().filter(|t| t.pnl > 0.0).map(|t| t.pnl).sum();
        let gross_loss: f64 = trades.iter().filter(|t| t.pnl < 0.0).map(|t| t.pnl.abs()).sum();
        
        if gross_loss == 0.0 {
            if gross_profit > 0.0 {
                return f64::INFINITY;
            }
            return 0.0;
        }
        
        gross_profit / gross_loss
    }
    
    /// Calculate the composite score
    /// Score = (0.4 * Sharpe_Ratio) + (0.6 * Total_Return_Percentage)
    pub fn calculate_score(&self, sharpe_ratio: f64, total_return_pct: f64) -> f64 {
        (0.4 * sharpe_ratio) + (0.6 * total_return_pct)
    }
    
    /// Analyze engine results and produce BacktestResult
    pub fn analyze(&self, result: &EngineResult) -> BacktestResult {
        let portfolio = result.portfolio();
        let trades = result.trades();
        let daily_returns = result.daily_returns();
        
        // Calculate metrics
        let total_return = result.total_return_pct();
        let sharpe_ratio = self.calculate_sharpe_ratio(&daily_returns);
        let score = self.calculate_score(sharpe_ratio, total_return);
        let trades_count = trades.len() as u32;
        
        // Additional metrics for display
        let max_drawdown = self.calculate_max_drawdown(&portfolio.daily_values);
        let win_rate = self.calculate_win_rate(trades);
        let profit_factor = self.calculate_profit_factor(trades);
        
        // Print detailed analysis
        self.print_analysis(
            total_return,
            sharpe_ratio,
            max_drawdown,
            win_rate,
            profit_factor,
            trades_count,
            score,
        );
        
        BacktestResult::new(sharpe_ratio, total_return, trades_count)
    }
    
    /// Print detailed analysis to terminal
    fn print_analysis(
        &self,
        total_return: f64,
        sharpe_ratio: f64,
        max_drawdown: f64,
        win_rate: f64,
        profit_factor: f64,
        trades_count: u32,
        score: f64,
    ) {
        println!("\n{}", "═══════════════════════════════════════════════".bright_blue());
        println!("{}", "           📊 PERFORMANCE ANALYSIS              ".bright_blue().bold());
        println!("{}", "═══════════════════════════════════════════════".bright_blue());
        
        // Returns Section
        println!("\n{}", "📈 Returns".bright_cyan().bold());
        let return_str = format!("{:>10.2}%", total_return);
        let return_color = if total_return >= 0.0 { return_str.green() } else { return_str.red() };
        println!("   Total Return:     {}", return_color);
        let dd_str = format!("{:>10.2}%", -max_drawdown);
        println!("   Max Drawdown:     {}", dd_str.red());
        
        // Risk Metrics Section
        println!("\n{}", "📉 Risk Metrics".bright_cyan().bold());
        let sharpe_color = if sharpe_ratio >= 1.0 { 
            format!("{:.4}", sharpe_ratio).green() 
        } else if sharpe_ratio >= 0.0 { 
            format!("{:.4}", sharpe_ratio).yellow() 
        } else { 
            format!("{:.4}", sharpe_ratio).red() 
        };
        println!("   Sharpe Ratio:     {:>10}", sharpe_color);
        
        // Trading Stats Section
        println!("\n{}", "🔄 Trading Statistics".bright_cyan().bold());
        println!("   Total Trades:     {:>10}", trades_count);
        println!("   Win Rate:         {:>10.2}%", win_rate);
        let pf_display = if profit_factor.is_infinite() { 
            "∞".to_string() 
        } else { 
            format!("{:.2}", profit_factor) 
        };
        println!("   Profit Factor:    {:>10}", pf_display);
        
        // Score Section
        println!("\n{}", "═══════════════════════════════════════════════".bright_yellow());
        println!("{}", "                  🏆 FINAL SCORE                ".bright_yellow().bold());
        println!("{}", "═══════════════════════════════════════════════".bright_yellow());
        println!();
        println!("   Formula: (0.4 × Sharpe) + (0.6 × Return%)");
        println!("   Score = (0.4 × {:.4}) + (0.6 × {:.2})", sharpe_ratio, total_return);
        println!();
        
        let score_str = format!("   SCORE: {:.4}", score);
        if score >= 10.0 {
            println!("{}", score_str.bright_green().bold());
        } else if score >= 0.0 {
            println!("{}", score_str.bright_yellow().bold());
        } else {
            println!("{}", score_str.bright_red().bold());
        }
        
        println!("\n{}", "═══════════════════════════════════════════════".bright_blue());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mean() {
        let returns = vec![0.01, 0.02, -0.01, 0.015, 0.005];
        let mean = Analyzer::mean(&returns);
        assert!((mean - 0.008).abs() < 0.0001);
    }

    #[test]
    fn test_std_dev() {
        let returns = vec![0.01, 0.02, 0.03, 0.04, 0.05];
        let std = Analyzer::std_dev(&returns);
        assert!(std > 0.0);
    }

    #[test]
    fn test_sharpe_calculation() {
        let analyzer = Analyzer::new();
        
        // Consistent positive returns should give positive Sharpe
        let returns = vec![0.01; 100]; // 1% daily return
        let sharpe = analyzer.calculate_sharpe_ratio(&returns);
        assert!(sharpe > 0.0);
    }

    #[test]
    fn test_score_calculation() {
        let analyzer = Analyzer::new();
        
        // Example: Sharpe = 1.5, Return = 10%
        let score = analyzer.calculate_score(1.5, 10.0);
        // (0.4 * 1.5) + (0.6 * 10.0) = 0.6 + 6.0 = 6.6
        assert!((score - 6.6).abs() < 0.001);
    }

    #[test]
    fn test_total_return() {
        let analyzer = Analyzer::new();
        let return_pct = analyzer.calculate_total_return(100_000.0, 110_000.0);
        assert!((return_pct - 10.0).abs() < 0.001);
    }

    #[test]
    fn test_max_drawdown() {
        use chrono::NaiveDate;
        
        let analyzer = Analyzer::new();
        let daily_values = vec![
            (NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(), 100.0),
            (NaiveDate::from_ymd_opt(2024, 1, 2).unwrap(), 110.0),
            (NaiveDate::from_ymd_opt(2024, 1, 3).unwrap(), 95.0),  // 13.6% drawdown from peak
            (NaiveDate::from_ymd_opt(2024, 1, 4).unwrap(), 105.0),
        ];
        
        let mdd = analyzer.calculate_max_drawdown(&daily_values);
        // Peak was 110, trough was 95 -> (110-95)/110 = 13.636%
        assert!((mdd - 13.636).abs() < 0.1);
    }
}

