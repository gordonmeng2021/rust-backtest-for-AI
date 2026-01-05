#!/usr/bin/env python3
"""
🚀 AI Agent Strategy Optimizer for Rust Backtest Engine
========================================================
This script provides an intelligent optimization loop that:
1. Tests multiple strategies (MA Crossover, RSI Mean Reversion)
2. Tests multiple timeframes (5m, 15m, 1h, day)
3. Runs grid search + intelligent refinement
4. Outputs structured results for AI agent consumption

Usage:
    conda activate auto
    python optimizer.py --mode grid        # Full grid search
    python optimizer.py --mode quick       # Quick optimization (fewer iterations)
    python optimizer.py --mode single      # Single test with current config
    python optimizer.py --mode refine      # Refine around best known params
"""

import subprocess
import json
import os
import csv
import itertools
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Tuple, Optional
from dataclasses import dataclass, asdict
import re

# ============================================================================
# CONFIGURATION
# ============================================================================

PROJECT_DIR = Path("/Users/meng/Documents/rust-backtest-for-AI")
CONFIG_FILE = PROJECT_DIR / "config.json"
RESULTS_FILE = PROJECT_DIR / "optimization_results.csv"
BEST_CONFIG_FILE = PROJECT_DIR / "best_config.json"
CARGO_ENV = os.path.expanduser("~/.cargo/env")

# Parameter search spaces - INCLUDES CREATIVE STRATEGIES FOR 2025
PARAM_GRID = {
    "moving_average_crossover": {
        "short_window": [5, 8, 10, 12, 15, 20],
        "long_window": [20, 25, 30, 40, 50, 60],
        "stop_loss_pct": [0.03, 0.05, 0.07, 0.10],
        "take_profit_pct": [0.10, 0.15, 0.20, 0.25, 0.30],
        "position_size_pct": [0.15, 0.20, 0.25, 0.30, 0.35],
    },
    "rsi_mean_reversion": {
        "short_window": [10, 14, 20],  # RSI period
        "long_window": [30, 50, 70],   # Not used but required
        "stop_loss_pct": [0.03, 0.05, 0.07, 0.10],
        "take_profit_pct": [0.10, 0.15, 0.20, 0.25],
        "position_size_pct": [0.15, 0.20, 0.25, 0.30],
    },
    # 🎨 CREATIVE STRATEGY: Volatility Breakout (ATR-based)
    "volatility_breakout": {
        "short_window": [10, 14, 20, 25],  # ATR period
        "long_window": [20, 25, 30, 35],   # Used for multiplier (divided by 10)
        "stop_loss_pct": [0.03, 0.05, 0.07],
        "take_profit_pct": [0.12, 0.18, 0.25, 0.35],
        "position_size_pct": [0.20, 0.25, 0.30],
    },
    # 🎨 CREATIVE STRATEGY: Momentum Acceleration
    "momentum_acceleration": {
        "short_window": [5, 8, 10, 12],   # Momentum period
        "long_window": [15, 21, 30],      # Smoothing period (divided by 3)
        "stop_loss_pct": [0.04, 0.06, 0.08],
        "take_profit_pct": [0.15, 0.22, 0.30],
        "position_size_pct": [0.20, 0.25, 0.30],
    },
    # 🎨 CREATIVE STRATEGY: Price Channel Breakout (Donchian)
    "price_channel_breakout": {
        "short_window": [5, 8, 10, 12],   # Exit period (shorter)
        "long_window": [20, 30, 40, 55],  # Entry period (longer)
        "stop_loss_pct": [0.04, 0.06, 0.08],
        "take_profit_pct": [0.15, 0.25, 0.35],
        "position_size_pct": [0.20, 0.25, 0.30],
    },
    # 🎨 CREATIVE STRATEGY: Volume-Price Trend
    "volume_price_trend": {
        "short_window": [8, 12, 15, 20],  # Trend period
        "long_window": [20, 30, 40],      # Volume period
        "stop_loss_pct": [0.04, 0.06, 0.08],
        "take_profit_pct": [0.12, 0.20, 0.28],
        "position_size_pct": [0.20, 0.25, 0.30],
    },
}

