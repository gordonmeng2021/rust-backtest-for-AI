//! Strategy module defining trading strategy traits and implementations.
//! Implements the 1-2-3 Pipeline: Universe Selection -> Signal -> Risk Management.
//! 
//! CREATIVE STRATEGIES FOR 2025:
//! - Volatility Breakout: ATR-based breakout detection
//! - Momentum Acceleration: Rate of change acceleration
//! - Price Channel Breakout: Donchian channel strategy
//! - Volume-Price Trend: Volume-weighted momentum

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
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String>;
    
    /// Step 2: Signal Generation
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal;
    
    /// Step 3: Risk Management
    fn risk_management(&self, position: &Position, current_bar: &Bar, params: &StrategyParams) -> RiskAction;
    
    /// Get strategy name
    fn name(&self) -> &str;
    
    /// Reset internal state
    fn reset(&mut self);
}

// ============================================================================
// STRATEGY 1: Moving Average Crossover (Classic)
// ============================================================================

/// Moving Average Crossover Strategy
pub struct MovingAverageCrossover {
    short_window: usize,
    long_window: usize,
    prev_short_ma: HashMap<String, f64>,
    prev_long_ma: HashMap<String, f64>,
}

impl MovingAverageCrossover {
    pub fn new(short_window: usize, long_window: usize) -> Self {
        Self {
            short_window,
            long_window,
            prev_short_ma: HashMap::new(),
            prev_long_ma: HashMap::new(),
        }
    }
    
    pub fn from_params(params: &StrategyParams) -> Self {
        Self::new(params.short_window, params.long_window)
    }
    
    pub fn calculate_sma(prices: &[f64], window: usize) -> Option<f64> {
        if prices.len() < window || window == 0 {
            return None;
        }
        let start = prices.len() - window;
        let sum: f64 = prices[start..].iter().sum();
        Some(sum / window as f64)
    }
    
    fn get_close_prices(bars: &[Bar], up_to_index: usize) -> Vec<f64> {
        bars[..=up_to_index.min(bars.len() - 1)]
            .iter()
            .map(|b| b.close)
            .collect()
    }
}

impl Strategy for MovingAverageCrossover {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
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
        if current_index < self.long_window {
            return Signal::Hold;
        }
        
        let prices = Self::get_close_prices(bars, current_index);
        
        let short_ma = match Self::calculate_sma(&prices, self.short_window) {
            Some(ma) => ma,
            None => return Signal::Hold,
        };
        
        let long_ma = match Self::calculate_sma(&prices, self.long_window) {
            Some(ma) => ma,
            None => return Signal::Hold,
        };
        
        let prev_short = self.prev_short_ma.get(symbol).copied();
        let prev_long = self.prev_long_ma.get(symbol).copied();
        
        self.prev_short_ma.insert(symbol.to_string(), short_ma);
        self.prev_long_ma.insert(symbol.to_string(), long_ma);
        
        match (prev_short, prev_long) {
            (Some(ps), Some(pl)) => {
                if ps <= pl && short_ma > long_ma {
                    Signal::Buy
                } else if ps >= pl && short_ma < long_ma {
                    Signal::Sell
                } else {
                    Signal::Hold
                }
            }
            _ => Signal::Hold,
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
        "Moving Average Crossover"
    }
    
    fn reset(&mut self) {
        self.prev_short_ma.clear();
        self.prev_long_ma.clear();
    }
}

// ============================================================================
// STRATEGY 2: RSI Mean Reversion
// ============================================================================

/// RSI Mean Reversion Strategy
pub struct RSIMeanReversion {
    period: usize,
    oversold: f64,
    overbought: f64,
    prev_rsi: HashMap<String, f64>,
}

