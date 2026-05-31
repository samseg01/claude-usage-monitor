//! CLI fino sobre `claude-usage-core`.
//!
//! Imprime o uso da assinatura como JSON no stdout — consumivel por outras
//! aplicacoes (Python, Node, C#, ...) via subprocesso.
//!
//! Comandos:
//!   claude-usage                imprime o uso (JSON); faz login no navegador se nao houver credencial
//!   claude-usage --refresh      renova o token antes de consultar
//!   claude-usage login          forca um novo login OAuth (salva no keyring)
//!   claude-usage --help

use std::process::ExitCode;

const HELP: &str = "claude-usage — uso da assinatura Claude (JSON).\n\n\
USO:\n  claude-usage [--refresh]\n  claude-usage login\n\n\
FLAGS:\n  --refresh   renova o token OAuth antes de consultar\n  --help      esta ajuda";

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cfg = claude_usage_core::Config::default();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{HELP}");
        return Ok(());
    }

    if args.first().map(String::as_str) == Some("login") {
        claude_usage_core::force_login(&cfg).map_err(|e| e.to_string())?;
        println!("login ok — token salvo no keyring");
        return Ok(());
    }

    let force = args.iter().any(|a| a == "--refresh");
    let report = claude_usage_core::get_usage_with(&cfg, force).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::FAILURE
        }
    }
}
