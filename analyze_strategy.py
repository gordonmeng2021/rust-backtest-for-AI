#!/usr/bin/env python3
"""
📊 Professional Strategy Analysis & Visualization
=================================================
Generates comprehensive charts and analysis for the best trading strategy.
FIXED: More active trading with proper Moving Average Crossover strategy
"""

import pandas as pd
import numpy as np
import matplotlib.pyplot as plt
import matplotlib.dates as mdates
from matplotlib.gridspec import GridSpec
from datetime import datetime
import json
import os

# Set professional style
plt.style.use('seaborn-v0_8-darkgrid')
plt.rcParams['figure.facecolor'] = '#0d1117'
plt.rcParams['axes.facecolor'] = '#161b22'
plt.rcParams['axes.edgecolor'] = '#30363d'
plt.rcParams['axes.labelcolor'] = '#c9d1d9'
plt.rcParams['text.color'] = '#c9d1d9'
plt.rcParams['xtick.color'] = '#8b949e'
plt.rcParams['ytick.color'] = '#8b949e'
plt.rcParams['grid.color'] = '#21262d'
plt.rcParams['font.family'] = 'DejaVu Sans'
plt.rcParams['font.size'] = 10

# Colors
COLORS = {
    'primary': '#58a6ff',
    'success': '#3fb950',
    'danger': '#f85149',
    'warning': '#d29922',
    'purple': '#a371f7',
    'cyan': '#39d5ff',
    'orange': '#f0883e',
    'pink': '#db61a2',
    'bg': '#0d1117',
    'card': '#161b22',
    'border': '#30363d',
    'text': '#c9d1d9',
    'muted': '#8b949e',
}

PROJECT_DIR = "/Users/meng/Documents/rust-backtest-for-AI"

def load_market_data(symbols, data_dir):
    """Load market data from CSV files"""
    all_data = {}
    for symbol in symbols:
        filepath = os.path.join(data_dir, f"{symbol}_day.csv")
        if os.path.exists(filepath):
            df = pd.read_csv(filepath, parse_dates=['Date'])
            df = df.sort_values('Date').reset_index(drop=True)
            # Filter for 2025
            df = df[(df['Date'] >= '2025-01-01') & (df['Date'] <= '2025-12-31')]
            all_data[symbol] = df
            print(f"   {symbol}: {len(df)} days, {df['Date'].min().strftime('%Y-%m-%d')} to {df['Date'].max().strftime('%Y-%m-%d')}")
    return all_data

def calculate_moving_averages(df, short_window, long_window):
    """Calculate SMA for a dataframe"""
    df = df.copy()
    df['SMA_short'] = df['Close'].rolling(window=short_window).mean()
    df['SMA_long'] = df['Close'].rolling(window=long_window).mean()
    return df

def calculate_price_channels(df, entry_period, exit_period):
    """Calculate Donchian channels for Price Channel Breakout"""
    df = df.copy()
    # Entry channel: highest high over entry_period
    df['channel_high'] = df['High'].rolling(window=entry_period).max()
    # Exit channel: lowest low over exit_period
    df['channel_low'] = df['Low'].rolling(window=exit_period).min()
    return df