impl RSIMeanReversion {
    pub fn new(period: usize, oversold: f64, overbought: f64) -> Self {
        Self {
            period,
            oversold,
            overbought,
            prev_rsi: HashMap::new(),
        }
    }
    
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
                if prev <= self.oversold && rsi > self.oversold {
                    Signal::Buy
                } else if prev >= self.overbought && rsi < self.overbought {
                    Signal::Sell
                } else {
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

// ============================================================================
// 🎨 CREATIVE STRATEGY 3: Volatility Breakout (ATR-Based)
// ============================================================================
// 
// This strategy uses Average True Range (ATR) to detect breakouts.
// Buy when price breaks above the upper volatility band.
// Sell when price breaks below the lower volatility band.
// Unique: Uses volatility expansion as a signal for trend initiation.

/// Volatility Breakout Strategy using ATR bands
pub struct VolatilityBreakout {
    /// Period for ATR calculation
    atr_period: usize,
    /// Multiplier for ATR bands (e.g., 2.0 = 2x ATR)
    atr_multiplier: f64,
    /// Previous ATR values
    prev_atr: HashMap<String, f64>,
    /// Previous band levels
    prev_upper: HashMap<String, f64>,
    prev_lower: HashMap<String, f64>,
    /// Track if we're in a breakout state
    in_breakout: HashMap<String, bool>,
}

impl VolatilityBreakout {
    pub fn new(atr_period: usize, atr_multiplier: f64) -> Self {
        Self {
            atr_period,
            atr_multiplier,
            prev_atr: HashMap::new(),
            prev_upper: HashMap::new(),
            prev_lower: HashMap::new(),
            in_breakout: HashMap::new(),
        }
    }
    
    pub fn from_params(params: &StrategyParams) -> Self {
        // Use short_window as ATR period, long_window/10 as multiplier
        let multiplier = (params.long_window as f64 / 10.0).max(1.5).min(4.0);
        Self::new(params.short_window, multiplier)
    }
    
    /// Calculate Average True Range
    fn calculate_atr(bars: &[Bar], period: usize) -> Option<f64> {
        if bars.len() < period + 1 {
            return None;
        }
        
        let mut true_ranges = Vec::new();
        let start = bars.len() - period - 1;
        
        for i in (start + 1)..bars.len() {
            let high = bars[i].high;
            let low = bars[i].low;
            let prev_close = bars[i - 1].close;
            
            let tr = (high - low)
                .max((high - prev_close).abs())
                .max((low - prev_close).abs());
            true_ranges.push(tr);
        }
        
        if true_ranges.is_empty() {
            return None;
        }
        
        Some(true_ranges.iter().sum::<f64>() / true_ranges.len() as f64)
    }
    
    /// Calculate EMA for smoother signals
    fn calculate_ema(prices: &[f64], period: usize) -> Option<f64> {
        if prices.len() < period {
            return None;
        }
        
        let multiplier = 2.0 / (period as f64 + 1.0);
        let mut ema = prices[0..period].iter().sum::<f64>() / period as f64;
        
        for price in prices.iter().skip(period) {
            ema = (price - ema) * multiplier + ema;
        }
        
        Some(ema)
    }
}

impl Strategy for VolatilityBreakout {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        symbols
            .iter()
            .filter(|s| {
                data.get(*s)
                    .map(|bars| bars.len() >= self.atr_period + 10)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        if current_index < self.atr_period + 5 {
            return Signal::Hold;
        }
        
        let relevant_bars = &bars[..=current_index];
        
        // Calculate ATR
        let atr = match Self::calculate_atr(relevant_bars, self.atr_period) {
            Some(a) => a,
            None => return Signal::Hold,
        };
        
        // Calculate EMA as baseline
        let prices: Vec<f64> = relevant_bars.iter().map(|b| b.close).collect();
        let ema = match Self::calculate_ema(&prices, self.atr_period) {
            Some(e) => e,
            None => return Signal::Hold,
        };
        
        let current_price = bars[current_index].close;
        let upper_band = ema + (atr * self.atr_multiplier);
        let lower_band = ema - (atr * self.atr_multiplier);
        
        // Get previous state
        let prev_upper = self.prev_upper.get(symbol).copied().unwrap_or(upper_band);
        let prev_lower = self.prev_lower.get(symbol).copied().unwrap_or(lower_band);
        let was_in_breakout = self.in_breakout.get(symbol).copied().unwrap_or(false);
        
        // Update state
        self.prev_atr.insert(symbol.to_string(), atr);
        self.prev_upper.insert(symbol.to_string(), upper_band);
        self.prev_lower.insert(symbol.to_string(), lower_band);
        
        // Check for breakouts
        let prev_price = if current_index > 0 { bars[current_index - 1].close } else { current_price };
        
        // Bullish breakout: price crosses above upper band
        if prev_price <= prev_upper && current_price > upper_band && !was_in_breakout {
            self.in_breakout.insert(symbol.to_string(), true);
            return Signal::Buy;
        }
        
        // Bearish breakout or return to mean: price crosses below lower band
        if prev_price >= prev_lower && current_price < lower_band && was_in_breakout {
            self.in_breakout.insert(symbol.to_string(), false);
            return Signal::Sell;
        }
        
        // Exit on return to EMA (mean reversion exit)
        if was_in_breakout && current_price < ema {
            self.in_breakout.insert(symbol.to_string(), false);
            return Signal::Sell;
        }
        
        Signal::Hold
    }
    
    fn risk_management(&self, position: &Position, current_bar: &Bar, params: &StrategyParams) -> RiskAction {
        let pnl_pct = (current_bar.close - position.entry_price) / position.entry_price;
        
        // Tighter stop loss for volatility strategy
        let adjusted_sl = params.stop_loss_pct * 0.8;
        
        if pnl_pct <= -adjusted_sl {
            RiskAction::StopLoss
        } else if pnl_pct >= params.take_profit_pct {
            RiskAction::TakeProfit
        } else {
            RiskAction::None
        }
    }
    
    fn name(&self) -> &str {
        "Volatility Breakout (ATR)"
    }
    
    fn reset(&mut self) {
        self.prev_atr.clear();
        self.prev_upper.clear();
        self.prev_lower.clear();
        self.in_breakout.clear();
    }
}

// ============================================================================
// 🎨 CREATIVE STRATEGY 4: Momentum Acceleration
// ============================================================================
//
// This strategy detects when momentum is ACCELERATING (2nd derivative).
// Buy when momentum is positive AND accelerating.
// Sell when momentum starts decelerating or turns negative.
// Unique: Catches trends early by detecting acceleration, not just direction.

/// Momentum Acceleration Strategy
pub struct MomentumAcceleration {
    /// Period for momentum calculation
    momentum_period: usize,
    /// Smoothing period for acceleration
    smooth_period: usize,
    /// Previous momentum values
    prev_momentum: HashMap<String, f64>,
    /// Previous acceleration values  
    prev_acceleration: HashMap<String, f64>,
    /// Position state
    has_position: HashMap<String, bool>,
}

impl MomentumAcceleration {
    pub fn new(momentum_period: usize, smooth_period: usize) -> Self {
        Self {
            momentum_period,
            smooth_period,
            prev_momentum: HashMap::new(),
            prev_acceleration: HashMap::new(),
            has_position: HashMap::new(),
        }
    }
    
    pub fn from_params(params: &StrategyParams) -> Self {
        Self::new(params.short_window, params.long_window / 3)
    }
    
    /// Calculate rate of change (momentum)
    fn calculate_roc(prices: &[f64], period: usize) -> Option<f64> {
        if prices.len() < period + 1 {
            return None;
        }
        
        let current = prices[prices.len() - 1];
        let past = prices[prices.len() - 1 - period];
        
        if past == 0.0 {
            return None;
        }
        
        Some((current - past) / past * 100.0)
    }
    
    /// Calculate smoothed value using SMA
    fn smooth(values: &[f64], period: usize) -> Option<f64> {
        if values.len() < period {
            return None;
        }
        
        let sum: f64 = values[values.len() - period..].iter().sum();
        Some(sum / period as f64)
    }
}

impl Strategy for MomentumAcceleration {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        symbols
            .iter()
            .filter(|s| {
                data.get(*s)
                    .map(|bars| bars.len() >= self.momentum_period + self.smooth_period + 5)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        let min_bars = self.momentum_period + self.smooth_period + 3;
        if current_index < min_bars {
            return Signal::Hold;
        }
        
        // Calculate momentum for recent bars
        let mut momentums = Vec::new();
        for i in (current_index - self.smooth_period - 2)..=current_index {
            let prices: Vec<f64> = bars[..=i].iter().map(|b| b.close).collect();
            if let Some(mom) = Self::calculate_roc(&prices, self.momentum_period) {
                momentums.push(mom);
            }
        }
        
        if momentums.len() < 3 {
            return Signal::Hold;
        }
        
        // Current momentum
        let current_momentum = *momentums.last().unwrap();
        
        // Calculate acceleration (change in momentum)
        let accelerations: Vec<f64> = momentums.windows(2)
            .map(|w| w[1] - w[0])
            .collect();
        
        if accelerations.is_empty() {
            return Signal::Hold;
        }
        
        let current_acceleration = *accelerations.last().unwrap();
        
        // Get previous values
        let prev_mom = self.prev_momentum.get(symbol).copied().unwrap_or(0.0);
        let prev_acc = self.prev_acceleration.get(symbol).copied().unwrap_or(0.0);
        let has_pos = self.has_position.get(symbol).copied().unwrap_or(false);
        
        // Update state
        self.prev_momentum.insert(symbol.to_string(), current_momentum);
        self.prev_acceleration.insert(symbol.to_string(), current_acceleration);
        
        // Trading logic:
        // BUY: Momentum is positive AND acceleration is positive AND increasing
        // (Catching the start of an accelerating uptrend)
        if !has_pos 
            && current_momentum > 0.0 
            && current_acceleration > 0.5  // Meaningful positive acceleration
            && current_acceleration > prev_acc  // Acceleration is increasing
        {
            self.has_position.insert(symbol.to_string(), true);
            return Signal::Buy;
        }
        
        // SELL: Either momentum turns negative OR acceleration turns strongly negative
        // (Catching the end of the trend before the reversal)
        if has_pos && (
            current_momentum < -1.0  // Momentum turned negative
            || (current_acceleration < -1.0 && prev_acc > current_acceleration)  // Strong deceleration
        ) {
            self.has_position.insert(symbol.to_string(), false);
            return Signal::Sell;
        }
        
        Signal::Hold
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
        "Momentum Acceleration"
    }
    
    fn reset(&mut self) {
        self.prev_momentum.clear();
        self.prev_acceleration.clear();
        self.has_position.clear();
    }
}

// ============================================================================
// 🎨 CREATIVE STRATEGY 5: Price Channel Breakout (Donchian)
// ============================================================================
//
// Buy when price makes a new N-period high (breakout).
// Sell when price makes a new M-period low (breakdown).
// Unique: Asymmetric lookback - quick to enter, slower to exit.

/// Price Channel Breakout Strategy (Donchian-style)
pub struct PriceChannelBreakout {
    /// Period for high channel (entry)
    entry_period: usize,
    /// Period for low channel (exit) - typically shorter
    exit_period: usize,
    /// Track highest highs
    channel_high: HashMap<String, f64>,
    /// Track lowest lows for exit
    channel_low: HashMap<String, f64>,
    /// Position state
    has_position: HashMap<String, bool>,
}

impl PriceChannelBreakout {
    pub fn new(entry_period: usize, exit_period: usize) -> Self {
        Self {
            entry_period,
            exit_period,
            channel_high: HashMap::new(),
            channel_low: HashMap::new(),
            has_position: HashMap::new(),
        }
    }
    
    pub fn from_params(params: &StrategyParams) -> Self {
        // Use long_window for entry, short_window for exit (asymmetric)
        Self::new(params.long_window, params.short_window)
    }
    
    /// Calculate highest high over period
    fn highest_high(bars: &[Bar], period: usize) -> Option<f64> {
        if bars.len() < period {
            return None;
        }
        
        bars[bars.len() - period..]
            .iter()
            .map(|b| b.high)
            .max_by(|a, b| a.partial_cmp(b).unwrap())
    }
    
    /// Calculate lowest low over period
    fn lowest_low(bars: &[Bar], period: usize) -> Option<f64> {
        if bars.len() < period {
            return None;
        }
        
        bars[bars.len() - period..]
            .iter()
            .map(|b| b.low)
            .min_by(|a, b| a.partial_cmp(b).unwrap())
    }
}

impl Strategy for PriceChannelBreakout {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        symbols
            .iter()
            .filter(|s| {
                data.get(*s)
                    .map(|bars| bars.len() >= self.entry_period + 5)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        if current_index < self.entry_period + 1 {
            return Signal::Hold;
        }
        
        let relevant_bars = &bars[..current_index]; // Exclude current bar for channel calc
        
        // Calculate channels based on PREVIOUS bars (not including current)
        let prev_high = match Self::highest_high(relevant_bars, self.entry_period) {
            Some(h) => h,
            None => return Signal::Hold,
        };
        
        let prev_low = match Self::lowest_low(relevant_bars, self.exit_period) {
            Some(l) => l,
            None => return Signal::Hold,
        };
        
        let current_price = bars[current_index].close;
        let current_high = bars[current_index].high;
        let current_low = bars[current_index].low;
        
        let has_pos = self.has_position.get(symbol).copied().unwrap_or(false);
        
        // Update channels
        self.channel_high.insert(symbol.to_string(), prev_high);
        self.channel_low.insert(symbol.to_string(), prev_low);
        
        // BUY: New high breakout
        if !has_pos && current_high > prev_high {
            self.has_position.insert(symbol.to_string(), true);
            return Signal::Buy;
        }
        
        // SELL: Break below exit channel
        if has_pos && current_low < prev_low {
            self.has_position.insert(symbol.to_string(), false);
            return Signal::Sell;
        }
        
        Signal::Hold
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
        "Price Channel Breakout"
    }
    
    fn reset(&mut self) {
        self.channel_high.clear();
        self.channel_low.clear();
        self.has_position.clear();
    }
}

// ============================================================================
// 🎨 CREATIVE STRATEGY 6: Volume-Price Trend
// ============================================================================
//
// Combines volume with price movement for stronger signals.
// Buy when price is rising with increasing volume (confirmation).
// Sell when price rise stalls or volume diverges from price.
// Unique: Volume-weighted momentum with divergence detection.

/// Volume-Price Trend Strategy
pub struct VolumePriceTrend {
    /// Period for trend calculation
    trend_period: usize,
    /// Period for volume analysis
    volume_period: usize,
    /// Previous VPT values
    prev_vpt: HashMap<String, f64>,
    /// Previous VPT signal (smoothed)
    prev_vpt_signal: HashMap<String, f64>,
    /// Position state
    has_position: HashMap<String, bool>,
}

impl VolumePriceTrend {
    pub fn new(trend_period: usize, volume_period: usize) -> Self {
        Self {
            trend_period,
            volume_period,
            prev_vpt: HashMap::new(),
            prev_vpt_signal: HashMap::new(),
            has_position: HashMap::new(),
        }
    }
    
    pub fn from_params(params: &StrategyParams) -> Self {
        Self::new(params.short_window, params.long_window)
    }
    
    /// Calculate Volume-Price Trend indicator
    fn calculate_vpt(bars: &[Bar]) -> f64 {
        if bars.len() < 2 {
            return 0.0;
        }
        
        let mut vpt = 0.0;
        for i in 1..bars.len() {
            let price_change_pct = (bars[i].close - bars[i-1].close) / bars[i-1].close;
            vpt += price_change_pct * bars[i].volume;
        }
        
        vpt
    }
    
    /// Calculate average volume
    fn avg_volume(bars: &[Bar], period: usize) -> f64 {
        if bars.len() < period {
            return 0.0;
        }
        
        let sum: f64 = bars[bars.len() - period..].iter().map(|b| b.volume).sum();
        sum / period as f64
    }
    
    /// Simple moving average
    fn sma(values: &[f64], period: usize) -> Option<f64> {
        if values.len() < period {
            return None;
        }
        
        let sum: f64 = values[values.len() - period..].iter().sum();
        Some(sum / period as f64)
    }
}

impl Strategy for VolumePriceTrend {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        symbols
            .iter()
            .filter(|s| {
                data.get(*s)
                    .map(|bars| bars.len() >= self.volume_period + self.trend_period)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        let min_bars = self.volume_period + 5;
        if current_index < min_bars {
            return Signal::Hold;
        }
        
        let relevant_bars = &bars[..=current_index];
        
        // Calculate VPT over trend period
        let vpt_bars = &relevant_bars[relevant_bars.len().saturating_sub(self.trend_period)..];
        let current_vpt = Self::calculate_vpt(vpt_bars);
        
        // Calculate VPT signal line (smoothed VPT)
        let mut vpt_history = Vec::new();
        for i in (current_index - self.trend_period.min(current_index))..=current_index {
            let vpt_slice = &bars[i.saturating_sub(self.trend_period)..=i];
            vpt_history.push(Self::calculate_vpt(vpt_slice));
        }
        
        let vpt_signal = Self::sma(&vpt_history, self.trend_period / 3).unwrap_or(current_vpt);
        
        // Volume analysis
        let current_volume = bars[current_index].volume;
        let avg_vol = Self::avg_volume(relevant_bars, self.volume_period);
        let volume_ratio = if avg_vol > 0.0 { current_volume / avg_vol } else { 1.0 };
        
        // Price momentum
        let price_change = if current_index > 0 {
            (bars[current_index].close - bars[current_index - 1].close) / bars[current_index - 1].close
        } else {
            0.0
        };
        
        // Get previous values
        let prev_vpt_val = self.prev_vpt.get(symbol).copied().unwrap_or(0.0);
        let prev_signal = self.prev_vpt_signal.get(symbol).copied().unwrap_or(0.0);
        let has_pos = self.has_position.get(symbol).copied().unwrap_or(false);
        
        // Update state
        self.prev_vpt.insert(symbol.to_string(), current_vpt);
        self.prev_vpt_signal.insert(symbol.to_string(), vpt_signal);
        
        // Trading logic:
        // BUY: VPT crosses above signal line with above-average volume
        if !has_pos 
            && current_vpt > vpt_signal  // VPT above signal
            && prev_vpt_val <= prev_signal  // Crossover
            && volume_ratio > 1.2  // Volume confirmation
            && price_change > 0.0  // Price also rising
        {
            self.has_position.insert(symbol.to_string(), true);
            return Signal::Buy;
        }
        
        // SELL: VPT crosses below signal line or negative divergence
        if has_pos && (
            (current_vpt < vpt_signal && prev_vpt_val >= prev_signal)  // Bearish crossover
            || (price_change > 0.0 && current_vpt < prev_vpt_val)  // Bearish divergence
        ) {
            self.has_position.insert(symbol.to_string(), false);
            return Signal::Sell;
        }
        
        Signal::Hold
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
        "Volume-Price Trend"
    }
    
    fn reset(&mut self) {
        self.prev_vpt.clear();
        self.prev_vpt_signal.clear();
        self.has_position.clear();
    }
}

// ============================================================================
// STRATEGY FACTORY
// ============================================================================

/// Factory function to create strategy from config
pub fn create_strategy(params: &StrategyParams) -> Box<dyn Strategy> {
    match params.strategy_type.as_str() {
        "rsi_mean_reversion" => Box::new(RSIMeanReversion::new(
            params.short_window.max(7).min(21),
            30.0,
            70.0
        )),
        "volatility_breakout" => Box::new(VolatilityBreakout::from_params(params)),
        "momentum_acceleration" => Box::new(MomentumAcceleration::from_params(params)),
        "price_channel_breakout" => Box::new(PriceChannelBreakout::from_params(params)),
        "volume_price_trend" => Box::new(VolumePriceTrend::from_params(params)),
        "moving_average_crossover" | _ => Box::new(MovingAverageCrossover::from_params(params)),
    }
}

// ============================================================================
// TESTS
// ============================================================================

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
                volume: 1000.0 + (i as f64 * 100.0),
            })
            .collect()
    }

    #[test]
    fn test_sma_calculation() {
        let prices = vec![10.0, 11.0, 12.0, 13.0, 14.0];
        let sma = MovingAverageCrossover::calculate_sma(&prices, 3);
        assert_eq!(sma, Some(13.0));
    }

    #[test]
    fn test_volatility_breakout_atr() {
        let bars = create_test_bars(vec![100.0, 102.0, 101.0, 103.0, 105.0, 104.0, 106.0, 108.0, 107.0, 110.0]);
        let atr = VolatilityBreakout::calculate_atr(&bars, 5);
        assert!(atr.is_some());
        assert!(atr.unwrap() > 0.0);
    }

    #[test]
    fn test_momentum_roc() {
        let prices = vec![100.0, 102.0, 105.0, 108.0, 110.0];
        let roc = MomentumAcceleration::calculate_roc(&prices, 3);
        assert!(roc.is_some());
        // ROC from 102 to 110 = (110-102)/102 * 100 = 7.84%
        assert!(roc.unwrap() > 0.0);
    }

    #[test]
    fn test_channel_breakout() {
        let bars = create_test_bars(vec![100.0, 101.0, 99.0, 102.0, 98.0, 103.0, 97.0, 104.0]);
        let high = PriceChannelBreakout::highest_high(&bars, 5);
        let low = PriceChannelBreakout::lowest_low(&bars, 5);
        assert!(high.is_some());
        assert!(low.is_some());
        assert!(high.unwrap() > low.unwrap());
    }
}