# Quick search (fewer combinations) - ALL STRATEGIES FOR 2025
PARAM_GRID_QUICK = {
    "moving_average_crossover": {
        "short_window": [5, 10, 15],
        "long_window": [25, 35, 50],
        "stop_loss_pct": [0.03, 0.05, 0.07],
        "take_profit_pct": [0.12, 0.18, 0.25],
        "position_size_pct": [0.20, 0.30],
    },
    "rsi_mean_reversion": {
        "short_window": [10, 14],
        "long_window": [30, 50],
        "stop_loss_pct": [0.05, 0.07],
        "take_profit_pct": [0.15, 0.20],
        "position_size_pct": [0.20, 0.25],
    },
    # 🎨 CREATIVE STRATEGIES
    "volatility_breakout": {
        "short_window": [12, 20],
        "long_window": [25, 30],
        "stop_loss_pct": [0.04, 0.06],
        "take_profit_pct": [0.18, 0.28],
        "position_size_pct": [0.25, 0.30],
    },
    "momentum_acceleration": {
        "short_window": [8, 12],
        "long_window": [21, 30],
        "stop_loss_pct": [0.05, 0.07],
        "take_profit_pct": [0.18, 0.28],
        "position_size_pct": [0.25, 0.30],
    },
    "price_channel_breakout": {
        "short_window": [8, 12],
        "long_window": [30, 45],
        "stop_loss_pct": [0.05, 0.07],
        "take_profit_pct": [0.20, 0.32],
        "position_size_pct": [0.25, 0.30],
    },
    "volume_price_trend": {
        "short_window": [12, 18],
        "long_window": [25, 35],
        "stop_loss_pct": [0.05, 0.07],
        "take_profit_pct": [0.15, 0.25],
        "position_size_pct": [0.25, 0.30],
    },
}

# Symbol universes to test
SYMBOL_UNIVERSES = {
    "tech_giants": ["AAPL", "MSFT", "GOOGL", "AMZN", "META"],
    "mega_cap": ["AAPL", "MSFT", "GOOGL"],
    "single_aapl": ["AAPL"],
}

# Timeframes to test
TIMEFRAMES = ["day", "1h", "15m", "5m"]

# Date ranges
DATE_RANGES = {
    "h1_2024": ("2024-01-01", "2024-06-30"),
    "q1_2024": ("2024-01-01", "2024-03-31"),
    "full_2024": ("2024-01-01", "2024-12-31"),
    # 2025 ranges for optimization
    "full_2025": ("2025-01-01", "2025-12-31"),
    "h1_2025": ("2025-01-01", "2025-06-30"),
    "ytd_2025": ("2025-01-01", "2025-01-04"),  # Year to date
}


# ============================================================================
# DATA STRUCTURES
# ============================================================================

@dataclass
class BacktestResult:
    """Result from a single backtest run"""
    iteration: int
    strategy_type: str
    interval: str
    symbols: List[str]
    short_window: int
    long_window: int
    stop_loss_pct: float
    take_profit_pct: float
    position_size_pct: float
    sharpe: float
    total_return: float
    score: float
    trades_count: int
    date_range: str
    timestamp: str
    
    def to_dict(self) -> dict:
        return asdict(self)


@dataclass
class OptimizationState:
    """Tracks the optimization state"""
    best_score: float = -999.0
    best_config: Optional[dict] = None
    best_result: Optional[BacktestResult] = None
    iterations_run: int = 0
    all_results: List[BacktestResult] = None
    
    def __post_init__(self):
        if self.all_results is None:
            self.all_results = []


# ============================================================================
# CORE FUNCTIONS
# ============================================================================

def source_cargo_env() -> str:
    """Get the command prefix to source cargo environment"""
    return f"source {CARGO_ENV} && "