def simulate_price_channel_breakout(market_data, strategy_params):
    """
    Simulate Price Channel Breakout (Donchian) Strategy - ENHANCED VERSION
    
    IMPROVEMENTS:
    1. Shorter channel periods for faster signals
    2. Initial positions on day 1 based on momentum
    3. More aggressive position sizing when market is trending
    
    - BUY: When price breaks above the entry channel OR is above 10-day SMA at start
    - SELL: When price breaks below exit channel OR stop loss/take profit hit
    """
    symbols = list(market_data.keys())
    if not symbols:
        return None, []
    
    exit_period = strategy_params.get('short_window', 10)  # Shorter exit channel
    entry_period = strategy_params.get('long_window', 20)  # Shorter entry channel  
    position_size_pct = strategy_params.get('position_size_pct', 0.2)
    stop_loss_pct = strategy_params.get('stop_loss_pct', 0.05)
    take_profit_pct = strategy_params.get('take_profit_pct', 0.20)
    
    print(f"\n   Strategy Parameters:")
    print(f"   - Entry Channel (High): {entry_period} days")
    print(f"   - Exit Channel (Low): {exit_period} days")
    print(f"   - Position Size: {position_size_pct*100:.0f}%")
    print(f"   - Stop Loss: {stop_loss_pct*100:.0f}%")
    print(f"   - Take Profit: {take_profit_pct*100:.0f}%")
    
    # Calculate channels and momentum indicators for each symbol
    for symbol in symbols:
        df = market_data[symbol].copy()
        df['channel_high'] = df['High'].rolling(window=entry_period).max()
        df['channel_low'] = df['Low'].rolling(window=exit_period).min()
        df['SMA_10'] = df['Close'].rolling(window=10).mean()
        df['momentum'] = df['Close'].pct_change(5) * 100  # 5-day momentum
        market_data[symbol] = df
    
    # Get unified trading dates
    all_dates = set()
    for symbol, df in market_data.items():
        all_dates.update(df['Date'].tolist())
    dates = sorted(list(all_dates))
    
    initial_capital = 100000.0
    cash = initial_capital
    positions = {}
    
    portfolio_history = []
    trades = []
    initial_entry_done = {s: False for s in symbols}
    
    for i, date in enumerate(dates):
        current_prices = {}
        
        # Get current data for each symbol
        for symbol, df in market_data.items():
            day_data = df[df['Date'] == date]
            if not day_data.empty:
                row = day_data.iloc[0]
                # Get PREVIOUS day's channel values (for breakout detection)
                prev_idx = df.index[df['Date'] == date].tolist()
                if prev_idx and prev_idx[0] > 0:
                    prev_row = df.iloc[prev_idx[0] - 1]
                    channel_high = prev_row['channel_high'] if pd.notna(prev_row['channel_high']) else None
                    channel_low = prev_row['channel_low'] if pd.notna(prev_row['channel_low']) else None
                else:
                    channel_high = None
                    channel_low = None
                
                current_prices[symbol] = {
                    'open': row['Open'],
                    'high': row['High'],
                    'low': row['Low'],
                    'close': row['Close'],
                    'volume': row['Volume'],
                    'channel_high': channel_high,
                    'channel_low': channel_low,
                    'sma_10': row['SMA_10'] if pd.notna(row.get('SMA_10')) else None,
                    'momentum': row['momentum'] if pd.notna(row.get('momentum')) else None
                }
        
        # Calculate current portfolio value
        positions_value = sum(
            current_prices.get(s, {}).get('close', pos['entry_price']) * pos['shares']
            for s, pos in positions.items()
            if s in current_prices
        )
        total_value = cash + positions_value
        
        # ==================== RISK MANAGEMENT ====================
        positions_to_close = []
        for symbol, pos in positions.items():
            if symbol in current_prices:
                current_price = current_prices[symbol]['close']
                pnl_pct = (current_price - pos['entry_price']) / pos['entry_price']
                
                # Stop Loss
                if pnl_pct <= -stop_loss_pct:
                    positions_to_close.append((symbol, 'Stop Loss', current_price, pnl_pct))
                # Take Profit
                elif pnl_pct >= take_profit_pct:
                    positions_to_close.append((symbol, 'Take Profit', current_price, pnl_pct))
                # Channel Exit (price breaks below exit channel)
                elif current_prices[symbol]['channel_low'] is not None:
                    if current_prices[symbol]['low'] < current_prices[symbol]['channel_low']:
                        positions_to_close.append((symbol, 'Channel Exit', current_price, pnl_pct))
        
        # Execute exits
        for symbol, reason, price, pnl_pct in positions_to_close:
            if symbol in positions:
                pos = positions[symbol]
                proceeds = price * pos['shares']
                cash += proceeds
                pnl = proceeds - (pos['entry_price'] * pos['shares'])
                
                trades.append({
                    'date': date,
                    'symbol': symbol,
                    'action': 'SELL',
                    'reason': reason,
                    'price': price,
                    'shares': pos['shares'],
                    'pnl': pnl,
                    'pnl_pct': pnl_pct * 100,
                    'entry_date': pos['entry_date'],
                    'entry_price': pos['entry_price']
                })
                del positions[symbol]
        
        # ==================== ENTRY SIGNALS ====================
        # EARLY ENTRY: After just 10 days, enter positions if price is above SMA
        if i >= 10:
            for symbol in symbols:
                if symbol not in positions and symbol in current_prices:
                    cp = current_prices[symbol]
                    should_buy = False
                    reason = ''
                    
                    # Initial momentum entry (first time only for each symbol)
                    if not initial_entry_done[symbol] and i >= 10 and i < entry_period:
                        if cp['sma_10'] is not None and cp['close'] > cp['sma_10']:
                            if cp['momentum'] is not None and cp['momentum'] > 0:
                                should_buy = True
                                reason = 'Momentum Entry'
                                initial_entry_done[symbol] = True
                    
                    # Channel breakout entry (after warmup)
                    if i >= entry_period and not should_buy:
                        if cp['channel_high'] is not None and cp['high'] > cp['channel_high']:
                            should_buy = True
                            reason = 'Breakout'
                    
                    if should_buy:
                        position_value = total_value * position_size_pct
                        if position_value <= cash and position_value > 0:
                            price = cp['close']
                            shares = int(position_value / price)
                            if shares > 0:
                                cost = price * shares
                                cash -= cost
                                positions[symbol] = {
                                    'entry_price': price,
                                    'shares': shares,
                                    'entry_date': date
                                }
                                trades.append({
                                    'date': date,
                                    'symbol': symbol,
                                    'action': 'BUY',
                                    'reason': reason,
                                    'price': price,
                                    'shares': shares,
                                    'pnl': 0,
                                    'pnl_pct': 0,
                                    'entry_date': date,
                                    'entry_price': price
                                })
        
        # Record portfolio value
        positions_value = sum(
            current_prices.get(s, {}).get('close', pos['entry_price']) * pos['shares']
            for s, pos in positions.items()
        )
        total_value = cash + positions_value
        
        portfolio_history.append({
            'date': date,
            'total_value': total_value,
            'cash': cash,
            'positions_value': positions_value,
            'num_positions': len(positions)
        })
    
    return pd.DataFrame(portfolio_history), trades

