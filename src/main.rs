//! Rust Backtest Engine - High Performance Trading Strategy Backtester
//! 
//! A CLI-based Rust program that accepts JSON configuration,
//! fetches data from Polygon.io, runs strategy backtests,
//! and outputs performance metrics including a composite Score.

mod analysis;
mod config;
mod data_loader;
mod engine;
mod strategy;

use analysis::Analyzer;
use colored::Colorize;
use config::BacktestConfig;
use data_loader::DataLoader;
use engine::Engine;
use std::env;
use std::process;

/// Print application banner
fn print_banner() {
    println!();
    println!("{}", "╔═══════════════════════════════════════════════════════════════╗".bright_blue());
    println!("{}", "║     🚀 RUST BACKTEST ENGINE v0.1.0                            ║".bright_blue().bold());
    println!("{}", "║     High-Performance Trading Strategy Backtester              ║".bright_blue());
    println!("{}", "╚═══════════════════════════════════════════════════════════════╝".bright_blue());
    println!();
}

/// Print usage instructions
fn print_usage() {
    println!("{}", "USAGE:".bright_yellow().bold());
    println!("    backtest [CONFIG_FILE]");
    println!();
    println!("{}", "ARGUMENTS:".bright_yellow().bold());
    println!("    CONFIG_FILE    Path to JSON config file (default: config.json)");
    println!();
    println!("{}", "EXAMPLE:".bright_yellow().bold());
    println!("    backtest config.json");
    println!();
    println!("{}", "CONFIG FORMAT:".bright_yellow().bold());
    println!(r#"    {{
        "start_date": "2024-01-01",
        "end_date": "2024-06-30",
        "symbols": ["AAPL", "MSFT", "GOOGL"],
        "interval": "day",
        "initial_capital": 100000.0,
        "strategy_params": {{
            "strategy_type": "moving_average_crossover",
            "short_window": 10,
            "long_window": 30,
            "stop_loss_pct": 0.05,
            "take_profit_pct": 0.15,
            "position_size_pct": 0.2
        }}
    }}"#);
    println!();
}

/// Main entry point
fn main() {
    // Initialize environment
    dotenv::dotenv().ok();
    
    // Print banner
    print_banner();
    
    // Parse command line arguments
    let args: Vec<String> = env::args().collect();
    
    // Check for help flag
    if args.len() > 1 && (args[1] == "--help" || args[1] == "-h") {
        print_usage();
        return;
    }
    
    // Get config file path
    let config_path = if args.len() > 1 {
        &args[1]
    } else {
        "config.json"
    };
    
    println!("{} Loading configuration from: {}", "→".cyan(), config_path.yellow());
    
    // Load configuration
    let config = match BacktestConfig::from_file(config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} Failed to load config: {}", "✗".red().bold(), e);
            eprintln!();
            print_usage();
            process::exit(1);
        }
    };
    
    println!("{} Configuration loaded successfully", "✓".green());
    println!("   Symbols: {:?}", config.symbols);
    println!("   Period: {} to {}", config.start_date, config.end_date);
    println!("   Interval: {}", config.interval);
    println!("   Strategy: {}", config.strategy_params.strategy_type);
    
    // Initialize data loader
    let data_loader = match DataLoader::new() {
        Ok(dl) => dl,
        Err(e) => {
            eprintln!("{} Failed to initialize data loader: {}", "✗".red().bold(), e);
            process::exit(1);
        }
    };
    
    // Load market data
    let data = match data_loader.load_all(&config) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{} Failed to load market data: {}", "✗".red().bold(), e);
            process::exit(1);
        }
    };
    
    // Initialize and run engine
    let mut engine = Engine::new(config);
    
    let result = match engine.run(&data) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{} Backtest failed: {}", "✗".red().bold(), e);
            process::exit(1);
        }
    };
    
    // Analyze results
    let analyzer = Analyzer::new();
    let backtest_result = analyzer.analyze(&result);
    
    // Output final JSON result (CRITICAL: This must be the last output)
    println!();
    println!("{}", "═══════════════════════════════════════════════".bright_green());
    println!("{}", "              📋 JSON OUTPUT                   ".bright_green().bold());
    println!("{}", "═══════════════════════════════════════════════".bright_green());
    println!();
    
    // Print the JSON result - this is what the AI agent will parse
    let json_output = backtest_result.to_json();
    println!("{}", json_output);
    
    println!();
    println!("{}", "═══════════════════════════════════════════════".bright_green());
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_loading() {
        // This test requires a valid config.json
        let config_str = r#"
        {
            "start_date": "2024-01-01",
            "end_date": "2024-03-01",
            "symbols": ["AAPL"],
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
        "#;
        
        let config: BacktestConfig = serde_json::from_str(config_str).unwrap();
        assert_eq!(config.symbols, vec!["AAPL"]);
        assert_eq!(config.initial_capital, 100000.0);
    }
}