def create_config(
    strategy_type: str,
    short_window: int,
    long_window: int,
    stop_loss_pct: float,
    take_profit_pct: float,
    position_size_pct: float,
    symbols: List[str],
    interval: str = "day",
    start_date: str = "2024-01-01",
    end_date: str = "2024-06-30",
    initial_capital: float = 100000.0
) -> dict:
    """Create a configuration dictionary"""
    return {
        "start_date": start_date,
        "end_date": end_date,
        "symbols": symbols,
        "interval": interval,
        "initial_capital": initial_capital,
        "strategy_params": {
            "strategy_type": strategy_type,
            "short_window": short_window,
            "long_window": long_window,
            "stop_loss_pct": stop_loss_pct,
            "take_profit_pct": take_profit_pct,
            "position_size_pct": position_size_pct
        }
    }


def write_config(config: dict) -> None:
    """Write configuration to config.json"""
    with open(CONFIG_FILE, 'w') as f:
        json.dump(config, f, indent=4)


def run_backtest() -> Optional[dict]:
    """Run the backtest and parse JSON output"""
    cmd = f"{source_cargo_env()}cd {PROJECT_DIR} && cargo run --release 2>&1"
    
    try:
        result = subprocess.run(
            cmd,
            shell=True,
            capture_output=True,
            text=True,
            timeout=120,
            executable='/bin/zsh'
        )
        
        output = result.stdout + result.stderr
        
        # Find the JSON output line
        json_pattern = r'\{"sharpe":[^}]+\}'
        matches = re.findall(json_pattern, output)
        
        if matches:
            return json.loads(matches[-1])
        else:
            print(f"⚠️  No JSON output found in: {output[-500:]}")
            return None
            
    except subprocess.TimeoutExpired:
        print("⚠️  Backtest timed out")
        return None
    except Exception as e:
        print(f"⚠️  Error running backtest: {e}")
        return None


def is_valid_params(short_window: int, long_window: int, stop_loss_pct: float, take_profit_pct: float) -> bool:
    """Check if parameter combination is valid"""
    return (
        short_window < long_window and
        stop_loss_pct < take_profit_pct and
        stop_loss_pct > 0 and
        take_profit_pct > 0
    )


# ============================================================================
# OPTIMIZATION STRATEGIES
# ============================================================================

def grid_search(
    state: OptimizationState,
    strategy_type: str,
    symbols: List[str],
    interval: str = "day",
    date_range: Tuple[str, str] = ("2024-01-01", "2024-06-30"),
    param_grid: dict = None,
    verbose: bool = True
) -> OptimizationState:
    """Perform grid search optimization"""
    
    if param_grid is None:
        param_grid = PARAM_GRID.get(strategy_type, PARAM_GRID["moving_average_crossover"])
    
    # Generate all combinations
    keys = list(param_grid.keys())
    values = [param_grid[k] for k in keys]
    combinations = list(itertools.product(*values))
    
    # Filter invalid combinations
    valid_combinations = []
    for combo in combinations:
        params = dict(zip(keys, combo))
        if is_valid_params(
            params["short_window"],
            params["long_window"],
            params["stop_loss_pct"],
            params["take_profit_pct"]
        ):
            valid_combinations.append(params)
    
    total = len(valid_combinations)
    print(f"\n🔍 Grid Search: {strategy_type} | {interval} | {len(symbols)} symbols")
    print(f"   Testing {total} valid parameter combinations...\n")
    
    for i, params in enumerate(valid_combinations):
        state.iterations_run += 1
        
        # Create and write config
        config = create_config(
            strategy_type=strategy_type,
            symbols=symbols,
            interval=interval,
            start_date=date_range[0],
            end_date=date_range[1],
            **params
        )
        write_config(config)
        
        # Run backtest
        result_json = run_backtest()
        
        if result_json:
            score = result_json.get("score", -999)
            sharpe = result_json.get("sharpe", 0)
            total_return = result_json.get("total_return", 0)
            trades_count = result_json.get("trades_count", 0)
            
            # Create result object
            result = BacktestResult(
                iteration=state.iterations_run,
                strategy_type=strategy_type,
                interval=interval,
                symbols=symbols,
                short_window=params["short_window"],
                long_window=params["long_window"],
                stop_loss_pct=params["stop_loss_pct"],
                take_profit_pct=params["take_profit_pct"],
                position_size_pct=params["position_size_pct"],
                sharpe=sharpe,
                total_return=total_return,
                score=score,
                trades_count=trades_count,
                date_range=f"{date_range[0]}_{date_range[1]}",
                timestamp=datetime.now().isoformat()
            )
            state.all_results.append(result)
            
            # Check if best
            is_best = score > state.best_score and trades_count >= 5
            if is_best:
                state.best_score = score
                state.best_config = config
                state.best_result = result
                marker = "🏆 NEW BEST!"
            else:
                marker = ""
            
            if verbose:
                print(f"   [{i+1}/{total}] short={params['short_window']:2d} long={params['long_window']:2d} "
                      f"SL={params['stop_loss_pct']:.0%} TP={params['take_profit_pct']:.0%} "
                      f"→ Score: {score:7.2f} | Sharpe: {sharpe:5.2f} | Return: {total_return:6.2f}% "
                      f"| Trades: {trades_count:2d} {marker}")
        else:
            if verbose:
                print(f"   [{i+1}/{total}] ❌ Failed")
    
    return state


