use std::{
    io::IsTerminal,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use tiny_core::{
    compress,
    models::{ApiKeyEntry, CompressionMode, CompressionResult, SelectionItem, SelectionKind},
    settings,
};

const HELP: &str = "\
tinypng - TinyPNG 图片压缩 CLI

用法:
  tinypng [选项] <文件或目录>...

选项:
  -m, --mode <replace|copy>   压缩模式（默认读取配置的 defaultMode，否则 replace）
  -k, --key <API_KEY>         直接指定 API Key（优先级最高）
      --api-key-id <ID>       使用配置文件中指定 id 的 Key（默认用 activeApiKeyId）
      --config-dir <DIR>      指定配置目录（默认与桌面端共享）
      --include-tinified      连 *-tinified 文件一起压缩（默认跳过，避免重复压缩）
      --json                  以 JSON 输出压缩汇总结果
  -n, --dry-run               只列出将要压缩的文件，不实际压缩
  -c, --check                 检测 API Key 状态并退出
  -h, --help                  显示帮助
  -V, --version               显示版本

示例:
  tinypng src/assets
  tinypng -m copy ./hero.png ./logo.png
  tinypng --dry-run ~/Desktop/export
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let options = match Options::parse(&args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("参数错误: {}", message);
            eprintln!("运行 `tinypng --help` 查看用法");
            return ExitCode::from(2);
        }
    };

    if options.help {
        print!("{}", HELP);
        return ExitCode::SUCCESS;
    }
    if options.version {
        println!("tinypng {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if options.paths.is_empty() && !options.check {
        eprintln!("请至少指定一个文件或目录，运行 `tinypng --help` 查看用法");
        return ExitCode::from(2);
    }

    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("初始化运行时失败: {}", error);
            return ExitCode::FAILURE;
        }
    };

    match runtime.block_on(run(options)) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("错误: {}", message);
            ExitCode::FAILURE
        }
    }
}

