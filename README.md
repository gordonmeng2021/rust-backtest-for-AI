# 🚀 Rust Backtest Engine

A high-performance backtesting engine written in Rust, designed for AI-driven trading strategy optimization.

## Features

- **High Performance**: Built in Rust for maximum speed and reliability
- **Polygon.io Integration**: Fetches real market data with intelligent caching
- **Extensible Strategy Framework**: Trait-based design for easy strategy implementation
- **Comprehensive Risk Management**: Built-in Stop Loss and Take Profit handling
- **Detailed Analytics**: Sharpe Ratio, Drawdown, Win Rate, and more
- **AI-Friendly Output**: Clean JSON output for agent consumption

## Architecture

```
src/
├── main.rs          # Entry point and CLI handling
├── config.rs        # Configuration structures
├── data_loader.rs   # Polygon.io API + CSV caching
├── strategy.rs      # Strategy traits and implementations
├── engine.rs        # Backtest event loop and portfolio management
└── analysis.rs      # Performance metrics and scoring
```

## Quick Start

### 1. Install Dependencies

```bash
cargo build --release
```

### 2. Configure Environment

Create a `.env` file (already included):

```env
POLYGON_API_KEY=your_api_key_here
DATA_CACHE_DIR=data
```

### 3. Run a Backtest

```bash
cargo run --release -- config.json
```

Or use the built binary:

```bash
./target/release/backtest config.json
```

## Configuration

Create a `config.json` file with the following structure:

```json
{
    "start_date": "2024-01-01",
    "end_date": "2024-06-30",
    "symbols": ["AAPL", "MSFT", "GOOGL", "AMZN", "META"],
    "interval": "day",
    "initial_capital": 100000.0,
    "strategy_params": {
        "strategy_type": "moving_average_crossover",
        "short_window": 10,
        "long_window": 30,
        "stop_loss_pct": 0.05,
        "take_profit_pct": 0.15,
        "position_size_pct": 0.2
    }
}
```

### Configuration Options

| Field | Type | Description |
|-------|------|-------------|
| `start_date` | String | Backtest start date (YYYY-MM-DD) |
| `end_date` | String | Backtest end date (YYYY-MM-DD) |
| `symbols` | Array | List of stock symbols to trade |
| `interval` | String | Bar interval: `1m`, `5m`, `15m`, `1h`, `day`, `week` |
| `initial_capital` | Float | Starting portfolio value |
| `strategy_params` | Object | Strategy-specific parameters |

### Strategy Parameters

| Field | Type | Description |
|-------|------|-------------|
| `strategy_type` | String | `moving_average_crossover` or `rsi_mean_reversion` |
| `short_window` | Integer | Short MA period (default: 10) |
| `long_window` | Integer | Long MA period (default: 30) |
| `stop_loss_pct` | Float | Stop loss threshold (0.05 = 5%) |
| `take_profit_pct` | Float | Take profit threshold (0.15 = 15%) |
| `position_size_pct` | Float | Position size as % of portfolio (0.2 = 20%) |

## Output

The engine outputs a JSON result to stdout:

```json
{"sharpe": 1.2345, "total_return": 15.67, "score": 9.89, "trades_count": 42}
```

### Output Fields

| Field | Description |
|-------|-------------|
| `sharpe` | Annualized Sharpe Ratio |
| `total_return` | Total return as percentage (e.g., 15.67 = 15.67%) |
| `score` | Composite score: `(0.4 × Sharpe) + (0.6 × Return%)` |
| `trades_count` | Total number of trades executed |

## Strategy Framework

### Implementing a Custom Strategy

```rust
use crate::strategy::{Strategy, Signal, Position, RiskAction};
use crate::config::StrategyParams;
use crate::data_loader::Bar;

pub struct MyStrategy {
    // Your strategy state
}

impl Strategy for MyStrategy {
    fn universe_selection(&self, symbols: &[String], data: &HashMap<String, Vec<Bar>>) -> Vec<String> {
        // Filter symbols to trade
        symbols.to_vec()
    }
    
    fn on_bar(&mut self, symbol: &str, bars: &[Bar], current_index: usize) -> Signal {
        // Generate trading signal
        Signal::Hold
    }
    
    fn risk_management(&self, position: &Position, current_bar: &Bar, params: &StrategyParams) -> RiskAction {
        // Check SL/TP levels
        RiskAction::None
    }
    
    fn name(&self) -> &str {
        "My Custom Strategy"
    }
    
    fn reset(&mut self) {
        // Reset state for new backtest
    }
}
```

## Data Caching

The engine caches downloaded data in `data/{SYMBOL}_{interval}.csv`:

```
data/
├── AAPL_day.csv
├── MSFT_day.csv
└── GOOGL_day.csv
```

On subsequent runs, cached data is used automatically if it covers the requested date range.

## Performance Metrics

### Sharpe Ratio
Annualized risk-adjusted return:
```
Sharpe = (Mean Daily Return - Risk Free Rate) / Std Dev × √252
```

### Score Formula
```
Score = (0.4 × Sharpe Ratio) + (0.6 × Total Return %)
```

## Example Output

```
╔═══════════════════════════════════════════════════════════════╗
║     🚀 RUST BACKTEST ENGINE v0.1.0                            ║
║     High-Performance Trading Strategy Backtester              ║
╚═══════════════════════════════════════════════════════════════╝

→ Loading configuration from: config.json
✓ Configuration loaded successfully

📊 Loading Market Data
   Date Range: 2024-01-01 to 2024-06-30
   Symbols: ["AAPL", "MSFT", "GOOGL"]
   Interval: day

  ✓ Loaded 126 bars for AAPL from cache
  ✓ Loaded 126 bars for MSFT from cache
  ✓ Loaded 126 bars for GOOGL from cache

🚀 Starting Backtest Engine
   Strategy: Moving Average Crossover
   Initial Capital: $100000.00

═══════════════════════════════════════════════
           📊 PERFORMANCE ANALYSIS              
═══════════════════════════════════════════════

📈 Returns
   Total Return:          12.45%
   Max Drawdown:          -4.23%

📉 Risk Metrics
   Sharpe Ratio:          1.8542

🔄 Trading Statistics
   Total Trades:              28
   Win Rate:              64.29%
   Profit Factor:           2.31

═══════════════════════════════════════════════
                  🏆 FINAL SCORE                
═══════════════════════════════════════════════

   Formula: (0.4 × Sharpe) + (0.6 × Return%)
   Score = (0.4 × 1.8542) + (0.6 × 12.45)

   SCORE: 8.2117

═══════════════════════════════════════════════

{"sharpe":1.8542,"total_return":12.45,"score":8.2117,"trades_count":28}
```

## License

MIT License

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request.

