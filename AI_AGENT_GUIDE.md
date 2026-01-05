# 🤖 AI Agent Integration Guide for Rust Backtest Engine

This guide provides everything an AI agent needs to autonomously optimize trading strategies using the Rust Backtest Engine.

---

## 📋 Quick Reference

| Item | Path/Command |
|------|--------------|
| **Project Directory** | `/Users/meng/Documents/rust-backtest-for-AI` |
| **Config File** | `config.json` |
| **Run Command** | `source ~/.cargo/env && cargo run --release` |
| **Python Optimizer** | `conda activate auto && python optimizer.py --mode quick` |
| **Shell Optimizer** | `./optimize.sh` |

---

## 🎯 Core Optimization Loop

```
┌─────────────────────────────────────────────────────────────┐
│  1. Generate config.json with new parameters                │
│                          ↓                                  │
│  2. Run: source ~/.cargo/env && cargo run --release         │
│                          ↓                                  │
│  3. Parse JSON output (last JSON line in output)            │
│                          ↓                                  │
│  4. Compare score to best_score                             │
│                          ↓                                  │
│  5. If score improved: save as new best                     │
│     Else: adjust parameters and repeat                      │
│                          ↓                                  │
│  6. Repeat until score plateaus or max iterations reached   │
└─────────────────────────────────────────────────────────────┘
```

---

## 📊 Output Format

The engine outputs a JSON line that should be parsed:

```json
{"sharpe":2.83,"total_return":7.81,"score":5.82,"trades_count":6}
```

### Score Formula
```
Score = (0.4 × Sharpe Ratio) + (0.6 × Total Return %)
```

### Score Interpretation
| Score | Rating | Action |
|-------|--------|--------|
| < 0 | Poor | Significant parameter changes needed |
| 0-5 | Below Average | Moderate adjustments |
| 5-10 | Good | Fine-tuning |
| 10-20 | Very Good | Near optimal |
| 20+ | Excellent | Validate on different periods |

---

## ⚙️ Parameter Ranges

### Moving Average Crossover Strategy
| Parameter | Range | Default | Notes |
|-----------|-------|---------|-------|
| `short_window` | 3-50 | 10 | Fast MA period |
| `long_window` | 10-200 | 30 | Slow MA (must be > short_window) |
| `stop_loss_pct` | 0.02-0.15 | 0.05 | Decimal (0.05 = 5%) |
| `take_profit_pct` | 0.05-0.50 | 0.15 | Decimal (0.15 = 15%) |
| `position_size_pct` | 0.10-0.50 | 0.20 | Portfolio % per trade |

### RSI Mean Reversion Strategy
| Parameter | Range | Default | Notes |
|-----------|-------|---------|-------|
| `short_window` | 7-21 | 14 | RSI period |
| `long_window` | 30-70 | 50 | (Required but not used) |
| `stop_loss_pct` | 0.02-0.10 | 0.05 | Usually tighter for mean reversion |
| `take_profit_pct` | 0.05-0.20 | 0.10 | Usually smaller targets |
| `position_size_pct` | 0.10-0.30 | 0.20 | Conservative sizing |

### Constraints
1. `long_window` MUST be > `short_window`
2. `take_profit_pct` SHOULD be > `stop_loss_pct`
3. `trades_count` should be >= 5 for statistical validity
4. If Sharpe > 5, results may be overfitted

---

## 🔧 Config Template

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

### Available Options

**strategy_type:**
- `"moving_average_crossover"` - Trend following
- `"rsi_mean_reversion"` - Mean reversion

**interval:**
- `"5m"` - 5 minute bars
- `"15m"` - 15 minute bars
- `"1h"` - Hourly bars
- `"day"` - Daily bars (recommended, data cached)

**symbols:**
- Pre-cached: `["AAPL", "MSFT", "GOOGL", "AMZN", "META"]`
- Any valid stock ticker (requires Polygon API for new data)

---

## 🤖 AI Agent Prompts

### Prompt 1: Start Optimization

