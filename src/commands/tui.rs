use crate::config::BlazyConfig;
use crate::providers::ProviderRegistry;
use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs};
use ratatui::Terminal;
use std::io;
use std::process::ExitCode;
use std::time::Duration;

pub async fn run_ratatui_dashboard(
    config: &BlazyConfig,
    registry: &ProviderRegistry,
) -> ExitCode {
    let (statuses, (outdated, _)) = tokio::join!(
        registry.detect_all(),
        registry.outdated_all(&[], config)
    );
    let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let lang_steps = crate::runner::plan_project_setup(&cwd);

    if enable_raw_mode().is_err() {
        return ExitCode::FAILURE;
    }
    let mut stdout = io::stdout();
    if stdout.execute(EnterAlternateScreen).is_err() {
        let _ = disable_raw_mode();
        return ExitCode::FAILURE;
    }
    let backend = CrosstermBackend::new(stdout);
    let Ok(mut terminal) = Terminal::new(backend) else {
        let _ = disable_raw_mode();
        return ExitCode::FAILURE;
    };

    let tabs = ["Doctor (34)", "Outdated", "Lang Project"];
    let mut tab_idx = 0usize;
    let mut list_state = ListState::default();
    list_state.select(Some(0));

    loop {
        let _ = terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Min(5),
                    Constraint::Length(3),
                ])
                .split(f.area());

            let tab_widget = Tabs::new(tabs.to_vec())
                .block(Block::default().borders(Borders::ALL).title(" blazy TUI "))
                .select(tab_idx)
                .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
            f.render_widget(tab_widget, chunks[0]);

            let items: Vec<ListItem> = match tab_idx {
                0 => statuses
                    .iter()
                    .map(|s| {
                        let mark = if s.available { "[ok]" } else { "[--]" };
                        let ver = s.version.as_deref().unwrap_or("-");
                        ListItem::new(format!("{mark} {:<10} {}", s.id.as_str(), ver))
                    })
                    .collect(),
                1 => {
                    if outdated.is_empty() {
                        vec![ListItem::new("All checked packages are up to date.")]
                    } else {
                        outdated
                            .iter()
                            .map(|o| {
                                ListItem::new(format!(
                                    "{:<9} {:<26} {} -> {}",
                                    o.provider.as_str(),
                                    o.name,
                                    o.current_version.as_deref().unwrap_or("-"),
                                    o.latest_version.as_deref().unwrap_or("-")
                                ))
                            })
                            .collect()
                    }
                }
                _ => {
                    if lang_steps.is_empty() {
                        vec![ListItem::new("No language manifests detected in current directory.")]
                    } else {
                        lang_steps
                            .iter()
                            .map(|s| {
                                ListItem::new(format!(
                                    "[{}] {} -> {} {}",
                                    if s.available { "ready" } else { "missing" },
                                    s.marker,
                                    s.command,
                                    s.args.join(" ")
                                ))
                            })
                            .collect()
                    }
                }
            };

            let list = List::new(items)
                .block(Block::default().borders(Borders::ALL).title(tabs[tab_idx]))
                .highlight_style(Style::default().bg(Color::DarkGray).add_modifier(Modifier::BOLD));
            f.render_stateful_widget(list, chunks[1], &mut list_state);

            let footer = Paragraph::new(" Tab: switch view | Up/Down: scroll | q / Esc: quit ")
                .block(Block::default().borders(Borders::ALL));
            f.render_widget(footer, chunks[2]);
        });

        if event::poll(Duration::from_millis(150)).unwrap_or(false) {
            if let Ok(Event::Key(key)) = event::read() {
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Tab | KeyCode::Right => {
                        tab_idx = (tab_idx + 1) % tabs.len();
                        list_state.select(Some(0));
                    }
                    KeyCode::Left => {
                        tab_idx = (tab_idx + tabs.len() - 1) % tabs.len();
                        list_state.select(Some(0));
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        let i = list_state.selected().unwrap_or(0).saturating_add(1);
                        list_state.select(Some(i));
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        let i = list_state.selected().unwrap_or(0).saturating_sub(1);
                        list_state.select(Some(i));
                    }
                    _ => {}
                }
            }
        }
    }

    let _ = disable_raw_mode();
    let _ = terminal.backend_mut().execute(LeaveAlternateScreen);
    let _ = terminal.show_cursor();
    ExitCode::SUCCESS
}