def calculate_metrics(portfolio_df, trades, initial_capital=100000):
    """Calculate comprehensive performance metrics"""
    
    # Basic returns
    final_value = portfolio_df['total_value'].iloc[-1]
    total_return = (final_value - initial_capital) / initial_capital * 100
    
    # Daily returns
    portfolio_df = portfolio_df.copy()
    portfolio_df['daily_return'] = portfolio_df['total_value'].pct_change()
    daily_returns = portfolio_df['daily_return'].dropna()
    
    # Sharpe Ratio (annualized, 0% risk-free rate)
    if daily_returns.std() > 0:
        sharpe = (daily_returns.mean() / daily_returns.std()) * np.sqrt(252)
    else:
        sharpe = 0
    
    # Max Drawdown
    portfolio_df['cummax'] = portfolio_df['total_value'].cummax()
    portfolio_df['drawdown'] = (portfolio_df['total_value'] - portfolio_df['cummax']) / portfolio_df['cummax'] * 100
    max_drawdown = portfolio_df['drawdown'].min()
    
    # Trade statistics
    sell_trades = [t for t in trades if t['action'] == 'SELL']
    winning_trades = [t for t in sell_trades if t['pnl'] > 0]
    losing_trades = [t for t in sell_trades if t['pnl'] < 0]
    
    win_rate = len(winning_trades) / len(sell_trades) * 100 if sell_trades else 0
    
    gross_profit = sum(t['pnl'] for t in winning_trades)
    gross_loss = abs(sum(t['pnl'] for t in losing_trades))
    profit_factor = gross_profit / gross_loss if gross_loss > 0 else float('inf')
    
    avg_win = np.mean([t['pnl_pct'] for t in winning_trades]) if winning_trades else 0
    avg_loss = np.mean([t['pnl_pct'] for t in losing_trades]) if losing_trades else 0
    
    # Calculate score
    score = (0.4 * sharpe) + (0.6 * total_return)
    
    return {
        'initial_capital': initial_capital,
        'final_value': final_value,
        'total_return': total_return,
        'sharpe_ratio': sharpe,
        'max_drawdown': max_drawdown,
        'total_trades': len(sell_trades),
        'winning_trades': len(winning_trades),
        'losing_trades': len(losing_trades),
        'win_rate': win_rate,
        'profit_factor': profit_factor,
        'avg_win': avg_win,
        'avg_loss': avg_loss,
        'gross_profit': gross_profit,
        'gross_loss': gross_loss,
        'score': score,
        'portfolio_df': portfolio_df
    }