def run_full_optimization(quick: bool = False, year: str = "2025") -> OptimizationState:
    """Run full optimization across all strategies and timeframes"""
    
    state = OptimizationState()
    param_grids = PARAM_GRID_QUICK if quick else PARAM_GRID
    
    # Select date range based on year
    if year == "2025":
        date_range = DATE_RANGES.get("full_2025", ("2025-01-01", "2025-12-31"))
    else:
        date_range = DATE_RANGES.get("h1_2024", ("2024-01-01", "2024-06-30"))
    
    # For 2025, only use daily data (most reliable)
    timeframes = ["day"] if year == "2025" else TIMEFRAMES
    
    print("\n" + "="*70)
    print(f"🚀 FULL OPTIMIZATION RUN - {year}")
    print("="*70)
    print(f"   Mode: {'QUICK' if quick else 'FULL'}")
    print(f"   Date Range: {date_range[0]} to {date_range[1]}")
    print(f"   Strategies: {list(param_grids.keys())}")
    print(f"   Timeframes: {timeframes}")
    print(f"   Symbol Universe: tech_giants")
    print("="*70 + "\n")
    
    symbols = SYMBOL_UNIVERSES["tech_giants"]
    
    for strategy_type in param_grids.keys():
        for interval in timeframes:
            print(f"\n{'─'*60}")
            print(f"📊 Strategy: {strategy_type} | Interval: {interval}")
            print(f"{'─'*60}")
            
            state = grid_search(
                state=state,
                strategy_type=strategy_type,
                symbols=symbols,
                interval=interval,
                date_range=date_range,
                param_grid=param_grids[strategy_type],
                verbose=True
            )
            
            # Save intermediate results
            save_results(state)
    
    return state


def run_single_test() -> Optional[dict]:
    """Run a single test with current config"""
    print("\n🧪 Running single backtest with current config.json...")
    result = run_backtest()
    if result:
        print(f"\n📊 Result: {json.dumps(result, indent=2)}")
    return result


# ============================================================================
# RESULTS MANAGEMENT
# ============================================================================

def save_results(state: OptimizationState) -> None:
    """Save results to CSV and best config to JSON"""
    
    # Save all results to CSV
    if state.all_results:
        fieldnames = list(asdict(state.all_results[0]).keys())
        
        with open(RESULTS_FILE, 'w', newline='') as f:
            writer = csv.DictWriter(f, fieldnames=fieldnames)
            writer.writeheader()
            for result in state.all_results:
                row = result.to_dict()
                row['symbols'] = ','.join(row['symbols'])
                writer.writerow(row)
        
        print(f"\n💾 Results saved to: {RESULTS_FILE}")
    
    # Save best config
    if state.best_config:
        with open(BEST_CONFIG_FILE, 'w') as f:
            json.dump(state.best_config, f, indent=4)
        print(f"💾 Best config saved to: {BEST_CONFIG_FILE}")