```markdown
You are an AI trading strategy optimizer. Your task is to find the best
parameters for a trading strategy using the Rust Backtest Engine.

## Setup
- Project: /Users/meng/Documents/rust-backtest-for-AI
- Run: source ~/.cargo/env && cd /Users/meng/Documents/rust-backtest-for-AI && cargo run --release

## Current Baseline
- Score: 5.82
- Sharpe: 2.83
- Return: 7.81%
- Trades: 6

## Your Task
1. Modify config.json with new parameters
2. Run the backtest
3. Parse the JSON output
4. If score improved, continue in that direction
5. If score decreased, try different parameters
6. Report best configuration found

## Parameter Bounds
- short_window: 3-50 (try: 5, 8, 10, 12, 15)
- long_window: 20-200 (try: 20, 25, 30, 40, 50)
- stop_loss_pct: 0.02-0.15 (try: 0.03, 0.05, 0.07)
- take_profit_pct: 0.05-0.50 (try: 0.10, 0.15, 0.20, 0.25)
- position_size_pct: 0.10-0.50 (try: 0.15, 0.20, 0.25, 0.30)

Begin optimization now. Target: Score > 10
```

### Prompt 2: Continue Optimization

```markdown
Continue the optimization from previous results.

## Previous Results
| Iter | Short | Long | SL | TP | Score |
|------|-------|------|-----|-----|-------|
| 1 | 10 | 30 | 5% | 15% | 5.82 |
| 2 | 8 | 25 | 5% | 20% | 6.45 |
| 3 | 8 | 25 | 3% | 20% | 7.12 |

## Current Best
Score: 7.12 with short=8, long=25, SL=3%, TP=20%

## Instructions
1. Analyze what parameter changes improved the score
2. Propose next parameter set to test
3. Generate config.json
4. Run backtest and report results
5. Continue until score plateaus or reaches target

Goal: Maximize score while maintaining trades_count >= 5
```

### Prompt 3: Multi-Strategy Testing

```markdown
Test both available strategies to find the overall best approach.

## Strategies to Test
1. moving_average_crossover - Trend following
2. rsi_mean_reversion - Mean reversion

## For Each Strategy
1. Run with default parameters first
2. Record baseline score
3. Optimize parameters
4. Record best score

## Compare Results
| Strategy | Best Score | Best Params |
|----------|-----------|-------------|
| MA Crossover | ? | ? |
| RSI Mean Rev | ? | ? |

Recommend the best overall strategy with optimized parameters.
```

---

## 📁 Files Reference

| File | Purpose |
|------|---------|
| `config.json` | Input configuration |
| `optimizer.py` | Python optimization script |
| `optimize.sh` | Shell optimization script |
| `optimization_results.csv` | All test results |
| `best_config.json` | Best configuration found |
| `data/*.csv` | Cached market data |

---

## 🚀 Quick Start Commands

```bash
# Navigate to project
cd /Users/meng/Documents/rust-backtest-for-AI

# Ensure Rust is available
source ~/.cargo/env

# Run single backtest
cargo run --release

# Run Python optimizer (quick mode)
conda activate auto && python optimizer.py quick

# Run Python optimizer (full grid search)
conda activate auto && python optimizer.py grid

# Run shell optimizer
chmod +x optimize.sh && ./optimize.sh
```

---

## 📈 Optimization Strategies

### 1. Grid Search (Exhaustive)
Test all parameter combinations systematically.
- **Pros**: Finds global optimum
- **Cons**: Slow (thousands of iterations)
- **Use**: When you have time and compute

### 2. Random Search
Randomly sample parameter space.
- **Pros**: Faster, can find unexpected optima
- **Cons**: May miss optimal region
- **Use**: Initial exploration

### 3. Gradient-Based (Hill Climbing)
Start from a point, make small changes, follow improvement.
- **Pros**: Fast, efficient for fine-tuning
- **Cons**: Can get stuck in local optima
- **Use**: After finding good initial parameters

### 4. Bayesian Optimization
Build probabilistic model, sample intelligently.
- **Pros**: Very efficient, handles noise well
- **Cons**: More complex to implement
- **Use**: When each evaluation is expensive

---

## ⚠️ Common Pitfalls

1. **Overfitting**: Score > 15 with few trades may be overfitted
2. **Low Trades**: trades_count < 5 is not statistically significant
3. **Invalid Params**: Ensure short_window < long_window
4. **Data Issues**: Check that interval has cached data

---

## 🎯 Success Criteria

Consider optimization successful when:
- Score > 10
- Sharpe Ratio > 1.5
- Total Return > 10%
- trades_count >= 10
- Results validated on different date ranges