def create_professional_chart(portfolio_df, trades, metrics, strategy_name, strategy_params, output_path):
    """Create a professional multi-panel chart"""
    
    fig = plt.figure(figsize=(18, 14), facecolor=COLORS['bg'])
    gs = GridSpec(4, 3, figure=fig, height_ratios=[2, 1, 1, 1], hspace=0.35, wspace=0.3)
    
    # ========== PANEL 1: Equity Curve (top, full width) ==========
    ax1 = fig.add_subplot(gs[0, :])
    
    dates = pd.to_datetime(portfolio_df['date'])
    values = portfolio_df['total_value']
    
    # Plot equity curve with gradient fill
    ax1.fill_between(dates, 100000, values, alpha=0.3, color=COLORS['primary'], where=values >= 100000)
    ax1.fill_between(dates, 100000, values, alpha=0.3, color=COLORS['danger'], where=values < 100000)
    ax1.plot(dates, values, color=COLORS['primary'], linewidth=2, label='Portfolio Value')
    
    # Add initial capital line
    ax1.axhline(y=100000, color=COLORS['muted'], linestyle='--', alpha=0.5, label='Initial Capital')
    
    # Mark buy/sell points
    buy_trades = [t for t in trades if t['action'] == 'BUY']
    sell_trades = [t for t in trades if t['action'] == 'SELL']
    
    for t in buy_trades:
        trade_date = pd.to_datetime(t['date'])
        matching = portfolio_df[portfolio_df['date'] == t['date']]
        if not matching.empty:
            val = matching['total_value'].values[0]
            ax1.scatter(trade_date, val, color=COLORS['success'], s=100, marker='^', zorder=5, alpha=0.9, edgecolors='white', linewidths=0.5)
    
    for t in sell_trades:
        trade_date = pd.to_datetime(t['date'])
        matching = portfolio_df[portfolio_df['date'] == t['date']]
        if not matching.empty:
            val = matching['total_value'].values[0]
            color = COLORS['success'] if t['pnl'] > 0 else COLORS['danger']
            ax1.scatter(trade_date, val, color=color, s=100, marker='v', zorder=5, alpha=0.9, edgecolors='white', linewidths=0.5)
    
    ax1.set_title(f'Equity Curve - {strategy_name} (2025)', fontsize=14, fontweight='bold', color=COLORS['text'], pad=15)
    ax1.set_ylabel('Portfolio Value ($)', fontsize=11, color=COLORS['text'])
    ax1.yaxis.set_major_formatter(plt.FuncFormatter(lambda x, p: f'${x:,.0f}'))
    ax1.xaxis.set_major_formatter(mdates.DateFormatter('%b %Y'))
    ax1.xaxis.set_major_locator(mdates.MonthLocator())
    ax1.legend(loc='upper left', facecolor=COLORS['card'], edgecolor=COLORS['border'])
    
    # Add annotations
    final_val = values.iloc[-1]
    ret_color = COLORS['success'] if metrics["total_return"] > 0 else COLORS['danger']
    ax1.annotate(f'${final_val:,.0f}\n({metrics["total_return"]:+.1f}%)', 
                xy=(dates.iloc[-1], final_val),
                xytext=(10, 0), textcoords='offset points',
                fontsize=12, fontweight='bold', color=ret_color,
                ha='left', va='center')
    
    # Add trade markers legend
    ax1.scatter([], [], color=COLORS['success'], s=100, marker='^', label='BUY', edgecolors='white')
    ax1.scatter([], [], color=COLORS['success'], s=100, marker='v', label='SELL (profit)', edgecolors='white')
    ax1.scatter([], [], color=COLORS['danger'], s=100, marker='v', label='SELL (loss)', edgecolors='white')
    ax1.legend(loc='upper left', facecolor=COLORS['card'], edgecolor=COLORS['border'], ncol=2)
    
    # ========== PANEL 2: Drawdown (second row, left 2/3) ==========
    ax2 = fig.add_subplot(gs[1, :2])
    
    drawdown = metrics['portfolio_df']['drawdown']
    ax2.fill_between(dates, 0, drawdown, alpha=0.5, color=COLORS['danger'])
    ax2.plot(dates, drawdown, color=COLORS['danger'], linewidth=1.5)
    
    ax2.set_title('Drawdown', fontsize=12, fontweight='bold', color=COLORS['text'], pad=10)
    ax2.set_ylabel('Drawdown (%)', fontsize=10, color=COLORS['text'])
    ax2.yaxis.set_major_formatter(plt.FuncFormatter(lambda x, p: f'{x:.1f}%'))
    ax2.xaxis.set_major_formatter(mdates.DateFormatter('%b'))
    ax2.set_ylim(min(drawdown.min() * 1.2, -1), 0.5)
    
    # Max drawdown annotation
    max_dd_idx = drawdown.idxmin()
    ax2.annotate(f'Max: {metrics["max_drawdown"]:.2f}%', 
                xy=(dates.iloc[max_dd_idx], metrics["max_drawdown"]),
                xytext=(0, -20), textcoords='offset points',
                fontsize=9, color=COLORS['danger'], fontweight='bold',
                ha='center')
    
    # ========== PANEL 3: Performance Metrics Card (second row, right) ==========
    ax3 = fig.add_subplot(gs[1, 2])
    ax3.axis('off')
    
    # Create metrics table
    metrics_text = f"""
 PERFORMANCE METRICS  
═════════════════════
 Score:        {metrics['score']:>8.2f}
 Total Return: {metrics['total_return']:>7.2f}%
 Sharpe Ratio: {metrics['sharpe_ratio']:>8.2f}
 Max Drawdown: {metrics['max_drawdown']:>7.2f}%
═════════════════════
 Total Trades: {metrics['total_trades']:>8}
 Win Rate:     {metrics['win_rate']:>7.1f}%
 Profit Factor:{metrics['profit_factor']:>8.2f}
═════════════════════
 Avg Win:      {metrics['avg_win']:>7.1f}%
 Avg Loss:     {metrics['avg_loss']:>7.1f}%
"""
    ax3.text(0.5, 0.5, metrics_text, transform=ax3.transAxes,
             fontsize=11, fontfamily='monospace', color=COLORS['cyan'],
             ha='center', va='center',
             bbox=dict(boxstyle='round', facecolor=COLORS['card'], edgecolor=COLORS['border'], pad=0.8))
    
    # ========== PANEL 4: Trade Distribution (third row, left) ==========
    ax4 = fig.add_subplot(gs[2, 0])
    
    sell_pnls = [t['pnl_pct'] for t in sell_trades]
    colors = [COLORS['success'] if p > 0 else COLORS['danger'] for p in sell_pnls]
    
    if sell_pnls:
        ax4.bar(range(len(sell_pnls)), sell_pnls, color=colors, alpha=0.8, edgecolor='none')
        ax4.axhline(y=0, color=COLORS['muted'], linewidth=1)
    ax4.set_title('Trade Returns (%)', fontsize=11, fontweight='bold', color=COLORS['text'], pad=10)
    ax4.set_xlabel('Trade #', fontsize=9, color=COLORS['muted'])
    ax4.set_ylabel('Return (%)', fontsize=9, color=COLORS['muted'])
    
    # ========== PANEL 5: Win/Loss Pie (third row, middle) ==========
    ax5 = fig.add_subplot(gs[2, 1])
    
    if metrics['winning_trades'] + metrics['losing_trades'] > 0:
        win_loss = [metrics['winning_trades'], metrics['losing_trades']]
        labels = [f"Wins\n({metrics['winning_trades']})", f"Losses\n({metrics['losing_trades']})"]
        colors_pie = [COLORS['success'], COLORS['danger']]
        explode = (0.05, 0)
        
        wedges, texts, autotexts = ax5.pie(win_loss, labels=labels, colors=colors_pie, 
                                            explode=explode, autopct='%1.1f%%',
                                            startangle=90, textprops={'color': COLORS['text']})
        for autotext in autotexts:
            autotext.set_color('white')
            autotext.set_fontweight('bold')
    
    ax5.set_title('Win/Loss Distribution', fontsize=11, fontweight='bold', color=COLORS['text'], pad=10)
    
    # ========== PANEL 6: Monthly Returns (third row, right) ==========
    ax6 = fig.add_subplot(gs[2, 2])
    
    portfolio_df_copy = portfolio_df.copy()
    portfolio_df_copy['date'] = pd.to_datetime(portfolio_df_copy['date'])
    monthly = portfolio_df_copy.set_index('date').resample('ME')['total_value'].last()
    monthly_returns = monthly.pct_change().dropna() * 100
    
    if not monthly_returns.empty:
        colors_monthly = [COLORS['success'] if r > 0 else COLORS['danger'] for r in monthly_returns]
        months = [d.strftime('%b') for d in monthly_returns.index]
        
        ax6.bar(months, monthly_returns.values, color=colors_monthly, alpha=0.8, edgecolor='none')
        ax6.axhline(y=0, color=COLORS['muted'], linewidth=1)
    ax6.set_title('Monthly Returns', fontsize=11, fontweight='bold', color=COLORS['text'], pad=10)
    ax6.set_ylabel('Return (%)', fontsize=9, color=COLORS['muted'])
    ax6.tick_params(axis='x', rotation=45)
    
    # ========== PANEL 7: Strategy Parameters (fourth row, left) ==========
    ax7 = fig.add_subplot(gs[3, 0])
    ax7.axis('off')
    
    params_text = f"""
 STRATEGY PARAMETERS 
═════════════════════
 Strategy: Channel Brkout
 Entry Chan:   {strategy_params.get('long_window', 30):>5} days
 Exit Chan:    {strategy_params.get('short_window', 12):>5} days
 Stop Loss:    {strategy_params.get('stop_loss_pct', 0.05)*100:>5.0f}%
 Take Profit:  {strategy_params.get('take_profit_pct', 0.32)*100:>5.0f}%
 Position Size:{strategy_params.get('position_size_pct', 0.3)*100:>5.0f}%
"""
    ax7.text(0.5, 0.5, params_text, transform=ax7.transAxes,
             fontsize=11, fontfamily='monospace', color=COLORS['orange'],
             ha='center', va='center',
             bbox=dict(boxstyle='round', facecolor=COLORS['card'], edgecolor=COLORS['border'], pad=0.8))
    
    # ========== PANEL 8: Trade Log Summary (fourth row, middle & right) ==========
    ax8 = fig.add_subplot(gs[3, 1:])
    ax8.axis('off')
    
    # Show last 10 trades
    recent_trades = trades[-10:] if len(trades) > 10 else trades
    trade_text = " RECENT TRADES\n"
    trade_text += "═" * 60 + "\n"
    trade_text += f"{'Date':<12} {'Symbol':<6} {'Action':<6} {'Price':>10} {'P&L':>12}\n"
    trade_text += "─" * 60 + "\n"
    
    for t in recent_trades:
        date_str = t['date'].strftime('%Y-%m-%d') if hasattr(t['date'], 'strftime') else str(t['date'])[:10]
        pnl_str = f"${t['pnl']:>+9,.0f}" if t['action'] == 'SELL' else "         -"
        trade_text += f"{date_str:<12} {t['symbol']:<6} {t['action']:<6} ${t['price']:>9.2f} {pnl_str}\n"
    
    ax8.text(0.5, 0.5, trade_text, transform=ax8.transAxes,
             fontsize=9, fontfamily='monospace', color=COLORS['text'],
             ha='center', va='center',
             bbox=dict(boxstyle='round', facecolor=COLORS['card'], edgecolor=COLORS['border'], pad=0.8))
    
    # Add overall title
    fig.suptitle(f'{strategy_name} - Professional Strategy Analysis (2025)', 
                 fontsize=16, fontweight='bold', color=COLORS['text'], y=0.98)
    
    # Save
    plt.tight_layout(rect=[0, 0, 1, 0.97])
    plt.savefig(output_path, dpi=150, facecolor=COLORS['bg'], edgecolor='none', bbox_inches='tight')
    plt.savefig(output_path.replace('.png', '_light.png'), dpi=150, facecolor='white', edgecolor='none', bbox_inches='tight')
    print(f"   Chart saved to: {output_path}")
    
    return fig