def print_summary(state: OptimizationState) -> None:
    """Print optimization summary"""
    
    print("\n" + "="*70)
    print("📊 OPTIMIZATION SUMMARY")
    print("="*70)
    
    print(f"\n   Total iterations: {state.iterations_run}")
    print(f"   Best score: {state.best_score:.4f}")
    
    if state.best_result:
        r = state.best_result
        print(f"\n   🏆 BEST CONFIGURATION:")
        print(f"      Strategy: {r.strategy_type}")
        print(f"      Interval: {r.interval}")
        print(f"      Short Window: {r.short_window}")
        print(f"      Long Window: {r.long_window}")
        print(f"      Stop Loss: {r.stop_loss_pct:.1%}")
        print(f"      Take Profit: {r.take_profit_pct:.1%}")
        print(f"      Position Size: {r.position_size_pct:.1%}")
        print(f"\n   📈 PERFORMANCE:")
        print(f"      Score: {r.score:.4f}")
        print(f"      Sharpe Ratio: {r.sharpe:.4f}")
        print(f"      Total Return: {r.total_return:.2f}%")
        print(f"      Trades: {r.trades_count}")
    
    # Top 5 results
    if len(state.all_results) > 5:
        print(f"\n   📊 TOP 5 CONFIGURATIONS:")
        sorted_results = sorted(state.all_results, key=lambda x: x.score, reverse=True)
        for i, r in enumerate(sorted_results[:5], 1):
            print(f"      {i}. Score: {r.score:7.2f} | {r.strategy_type} | {r.interval} | "
                  f"short={r.short_window} long={r.long_window}")
    
    print("\n" + "="*70)
    
    # Output JSON for AI agent
    if state.best_result:
        ai_output = {
            "optimization_complete": True,
            "iterations": state.iterations_run,
            "best_score": state.best_score,
            "best_config": state.best_config,
            "best_metrics": {
                "sharpe": state.best_result.sharpe,
                "total_return": state.best_result.total_return,
                "trades_count": state.best_result.trades_count
            }
        }
        print(f"\n🤖 AI AGENT OUTPUT (JSON):")
        print(json.dumps(ai_output, indent=2))


# ============================================================================
# MAIN
# ============================================================================

def main():
    """Main entry point"""
    import sys
    
    # Parse mode and year from command line
    mode = "quick"  # Default mode
    year = "2025"   # Default to 2025
    
    if len(sys.argv) > 1:
        if "--mode" in sys.argv:
            idx = sys.argv.index("--mode")
            if idx + 1 < len(sys.argv):
                mode = sys.argv[idx + 1]
        elif sys.argv[1] in ["grid", "quick", "single", "refine", "2025", "2024"]:
            if sys.argv[1] in ["2025", "2024"]:
                year = sys.argv[1]
            else:
                mode = sys.argv[1]
        
        if "--year" in sys.argv:
            idx = sys.argv.index("--year")
            if idx + 1 < len(sys.argv):
                year = sys.argv[idx + 1]
        
        # Check for year in args
        if "2024" in sys.argv:
            year = "2024"
        if "2025" in sys.argv:
            year = "2025"
    
    print("\n" + "🚀"*35)
    print("     AI AGENT STRATEGY OPTIMIZER")
    print(f"    🎯 Optimizing for {year}")
    print("     Rust Backtest Engine Integration")
    print("🚀"*35 + "\n")
    
    if mode == "single":
        run_single_test()
    elif mode == "grid":
        state = run_full_optimization(quick=False, year=year)
        save_results(state)
        print_summary(state)
    elif mode == "quick":
        state = run_full_optimization(quick=True, year=year)
        save_results(state)
        print_summary(state)
    elif mode == "refine":
        # Load previous best and refine around it
        print("🔧 Refine mode - loading best config and refining...")
        if BEST_CONFIG_FILE.exists():
            with open(BEST_CONFIG_FILE) as f:
                best = json.load(f)
            print(f"   Loaded: {best}")
            # TODO: Implement refinement logic
        else:
            print("   No previous best config found. Run 'quick' or 'grid' first.")
    else:
        print(f"Unknown mode: {mode}")
        print("Usage: python optimizer.py [single|quick|grid|refine] [--year 2025|2024]")


if __name__ == "__main__":
    main()

