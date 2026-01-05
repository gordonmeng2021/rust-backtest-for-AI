#!/bin/bash
# ============================================================================
# 🚀 Automated Strategy Optimizer - Shell Script Version
# ============================================================================
# This script performs grid search optimization for the Rust Backtest Engine.
# It's an alternative to the Python optimizer for environments without Python.
#
# Usage:
#   chmod +x optimize.sh
#   ./optimize.sh
#
# ============================================================================

set -e

# Configuration
PROJECT_DIR="/Users/meng/Documents/rust-backtest-for-AI"
RESULTS_FILE="${PROJECT_DIR}/optimization_results.csv"
BEST_CONFIG_FILE="${PROJECT_DIR}/best_config.json"
CONFIG_FILE="${PROJECT_DIR}/config.json"

# Source Rust environment
source ~/.cargo/env 2>/dev/null || true

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

# Banner
echo ""
echo -e "${CYAN}╔═══════════════════════════════════════════════════════════════╗${NC}"
echo -e "${CYAN}║     🚀 AUTOMATED STRATEGY OPTIMIZER                           ║${NC}"
echo -e "${CYAN}║     Shell Script for Rust Backtest Engine                     ║${NC}"
echo -e "${CYAN}╚═══════════════════════════════════════════════════════════════╝${NC}"
echo ""

# Navigate to project
cd "$PROJECT_DIR"

# Build release version first
echo -e "${YELLOW}📦 Building release version...${NC}"
cargo build --release 2>&1 | tail -1
echo -e "${GREEN}✓ Build complete${NC}"
echo ""

# Initialize results file
echo "iteration,strategy,interval,short,long,sl,tp,size,sharpe,return,score,trades" > "$RESULTS_FILE"

# Parameter grids (reduced for shell script)
STRATEGIES=("moving_average_crossover" "rsi_mean_reversion")
INTERVALS=("day")  # Add "1h" "15m" "5m" for more intervals (requires data)
SHORT_WINDOWS=(5 8 10 12 15)
LONG_WINDOWS=(20 25 30 40 50)
STOP_LOSSES=(0.03 0.05 0.07)
TAKE_PROFITS=(0.12 0.18 0.25)
POSITION_SIZES=(0.20 0.25 0.30)
SYMBOLS='["AAPL", "MSFT", "GOOGL", "AMZN", "META"]'

# Tracking variables
iteration=0
best_score=-999
best_config=""
best_params=""

# Function to run a single backtest
run_backtest() {
    local strategy=$1
    local interval=$2
    local short=$3
    local long=$4
    local sl=$5
    local tp=$6
    local size=$7
    
    # Skip invalid combinations
    if [ $(echo "$short >= $long" | bc) -eq 1 ]; then
        return 1
    fi
    
    if [ $(echo "$sl >= $tp" | bc) -eq 1 ]; then
        return 1
    fi
    
    iteration=$((iteration + 1))
    
    # Generate config
    cat > "$CONFIG_FILE" << EOF
{
    "start_date": "2024-01-01",
    "end_date": "2024-06-30",
    "symbols": $SYMBOLS,
    "interval": "$interval",
    "initial_capital": 100000.0,
    "strategy_params": {
        "strategy_type": "$strategy",
        "short_window": $short,
        "long_window": $long,
        "stop_loss_pct": $sl,
        "take_profit_pct": $tp,
        "position_size_pct": $size
    }
}
EOF
    
    # Run backtest and capture output
    output=$(cargo run --release 2>&1)
    
    # Extract JSON result
    json_line=$(echo "$output" | grep -o '{"sharpe":[^}]*}' | tail -1)
    
    if [ -n "$json_line" ]; then
        # Parse values (using grep/sed since jq might not be available)
        sharpe=$(echo "$json_line" | grep -o '"sharpe":[0-9.-]*' | cut -d: -f2)
        total_return=$(echo "$json_line" | grep -o '"total_return":[0-9.-]*' | cut -d: -f2)
        score=$(echo "$json_line" | grep -o '"score":[0-9.-]*' | cut -d: -f2)
        trades=$(echo "$json_line" | grep -o '"trades_count":[0-9]*' | cut -d: -f2)
        
        # Log result
        echo "$iteration,$strategy,$interval,$short,$long,$sl,$tp,$size,$sharpe,$total_return,$score,$trades" >> "$RESULTS_FILE"
        
        # Check if best (only if trades >= 5)
        if [ "$trades" -ge 5 ]; then
            is_better=$(echo "$score > $best_score" | bc)
            if [ "$is_better" -eq 1 ]; then
                best_score=$score
                best_config=$(cat "$CONFIG_FILE")
                best_params="strategy=$strategy short=$short long=$long SL=$sl TP=$tp"
                echo -e "${GREEN}   [$iteration] 🏆 NEW BEST! Score: $score | $best_params${NC}"
            else
                echo -e "   [$iteration] Score: $score | short=$short long=$long SL=$sl TP=$tp"
            fi
        else
            echo -e "${YELLOW}   [$iteration] Score: $score (only $trades trades - skipped)${NC}"
        fi
        
        return 0
    else
        echo -e "${RED}   [$iteration] ❌ Failed to get result${NC}"
        return 1
    fi
}

# Main optimization loop
total_combinations=0

for strategy in "${STRATEGIES[@]}"; do
    for interval in "${INTERVALS[@]}"; do
        echo ""
        echo -e "${BLUE}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
        echo -e "${BLUE}📊 Testing: $strategy | Interval: $interval${NC}"
        echo -e "${BLUE}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
        
        for short in "${SHORT_WINDOWS[@]}"; do
            for long in "${LONG_WINDOWS[@]}"; do
                for sl in "${STOP_LOSSES[@]}"; do
                    for tp in "${TAKE_PROFITS[@]}"; do
                        for size in "${POSITION_SIZES[@]}"; do
                            run_backtest "$strategy" "$interval" "$short" "$long" "$sl" "$tp" "$size"
                        done
                    done
                done
            done
        done
    done
done

# Save best config
if [ -n "$best_config" ]; then
    echo "$best_config" > "$BEST_CONFIG_FILE"
fi

# Summary
echo ""
echo -e "${CYAN}═══════════════════════════════════════════════════════════════${NC}"
echo -e "${CYAN}                    📊 OPTIMIZATION COMPLETE                   ${NC}"
echo -e "${CYAN}═══════════════════════════════════════════════════════════════${NC}"
echo ""
echo -e "   Total iterations: ${GREEN}$iteration${NC}"
echo -e "   Best score: ${GREEN}$best_score${NC}"
echo -e "   Best params: ${GREEN}$best_params${NC}"
echo ""
echo -e "   📁 Results saved to: ${YELLOW}$RESULTS_FILE${NC}"
echo -e "   📁 Best config saved to: ${YELLOW}$BEST_CONFIG_FILE${NC}"
echo ""

# Output for AI agent
echo -e "${CYAN}🤖 AI AGENT OUTPUT:${NC}"
echo "{\"optimization_complete\":true,\"iterations\":$iteration,\"best_score\":$best_score}"
echo ""

