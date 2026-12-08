use crossterm::event::{Event, EventStream, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use futures::StreamExt;
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, List, ListDirection, ListItem, ListState, Paragraph, Wrap,
};
use ratatui::Frame;
use tokio::sync::mpsc::{Receiver, Sender};

use crate::models::{EntityInfo, HaCliMsg, UserMsg};

const MAX_LOG_LINES: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntityFilter {
    All,
    Lights,
    Switches,
    Sensors,
    BinarySensors,
    Other,
}

impl EntityFilter {
    fn label(self) -> &'static str {
        match self {
            EntityFilter::All => "Alle",
            EntityFilter::Lights => "Licht",
            EntityFilter::Switches => "Schalter",
            EntityFilter::Sensors => "Sensoren",
            EntityFilter::BinarySensors => "Binary",
            EntityFilter::Other => "Andere",
        }
    }

    fn next(self) -> Self {
        match self {
            EntityFilter::All => EntityFilter::Lights,
            EntityFilter::Lights => EntityFilter::Switches,
            EntityFilter::Switches => EntityFilter::Sensors,
            EntityFilter::Sensors => EntityFilter::BinarySensors,
            EntityFilter::BinarySensors => EntityFilter::Other,
            EntityFilter::Other => EntityFilter::All,
        }
    }

    fn prev(self) -> Self {
        match self {
            EntityFilter::All => EntityFilter::Other,
            EntityFilter::Lights => EntityFilter::All,
            EntityFilter::Switches => EntityFilter::Lights,
            EntityFilter::Sensors => EntityFilter::Switches,
            EntityFilter::BinarySensors => EntityFilter::Sensors,
            EntityFilter::Other => EntityFilter::BinarySensors,
        }
    }

    fn matches(self, entity_id: &str) -> bool {
        let domain = entity_id.split('.').next().unwrap_or("");
        match self {
            EntityFilter::All => true,
            EntityFilter::Lights => domain == "light",
            EntityFilter::Switches => domain == "switch",
            EntityFilter::Sensors => domain == "sensor",
            EntityFilter::BinarySensors => domain == "binary_sensor",
            EntityFilter::Other => !matches!(domain, "light" | "switch" | "sensor" | "binary_sensor"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction {
    RefreshEntities,
    RestartDaemon,
    StopDaemon,
    CloseTui,
}

impl MenuAction {
    fn all() -> &'static [MenuAction] {
        &[
            MenuAction::RefreshEntities,
            MenuAction::RestartDaemon,
            MenuAction::StopDaemon,
            MenuAction::CloseTui,
        ]
    }

    fn label(self) -> &'static str {
        match self {
            MenuAction::RefreshEntities => "Entities neu laden (RESET)",
            MenuAction::RestartDaemon => "Daemon neu starten",
            MenuAction::StopDaemon => "Daemon stoppen",
            MenuAction::CloseTui => "TUI schließen",
        }
    }
}

pub struct TuiApp {
    running: bool,
    from_cli: Receiver<HaCliMsg>,
    to_cli: Sender<UserMsg>,
    entities: Vec<String>,
    filtered_indices: Vec<usize>,
    state: ListState,
    event_stream: EventStream,
    logs: Vec<String>,
    start_time: std::time::Instant,
    filter: EntityFilter,
    show_menu: bool,
    menu_state: ListState,
    status_line: String,
    last_debug: String,
    last_data_info: String,
    selected_entity_id: Option<String>,
    selected_entity_info: Option<EntityInfo>,
}

impl TuiApp {
    pub fn new(
        from_cli: Receiver<HaCliMsg>,
        to_cli: Sender<UserMsg>,
        start_time: std::time::Instant,
    ) -> Self {
        let mut menu_state = ListState::default();
        menu_state.select(Some(0));
        Self {
            running: false,
            from_cli,
            to_cli,
            entities: Vec::new(),
            filtered_indices: Vec::new(),
            state: ListState::default(),
            event_stream: EventStream::new(),
            logs: Vec::new(),
            start_time,
            filter: EntityFilter::All,
            show_menu: false,
            menu_state,
            status_line: "Bereit. 'm' Menü, 'r' Reload, Enter Aktion, 's' Status holen.".to_string(),
            last_debug: "Noch keine Debug-Nachricht".to_string(),
            last_data_info: "Noch keine Daten vom Daemon".to_string(),
            selected_entity_id: None,
            selected_entity_info: None,
        }
    }

    pub async fn run(&mut self) -> Result<(), &'static str> {
        self.running = true;
        self.rebuild_filter();
        let mut terminal = ratatui::init();
        self.push_log("INFO", "TUI gestartet");
        self.push_log("INFO", "Warte auf Daemon/Socket-Verbindung (Intercom reconnectet automatisch)");

        let mut pending: HaCliMsg = HaCliMsg::PACEHOLDER;
        while self.running {
            tokio::select! {
                Some(Ok(event)) = self.event_stream.next() => {
                    self.handle_events(event).await;
                }
                Some(msg) = self.from_cli.recv() => {
                    pending = msg;
                }
            }

            terminal
                .draw(|f| self.render(f, pending.clone()))
                .expect("TUI render failed");
            pending = HaCliMsg::PACEHOLDER;
        }

        ratatui::restore();
        Ok(())
    }

    fn push_log(&mut self, level: &str, msg: &str) {
        let line = format!("{:>5}ms [{level}] {}", self.start_time.elapsed().as_millis(), compact_msg(msg, 120));
        self.logs.insert(0, line); // newest first
        if self.logs.len() > MAX_LOG_LINES {
            self.logs.truncate(MAX_LOG_LINES);
        }
    }

    fn rebuild_filter(&mut self) {
        let previous = self.selected_entity_id.clone();
        self.filtered_indices = self
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| self.filter.matches(e))
            .map(|(i, _)| i)
            .collect();

        if self.filtered_indices.is_empty() {
            self.state.select(None);
            self.selected_entity_id = None;
            self.selected_entity_info = None;
            return;
        }

        let mut new_sel = 0usize;
        if let Some(prev) = previous {
            if let Some((pos, _)) = self.filtered_indices.iter().enumerate().find(|(_, idx)| self.entities[**idx] == prev) {
                new_sel = pos;
            }
        } else {
            let selected = self.state.selected().unwrap_or(0);
            new_sel = selected.min(self.filtered_indices.len() - 1);
        }
        self.state.select(Some(new_sel));
        self.sync_selected_entity();
    }

    fn sync_selected_entity(&mut self) {
        let new_id = self.selected_entity().map(|s| s.to_string());
        if new_id != self.selected_entity_id {
            self.selected_entity_id = new_id;
            self.selected_entity_info = None;
        }
    }

    fn selected_entity(&self) -> Option<&str> {
        let sel = self.state.selected()?;
        let idx = *self.filtered_indices.get(sel)?;
        self.entities.get(idx).map(|s| s.as_str())
    }

    fn domain_counts(&self) -> Vec<(String, usize)> {
        let mut pairs: Vec<(String, usize)> = Vec::new();
        for e in &self.entities {
            let domain = e.split('.').next().unwrap_or("unknown").to_string();
            if let Some((_, c)) = pairs.iter_mut().find(|(d, _)| d == &domain) {
                *c += 1;
            } else {
                pairs.push((domain, 1));
            }
        }
        pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        pairs
    }

    fn render(&mut self, frame: &mut Frame, data: HaCliMsg) {
        match data {
            HaCliMsg::DATA(d) => {
                self.entities = d.entitys;
                self.last_data_info = d.debug_data;
                self.rebuild_filter();
                self.status_line = format!(
                    "Entities geladen: {} (Filter: {})",
                    self.entities.len(),
                    self.filter.label()
                );
                self.push_log("INFO", &format!("DATA empfangen: {} Entities", self.entities.len()));
            }
            HaCliMsg::DEBUG(d) => {
                self.last_debug = d.clone();
                let short = compact_msg(&d, 140);
                self.logs.insert(0, short);
                if self.logs.len() > MAX_LOG_LINES {
                    self.logs.truncate(MAX_LOG_LINES);
                }
            }
            HaCliMsg::ENTITY(info) => {
                if self.selected_entity_id.as_deref() == Some(info.entity_id.as_str()) {
                    self.status_line = format!("{} = {}", info.entity_id, info.state);
                    self.selected_entity_info = Some(info);
                }
            }
            HaCliMsg::PACEHOLDER => {}
        }

        let root = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(frame.area());

        self.render_header(frame, root[0]);

        let body = Layout::horizontal([
            Constraint::Percentage(32),
            Constraint::Percentage(38),
            Constraint::Percentage(30),
        ])
        .split(root[1]);

        self.render_entity_list(frame, body[0]);
        self.render_overview(frame, body[1]);
        self.render_logs(frame, body[2]);
        self.render_footer(frame, root[2]);

        if self.show_menu {
            self.render_menu_popup(frame);
        }
    }

    fn render_header(&self, frame: &mut Frame, area: Rect) {
        let title = Line::from(vec![
            Span::styled(" HA Client TUI ", Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw("  "),
            Span::styled("Lovelace-Style Übersicht (grob)", Style::default().fg(Color::Gray)),
            Span::raw("  "),
            Span::styled(format!("Filter: {}", self.filter.label()), Style::default().fg(Color::Yellow)),
        ]);
        let p = Paragraph::new(vec![title, Line::from(self.status_line.clone())])
            .block(Block::default().borders(Borders::ALL).border_type(BorderType::Plain).title("Status"));
        frame.render_widget(p, area);
    }

    fn render_entity_list(&mut self, frame: &mut Frame, area: Rect) {
        let items: Vec<ListItem> = if self.filtered_indices.is_empty() {
            vec![ListItem::new(Line::from(Span::styled(
                "(keine Entities für Filter)",
                Style::default().fg(Color::DarkGray),
            )))]
        } else {
            self.filtered_indices
                .iter()
                .map(|&idx| {
                    let id = &self.entities[idx];
                    let domain = id.split('.').next().unwrap_or("?");
                    let color = match domain {
                        "light" => Color::Yellow,
                        "switch" => Color::Cyan,
                        "sensor" => Color::Green,
                        "binary_sensor" => Color::Magenta,
                        _ => Color::Gray,
                    };
                    ListItem::new(Line::from(vec![
                        Span::styled(format!("{domain:<13} "), Style::default().fg(color)),
                        Span::raw(id.clone()),
                    ]))
                })
                .collect()
        };

        let title = format!("Entities ({}/{})", self.filtered_indices.len(), self.entities.len());
        let list = List::new(items)
            .block(Block::default().borders(Borders::ALL).title(title))
            .highlight_style(
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol(" > ")
            .direction(ListDirection::TopToBottom);

        frame.render_stateful_widget(list, area, &mut self.state);
    }

    fn render_overview(&self, frame: &mut Frame, area: Rect) {
        let chunks = Layout::vertical([
            Constraint::Length(8),
            Constraint::Min(8),
            Constraint::Length(7),
        ])
        .split(area);

        // Summary / "Lovelace-like" quick cards
        let mut summary_lines: Vec<Line> = Vec::new();
        let counts = self.domain_counts();
        if counts.is_empty() {
            summary_lines.push(Line::from(Span::styled("Keine Daten geladen. Drücke 'r' für RESET/Reload.", Style::default().fg(Color::DarkGray))));
        } else {
            for (domain, count) in counts.iter().take(6) {
                let color = match domain.as_str() {
                    "light" => Color::Yellow,
                    "switch" => Color::Cyan,
                    "sensor" => Color::Green,
                    "binary_sensor" => Color::Magenta,
                    _ => Color::Gray,
                };
                summary_lines.push(Line::from(vec![
                    Span::styled(format!("● {domain:<15}"), Style::default().fg(color)),
                    Span::styled(format!("{count:>4}"), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                ]));
            }
        }
        let summary = Paragraph::new(summary_lines)
            .block(Block::default().borders(Borders::ALL).title("Übersicht (Domains)"))
            .wrap(Wrap { trim: true });
        frame.render_widget(summary, chunks[0]);

        // Selected entity / quick view
        let mut detail_lines: Vec<Line> = Vec::new();
        if let Some(entity) = self.selected_entity() {
            let domain = entity.split('.').next().unwrap_or("unknown");
            detail_lines.push(Line::from(vec![
                Span::styled("Entity: ", Style::default().fg(Color::Gray)),
                Span::styled(entity.to_string(), Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            ]));
            detail_lines.push(Line::from(vec![
                Span::styled("Domain: ", Style::default().fg(Color::Gray)),
                Span::raw(domain.to_string()),
            ]));

            if let Some(info) = &self.selected_entity_info {
                if !info.friendly_name.is_empty() {
                    detail_lines.push(Line::from(vec![
                        Span::styled("Name:   ", Style::default().fg(Color::Gray)),
                        Span::raw(info.friendly_name.clone()),
                    ]));
                }
                let state_color = match info.state.as_str() {
                    "on" | "open" | "playing" | "home" => Color::Green,
                    "off" | "closed" | "idle" | "not_home" => Color::Red,
                    "unavailable" | "unknown" => Color::DarkGray,
                    _ => Color::Yellow,
                };
                detail_lines.push(Line::from(vec![
                    Span::styled("State:  ", Style::default().fg(Color::Gray)),
                    Span::styled(info.state.clone(), Style::default().fg(state_color).add_modifier(Modifier::BOLD)),
                ]));
            } else {
                detail_lines.push(Line::from(vec![
                    Span::styled("State:  ", Style::default().fg(Color::Gray)),
                    Span::styled("(nicht geladen)  -> 's' drücken", Style::default().fg(Color::DarkGray)),
                ]));
            }

            detail_lines.push(Line::from(""));
            detail_lines.push(Line::from(Span::styled("Aktionen:", Style::default().fg(Color::Cyan))));
            detail_lines.push(Line::from("Enter = Toggle/Aktion senden"));
            detail_lines.push(Line::from("s     = Status neu holen"));
            detail_lines.push(Line::from("r     = Entity-Liste neu laden"));
        } else {
            detail_lines.push(Line::from(Span::styled("Keine Entity ausgewählt.", Style::default().fg(Color::DarkGray))));
            detail_lines.push(Line::from("Nutze ↑/↓ in der linken Liste."));
        }
        let detail = Paragraph::new(detail_lines)
            .block(Block::default().borders(Borders::ALL).title("Auswahl / Schnellansicht"))
            .wrap(Wrap { trim: true });
        frame.render_widget(detail, chunks[1]);

        // System/status box
        let status_lines = vec![
            Line::from(vec![Span::styled("Daemon-Daten: ", Style::default().fg(Color::Gray)), Span::raw(compact_msg(&self.last_data_info, 60))]),
            Line::from(vec![Span::styled("Letzte Debug: ", Style::default().fg(Color::Gray)), Span::raw(compact_msg(&self.last_debug, 60))]),
            Line::from(vec![Span::styled("Tasten: ", Style::default().fg(Color::Gray)), Span::raw("Enter Toggle/Aktion | s Status | r Reload | m Menü")]),
        ];
        let status = Paragraph::new(status_lines)
            .block(Block::default().borders(Borders::ALL).title("System"))
            .wrap(Wrap { trim: true });
        frame.render_widget(status, chunks[2]);
    }

    fn render_logs(&self, frame: &mut Frame, area: Rect) {
        let max_lines = area.height.saturating_sub(2) as usize;
        let lines: Vec<Line> = self.logs
            .iter()
            .take(max_lines)
            .map(|l| styled_log_line(l))
            .collect();
        let p = Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title("Daemon/TUI Log (neu oben)"))
            .wrap(Wrap { trim: false });
        frame.render_widget(p, area);
    }

    fn render_footer(&self, frame: &mut Frame, area: Rect) {
        let help = Line::from(vec![
            Span::styled(" q ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" quit  "),
            Span::styled(" r ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" reload  "),
            Span::styled(" s ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" status  "),
            Span::styled(" Enter ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" toggle/action  "),
            Span::styled(" m ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" menu  "),
            Span::styled(" Tab ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" filter  "),
            Span::styled(" ↑/↓ ", Style::default().fg(Color::Black).bg(Color::Gray)), Span::raw(" select "),
        ]);
        let p = Paragraph::new(help)
            .block(Block::default().borders(Borders::ALL).title("Tasten"))
            .alignment(Alignment::Left);
        frame.render_widget(p, area);
    }

    fn render_menu_popup(&mut self, frame: &mut Frame) {
        let area = centered_rect(60, 40, frame.area());
        frame.render_widget(Clear, area);

        let items: Vec<ListItem> = MenuAction::all()
            .iter()
            .map(|a| ListItem::new(Line::from(a.label())))
            .collect();

        let list = List::new(items)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Double)
                    .title("Aktionen (Enter=ausführen, Esc=schließen)"),
            )
            .highlight_style(Style::default().bg(Color::Cyan).fg(Color::Black).add_modifier(Modifier::BOLD))
            .highlight_symbol(">> ");

        frame.render_stateful_widget(list, area.inner(Margin::new(1, 1)), &mut self.menu_state);

        // border/background box
        let outer = Block::default().borders(Borders::ALL).border_type(BorderType::Double);
        frame.render_widget(outer, area);
    }

    async fn handle_events(&mut self, event: Event) {
        if let Event::Key(key) = event {
            if key.kind == KeyEventKind::Press {
                self.on_key_event(key).await;
            }
        }
    }

    async fn on_key_event(&mut self, key: KeyEvent) {
        if self.show_menu {
            match key.code {
                KeyCode::Esc | KeyCode::Char('m') => {
                    self.show_menu = false;
                }
                KeyCode::Up => {
                    let len = MenuAction::all().len();
                    let cur = self.menu_state.selected().unwrap_or(0);
                    let next = if cur == 0 { len - 1 } else { cur - 1 };
                    self.menu_state.select(Some(next));
                }
                KeyCode::Down => {
                    let len = MenuAction::all().len();
                    let cur = self.menu_state.selected().unwrap_or(0);
                    let next = (cur + 1) % len;
                    self.menu_state.select(Some(next));
                }
                KeyCode::Enter => {
                    let idx = self.menu_state.selected().unwrap_or(0);
                    if let Some(action) = MenuAction::all().get(idx).copied() {
                        self.execute_menu_action(action).await;
                    }
                }
                KeyCode::Char('q') => {
                    self.show_menu = false;
                    self.quit_tui_only();
                }
                _ => {}
            }
            return;
        }

        match (key.modifiers, key.code) {
            (_, KeyCode::Char('q')) | (KeyModifiers::CONTROL, KeyCode::Char('c')) => {
                self.quit_tui_only();
            }
            (_, KeyCode::Char('m')) => {
                self.show_menu = true;
                if self.menu_state.selected().is_none() {
                    self.menu_state.select(Some(0));
                }
            }
            (_, KeyCode::Char('r')) => {
                self.request_entities().await;
            }
            (_, KeyCode::Char('s')) => {
                self.request_selected_entity_state().await;
            }
            (_, KeyCode::Enter) => {
                self.toggle_selected_entity().await;
            }
            (_, KeyCode::Tab) => {
                self.filter = self.filter.next();
                self.rebuild_filter();
                self.status_line = format!("Filter gewechselt: {}", self.filter.label());
            }
            (KeyModifiers::SHIFT, KeyCode::BackTab) => {
                self.filter = self.filter.prev();
                self.rebuild_filter();
                self.status_line = format!("Filter gewechselt: {}", self.filter.label());
            }
            (_, KeyCode::Up) => {
                self.select_prev();
                self.maybe_request_selected_state().await;
            }
            (_, KeyCode::Down) => {
                self.select_next();
                self.maybe_request_selected_state().await;
            }

            _ => {}
        }
    }

    fn select_prev(&mut self) {
        if self.filtered_indices.is_empty() {
            self.state.select(None);
            return;
        }
        let len = self.filtered_indices.len();
        let cur = self.state.selected().unwrap_or(0);
        let next = if cur == 0 { len - 1 } else { cur - 1 };
        self.state.select(Some(next));
        self.sync_selected_entity();
    }

    fn select_next(&mut self) {
        if self.filtered_indices.is_empty() {
            self.state.select(None);
            return;
        }
        let len = self.filtered_indices.len();
        let cur = self.state.selected().unwrap_or(0);
        let next = (cur + 1) % len;
        self.state.select(Some(next));
        self.sync_selected_entity();
    }

    async fn execute_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::RefreshEntities => {
                self.show_menu = false;
                self.request_entities().await;
            }
            MenuAction::RestartDaemon => {
                self.show_menu = false;
                self.request_restart_daemon().await;
            }
            MenuAction::StopDaemon => {
                self.show_menu = false;
                self.request_stop_daemon().await;
            }
            MenuAction::CloseTui => {
                self.show_menu = false;
                self.quit_tui_only();
            }
        }
    }

    async fn request_entities(&mut self) {
        self.status_line = "Sende RESET/Entity-Reload an Daemon...".to_string();
        self.push_log("INFO", "Sende RESET an Daemon");
        let _ = self.to_cli.send(UserMsg::RESET).await;
    }

    async fn request_selected_entity_state(&mut self) {
        let Some(entity_id) = self.selected_entity_id.clone() else { return; };
        self.status_line = format!("Lade Status: {}", entity_id);
        let _ = self.to_cli.send(UserMsg::GET_ENTITY(entity_id)).await;
    }

    async fn maybe_request_selected_state(&mut self) {
        if self.selected_entity_info.is_none() && self.selected_entity_id.is_some() {
            self.request_selected_entity_state().await;
        }
    }

    async fn toggle_selected_entity(&mut self) {
        let Some(entity_id) = self.selected_entity_id.clone() else { return; };
        self.status_line = format!("Sende Aktion: {}", entity_id);
        self.push_log("INFO", &format!("Toggle/Action: {}", entity_id));
        let _ = self.to_cli.send(UserMsg::TOGGLE_ENTITY(entity_id)).await;
    }

    async fn request_stop_daemon(&mut self) {
        self.status_line = "Sende TERMINATE an Daemon...".to_string();
        self.push_log("WARN", "Sende UserMsg::TERMINATE an Daemon (Daemon stoppt)");
        let _ = self.to_cli.send(UserMsg::TERMINATE).await;
    }

    async fn request_restart_daemon(&mut self) {
        self.status_line = "Sende Restart an Daemon...".to_string();
        self.push_log("WARN", "Sende UserMsg::RESTART_DAEMON an Daemon");
        let _ = self.to_cli.send(UserMsg::RESTART_DAEMON).await;
    }

    fn quit_tui_only(&mut self) {
        self.push_log("INFO", "TUI wird geschlossen (Daemon läuft weiter)");
        self.running = false;
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(r);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(popup_layout[1])[1]
}

fn styled_log_line(line: &str) -> Line<'static> {
    let lower = line.to_lowercase();
    let style = if lower.contains("error") || lower.contains("failed") || lower.contains("fehl") {
        Style::default().fg(Color::Red)
    } else if lower.contains("warn") {
        Style::default().fg(Color::Yellow)
    } else if lower.contains("sent ha event") || lower.contains("online") {
        Style::default().fg(Color::Green)
    } else if lower.contains("debug") {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::Gray)
    };
    Line::from(Span::styled(line.to_string(), style))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn compact_msg(s: &str, max: usize) -> String {
    let one_line = s.replace('\n', " ");
    truncate(&one_line, max)
}