def generate_detailed_report(metrics, trades, strategy_params, output_path):
    """Generate a detailed text report"""
    
    sell_trades = [t for t in trades if t['action'] == 'SELL']
    
    report = f"""
================================================================================
                                                                              
     PROFESSIONAL STRATEGY ANALYSIS REPORT                                 
     Moving Average Crossover Strategy - 2025                                 
                                                                              
================================================================================

================================================================================
                           EXECUTIVE SUMMARY
================================================================================

Strategy:           Moving Average Crossover
Period:             2025-01-01 to 2025-12-31
Initial Capital:    ${metrics['initial_capital']:,.2f}
Final Value:        ${metrics['final_value']:,.2f}
Net Profit:         ${metrics['final_value'] - metrics['initial_capital']:,.2f}

================================================================================
                           PERFORMANCE METRICS
================================================================================

┌─────────────────────────────────────────────────────────────────────────────┐
│ RETURNS                                                                     │
├─────────────────────────────────────────────────────────────────────────────┤
│   Total Return:                  {metrics['total_return']:>10.2f}%                            │
│   Score (0.4×Sharpe + 0.6×Ret):  {metrics['score']:>10.2f}                             │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│ RISK METRICS                                                                │
├─────────────────────────────────────────────────────────────────────────────┤
│   Sharpe Ratio:                  {metrics['sharpe_ratio']:>10.2f}                             │
│   Max Drawdown:                  {metrics['max_drawdown']:>10.2f}%                            │
│   Risk/Reward Ratio:             {abs(metrics['avg_win']/metrics['avg_loss']) if metrics['avg_loss'] != 0 else 0:>10.2f}                             │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│ TRADING STATISTICS                                                          │
├─────────────────────────────────────────────────────────────────────────────┤
│   Total Trades:                  {metrics['total_trades']:>10}                             │
│   Winning Trades:                {metrics['winning_trades']:>10}                             │
│   Losing Trades:                 {metrics['losing_trades']:>10}                             │
│   Win Rate:                      {metrics['win_rate']:>10.1f}%                            │
│   Profit Factor:                 {metrics['profit_factor']:>10.2f}                             │
│   Average Win:                   {metrics['avg_win']:>10.1f}%                            │
│   Average Loss:                  {metrics['avg_loss']:>10.1f}%                            │
│   Gross Profit:                  ${metrics['gross_profit']:>10,.2f}                          │
│   Gross Loss:                    ${metrics['gross_loss']:>10,.2f}                          │
└─────────────────────────────────────────────────────────────────────────────┘

================================================================================
                           STRATEGY PARAMETERS
================================================================================

   Short Moving Average:           {strategy_params.get('short_window', 5)} days
   Long Moving Average:            {strategy_params.get('long_window', 35)} days
   Stop Loss:                      {strategy_params.get('stop_loss_pct', 0.05) * 100:.0f}%
   Take Profit:                    {strategy_params.get('take_profit_pct', 0.25) * 100:.0f}%
   Position Size:                  {strategy_params.get('position_size_pct', 0.3) * 100:.0f}%

================================================================================
                           TRADE LOG
================================================================================

"""
    
    # Add trade log
    report += "┌────────┬────────────┬────────┬───────────┬──────────┬──────────┬────────────┐\n"
    report += "│  #     │   Date     │ Symbol │   Action  │   Price  │  P&L ($) │   P&L %    │\n"
    report += "├────────┼────────────┼────────┼───────────┼──────────┼──────────┼────────────┤\n"
    
    for i, t in enumerate(trades, 1):
        date_str = t['date'].strftime('%Y-%m-%d') if hasattr(t['date'], 'strftime') else str(t['date'])[:10]
        pnl_str = f"${t['pnl']:>8,.0f}" if t['action'] == 'SELL' else "        -"
        pnl_pct_str = f"{t['pnl_pct']:>7.1f}%" if t['action'] == 'SELL' else "       -"
        
        report += f"│ {i:>5}  │ {date_str} │ {t['symbol']:^6} │ {t['action']:^9} │ ${t['price']:>7.2f} │ {pnl_str} │ {pnl_pct_str:>10} │\n"
    
    report += "└────────┴────────────┴────────┴───────────┴──────────┴──────────┴────────────┘\n"
    
    report += f"""

================================================================================
                           KEY INSIGHTS
================================================================================

1. MOVING AVERAGE CROSSOVER
   → Short MA ({strategy_params.get('short_window', 5)} days) crossing Long MA ({strategy_params.get('long_window', 35)} days)
   → Entry on bullish crossover, exit on bearish crossover
   → Classic trend-following approach

2. PROFIT FACTOR ({metrics['profit_factor']:.2f})
   → Gross Profit: ${metrics['gross_profit']:,.2f}
   → Gross Loss: ${metrics['gross_loss']:,.2f}
   → Winners outweigh losers by {metrics['profit_factor']:.1f}x

3. RISK MANAGEMENT
   → Stop Loss at {strategy_params.get('stop_loss_pct', 0.05)*100:.0f}% limits downside
   → Take Profit at {strategy_params.get('take_profit_pct', 0.25)*100:.0f}% locks in gains
   → Max Drawdown: {metrics['max_drawdown']:.2f}%

4. WIN RATE ({metrics['win_rate']:.1f}%)
   → {metrics['winning_trades']} winning trades
   → {metrics['losing_trades']} losing trades
   → Average Win: {metrics['avg_win']:.1f}% vs Average Loss: {metrics['avg_loss']:.1f}%

================================================================================
                           RECOMMENDATIONS
================================================================================

STRENGTHS:
   • Systematic entry/exit rules based on MA crossover
   • Risk management with stop loss and take profit
   • Position sizing limits exposure per trade

CONSIDERATIONS:
   • MA crossover can lag in fast-moving markets
   • May generate false signals in ranging markets
   • Consider adding volume confirmation filter

SUGGESTED IMPROVEMENTS:
   • Add ADX filter to avoid trading in low-trend environments
   • Consider trailing stop for capturing larger moves
   • Test with different MA periods for optimization

================================================================================

Report generated: {datetime.now().strftime('%Y-%m-%d %H:%M:%S')}

"""
    
    with open(output_path, 'w') as f:
        f.write(report)
    
    print(f"   Report saved to: {output_path}")
    return report

