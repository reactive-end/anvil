//! The summary printed when init finishes.

use super::*;

pub(super) struct InitSummary<'a> {
    pub(super) dir: &'a Path,
    pub(super) config: &'a AnvilConfig,
    pub(super) git_hooks: bool,
    pub(super) pre_commit_status: &'a str,
    pub(super) merge_driver_status: &'a str,
    pub(super) banner: &'a str,
    pub(super) nodes: usize,
    pub(super) edges: usize,
    pub(super) graph_bin: &'a Path,
    pub(super) task_count: usize,
    pub(super) files_written: usize,
    pub(super) prereqs: &'a str,
    pub(super) architecture: &'a str,
}

pub(super) fn print_init_summary(s: InitSummary<'_>) {
    let stacks_str = format_debug_list(&s.config.stacks);
    let tools_str = format_debug_list(&s.config.tools);
    let prefix = if ui::colors_enabled() { "✓ " } else { "" };
    println!(
        "{}{} {}",
        ui::green(prefix),
        ui::green(s.banner),
        ui::bold(&s.dir.display().to_string())
    );
    ui::print_kv("stacks", &ui::cyan(&stacks_str));
    ui::print_kv("tools", &ui::cyan(&tools_str));
    ui::print_kv("adapters", &format!("{:?}", s.config.adapters));
    ui::print_kv("merge_driver", s.merge_driver_status);
    if s.git_hooks {
        ui::print_kv("pre_commit_hook", s.pre_commit_status);
    }
    let sonar_label = if s.config.sonar.enabled {
        format!(
            "enabled (host={})",
            s.config.sonar.host_url.as_deref().unwrap_or("http://localhost:9000")
        )
    } else {
        "disabled".to_owned()
    };
    ui::print_kv("sonar", &sonar_label);
    ui::print_kv(
        "graph",
        &format!(
            "{} nodes, {} edges  {}",
            ui::bold(&s.nodes.to_string()),
            ui::bold(&s.edges.to_string()),
            ui::dim(&format!("({})", s.graph_bin.display()))
        ),
    );
    ui::print_kv("architecture", s.architecture);
    ui::print_kv("prereqs", s.prereqs);
    ui::print_kv("summary", &format!("tasks={}  files_written={}", s.task_count, s.files_written));
    if ui::colors_enabled() {
        println!();
    }
}

pub(super) fn format_debug_list<T: std::fmt::Debug>(items: &[T]) -> String {
    if items.is_empty() {
        return "none".to_owned();
    }
    items.iter().map(|item| format!("{item:?}")).collect::<Vec<_>>().join(", ")
}