async fn run(options: Options) -> Result<ExitCode, String> {
    let config_dir = options
        .config_dir
        .clone()
        .unwrap_or_else(settings::config_dir);
    let app_settings = settings::read_settings_from(&config_dir)?;

    let api_key = match options.api_key.clone() {
        Some(key) => ApiKeyEntry {
            id: "cli".into(),
            name: "CLI 参数".into(),
            key: key.trim().to_string(),
        },
        None => compress::resolve_api_key(&app_settings, options.api_key_id.as_deref())?,
    };

    if options.check {
        let result = compress::check_api_key_status(api_key.key.clone()).await?;
        print_check(&result, &api_key);
        return Ok(if result.status == "valid" {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }

    let mode = options
        .mode
        .clone()
        .unwrap_or_else(|| app_settings.default_mode.clone());

    let selection: Vec<SelectionItem> = options
        .paths
        .iter()
        .map(|path| {
            let path_buf = PathBuf::from(path);
            SelectionItem {
                path: path.clone(),
                kind: if path_buf.is_dir() {
                    SelectionKind::Folder
                } else {
                    SelectionKind::File
                },
            }
        })
        .collect();

    let mut files = compress::expand_selection(&selection)?;

    if !options.include_tinified {
        files.retain(|path| !is_tinified(path));
    }

    if files.is_empty() {
        eprintln!("未找到可压缩的图片（支持 PNG / JPEG / WebP / AVIF）");
        return Ok(ExitCode::FAILURE);
    }

    if options.dry_run {
        println!("将压缩 {} 个文件（mode={:?}）:", files.len(), mode);
        for path in &files {
            println!("  {}  {}", human_size(file_size(path)), path.display());
        }
        return Ok(ExitCode::SUCCESS);
    }

    let interactive = std::io::stderr().is_terminal();
    let total = files.len();
    let completed = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    let on_result: compress::ProgressFn = {
        let completed = completed.clone();
        Arc::new(move |result: &CompressionResult| {
            let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            print_progress(result, done, total, interactive);
        })
    };

    let results = compress::compress_batch(api_key, files, mode.clone(), Some(on_result)).await;
    let summary = compress::summarize(results, "cli".into(), mode);

    if options.json {
        let json = serde_json::to_string_pretty(&summary)
            .map_err(|error| format!("序列化结果失败: {}", error))?;
        println!("{}", json);
    } else {
        print_summary(&summary);
    }

    Ok(if summary.total_failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn is_tinified(path: &Path) -> bool {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(|stem| stem.ends_with("-tinified"))
        .unwrap_or(false)
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

fn ratio(original: u64, compressed: u64) -> String {
    if original == 0 || compressed == 0 {
        return "-".into();
    }
    let saved = 1.0 - (compressed as f64 / original as f64);
    format!("{:.0}% off", saved * 100.0)
}

fn print_check(result: &tiny_core::models::ApiKeyCheckResult, api_key: &ApiKeyEntry) {
    let label = if result.status == "valid" {
        "API Key 可用"
    } else {
        "API Key 无效"
    };
    println!("{} ({})", label, api_key.name);
    println!("{}", result.message);
    if let Some(count) = result.compression_count {
        println!("本月已用压缩次数: {}", count);
    }
    if let Some(remaining) = result.estimated_free_remaining {
        println!("预计剩余免费次数: {}", remaining);
    }
}

fn print_progress(result: &CompressionResult, done: usize, total: usize, interactive: bool) {
    let name = Path::new(&result.source_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(&result.source_path);

    if result.status == "success" {
        let line = format!(
            "[{}/{}] {}  {} → {} ({})",
            done,
            total,
            name,
            human_size(result.original_size),
            human_size(result.compressed_size),
            ratio(result.original_size, result.compressed_size),
        );
        if interactive {
            eprintln!("\x1b[32m✓\x1b[0m {}", line);
        } else {
            eprintln!("✓ {}", line);
        }
    } else {
        let message = result.error_message.as_deref().unwrap_or("未知错误");
        if interactive {
            eprintln!("\x1b[31m✗\x1b[0m {}  {}", name, message);
        } else {
            eprintln!("✗ {}  {}", name, message);
        }
    }
}

fn print_summary(summary: &tiny_core::models::CompressionSummary) {
    let saved = summary
        .total_original_size
        .saturating_sub(summary.total_compressed_size);
    println!(
        "\n完成: {} 成功 / {} 失败，共 {} 个",
        summary.total_succeeded, summary.total_failed, summary.total_discovered
    );
    if summary.total_succeeded > 0 {
        println!(
            "体积: {} → {}（节省 {}，{}）",
            human_size(summary.total_original_size),
            human_size(summary.total_compressed_size),
            human_size(saved),
            ratio(summary.total_original_size, summary.total_compressed_size),
        );
    }
}

#[derive(Default)]
struct Options {
    paths: Vec<String>,
    mode: Option<CompressionMode>,
    api_key: Option<String>,
    api_key_id: Option<String>,
    config_dir: Option<PathBuf>,
    include_tinified: bool,
    json: bool,
    dry_run: bool,
    check: bool,
    help: bool,
    version: bool,
}

impl Options {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut options = Options::default();
        let mut index = 0;

        while index < args.len() {
            let arg = args[index].clone();
            let (flag, inline_value) = match arg.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
                _ => (arg.as_str(), None),
            };

            match flag {
                "-h" | "--help" => options.help = true,
                "-V" | "--version" => options.version = true,
                "-n" | "--dry-run" => options.dry_run = true,
                "-c" | "--check" => options.check = true,
                "--json" => options.json = true,
                "--include-tinified" => options.include_tinified = true,
                "-m" | "--mode" => {
                    options.mode = Some(take_value(flag, inline_value, args, &mut index)?.parse()?)
                }
                "-k" | "--key" => {
                    options.api_key = Some(take_value(flag, inline_value, args, &mut index)?)
                }
                "--api-key-id" => {
                    options.api_key_id = Some(take_value(flag, inline_value, args, &mut index)?)
                }
                "--config-dir" => {
                    options.config_dir =
                        Some(PathBuf::from(take_value(flag, inline_value, args, &mut index)?))
                }
                "--" => {
                    options.paths.extend(args[index + 1..].iter().cloned());
                    break;
                }
                other if other.starts_with('-') => {
                    return Err(format!("未知选项: {}", other));
                }
                other => options.paths.push(other.to_string()),
            }

            index += 1;
        }

        Ok(options)
    }
}

/// 读取选项值，支持 `--opt=value` 与 `--opt value` 两种写法。
fn take_value(
    flag: &str,
    inline_value: Option<String>,
    args: &[String],
    index: &mut usize,
) -> Result<String, String> {
    if let Some(value) = inline_value {
        return Ok(value);
    }
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| format!("{} 需要一个值", flag))
}