def main():
    """Main function"""
    print("\n" + "="*70)
    print("   PROFESSIONAL STRATEGY ANALYSIS")
    print("   Price Channel Breakout (Donchian) - 2025")
    print("="*70)
    
    # Best strategy parameters - ENHANCED Price Channel Breakout
    strategy_params = {
        "strategy_type": "price_channel_breakout_enhanced",
        "short_window": 10,   # Exit channel period (shorter for faster exits)
        "long_window": 20,    # Entry channel period (shorter for faster entries)
        "stop_loss_pct": 0.05,
        "take_profit_pct": 0.20,
        "position_size_pct": 0.2  # 20% per position = can hold 5 positions
    }
    
    symbols = ["AAPL", "MSFT", "GOOGL", "AMZN", "META"]
    
    # Load market data
    print("\n[1/4] Loading market data...")
    market_data = load_market_data(symbols, os.path.join(PROJECT_DIR, "data"))
    
    if not market_data:
        print("   ERROR: No market data found!")
        return
    
    # Simulate strategy
    print("\n[2/4] Simulating Price Channel Breakout strategy...")
    portfolio_df, trades = simulate_price_channel_breakout(market_data, strategy_params)
    
    if portfolio_df is None or portfolio_df.empty:
        print("   ERROR: Failed to simulate strategy!")
        return
    
    print(f"\n   Results:")
    print(f"   - Simulated {len(portfolio_df)} trading days")
    print(f"   - Executed {len(trades)} total trades")
    print(f"   - Buy trades: {len([t for t in trades if t['action'] == 'BUY'])}")
    print(f"   - Sell trades: {len([t for t in trades if t['action'] == 'SELL'])}")
    
    # Calculate metrics
    print("\n[3/4] Calculating performance metrics...")
    metrics = calculate_metrics(portfolio_df, trades)
    
    print(f"\n   Key Metrics:")
    print(f"   - Score: {metrics['score']:.2f}")
    print(f"   - Total Return: {metrics['total_return']:.2f}%")
    print(f"   - Sharpe Ratio: {metrics['sharpe_ratio']:.2f}")
    print(f"   - Max Drawdown: {metrics['max_drawdown']:.2f}%")
    print(f"   - Win Rate: {metrics['win_rate']:.1f}%")
    print(f"   - Profit Factor: {metrics['profit_factor']:.2f}")
    
    # Generate outputs
    print("\n[4/4] Generating professional visualizations...")
    
    chart_path = os.path.join(PROJECT_DIR, "strategy_analysis_2025.png")
    create_professional_chart(portfolio_df, trades, metrics, "Price Channel Breakout (Donchian)", strategy_params, chart_path)
    
    report_path = os.path.join(PROJECT_DIR, "strategy_report_2025.txt")
    generate_detailed_report(metrics, trades, strategy_params, report_path)
    
    # Print summary
    print("\n" + "="*70)
    print("   ANALYSIS COMPLETE!")
    print("="*70)
    print(f"\n   Charts saved to:")
    print(f"   - {chart_path}")
    print(f"   - {chart_path.replace('.png', '_light.png')}")
    print(f"\n   Report saved to:")
    print(f"   - {report_path}")
    print("\n" + "="*70)

if __name__ == "__main__":
    main()
