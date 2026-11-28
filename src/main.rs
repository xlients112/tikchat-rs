use std::error::Error;
use std::io;
use std::time::Duration;

use clap::Parser;
use colored::Colorize;
use piratetok_live_rs::TikTokLive;
use piratetok_live_rs::structs::TikTokLiveEvent::{self, Disconnected};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{Event, KeyCode};
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::crossterm::{event, execute};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use tokio::sync::mpsc;

use crate::args::Args;
use crate::models::UiEvent;

pub mod args;
pub mod models;

#[tokio::main]
async fn main() {
    let cli = Args::parse();

    let username = cli.username.trim_start_matches("@");
    println!("Tiktok Live Chat In Terminal.");

    if let Err(e) = tiktok_live(username).await {
        return eprintln!("Failed to connect tiktok live, Error: {}", e);
    };
}

async fn tiktok_live(username: &str) -> Result<(), Box<dyn Error>> {
    let mut stream = match TikTokLive::builder(username)
        .max_retries(5)
        .timeout(Duration::from_secs(20))
        .stale_timeout(Duration::from_secs(60))
        .connect()
        .await
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!(
                "{} \nError: {}",
                "Failed to connecnt stream".red().bold(),
                e
            );
            eprintln!(
                "{}",
                "Maybe this username is notfound or not live".red().bold()
            );
            return Ok(());
        }
    };

    let (tx, mut rx) = mpsc::unbounded_channel::<UiEvent>();

    tokio::spawn(async move {
        let _ = tx.send(UiEvent::System(format!("sucess to connect")));

        while let Ok(event) = stream.next_event().await {
            match event {
                TikTokLiveEvent::Chat(msg) => {
                    let nick = msg.user.as_ref().map_or("?", |u| &u.nickname.as_str());
                    // println!("[{}]: {}", nick.cyan().bold(), msg.comment.blue())
                    let _ = tx.send(UiEvent::Chat(nick.to_string(), msg.comment.to_string()));
                }
                TikTokLiveEvent::Gift(msg) => {
                    let nick = msg
                        .user
                        .as_ref()
                        .map_or("?", |u| u.nickname.as_str())
                        .to_string();
                    let gift_name = msg
                        .gift_details
                        .as_ref()
                        .map_or("Gift", |g| &g.gift_name.as_str())
                        .to_string();
                    let _ = tx.send(UiEvent::Gift(nick, gift_name));
                }
                TikTokLiveEvent::Follow(msg) => {
                    let nick = msg.user.as_ref().map_or("?", |u| &u.nickname.as_str());
                    // println!(
                    //     "[{}] {}",
                    //     nick.cyan().bold(),
                    //     "Are Just Followed Now!.".yellow()
                    // )
                    let _ = tx.send(UiEvent::Follow(nick.to_string()));
                }
                TikTokLiveEvent::Join(msg) => {
                    let nick = msg.user.as_ref().map_or("?", |u| &u.nickname.as_str());
                    // println!("{} {}.", nick.cyan().bold(), "Joined".yellow())
                    let _ = tx.send(UiEvent::Join(nick.to_string()));
                }
                Disconnected => break,
                _ => {}
            }
        }
    });

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut chat_logs: Vec<Line> = Vec::new();
    let mut gift_logs: Vec<Line> = Vec::new();
    let mut join_logs: Vec<Line> = Vec::new();

    loop {
        while let Ok(ev) = rx.try_recv() {
            match ev {
                UiEvent::Chat(nick, comment) => {
                    chat_logs.push(Line::from(vec![
                        Span::styled(
                            format!("[{nick}]: "),
                            Style::default()
                                .fg(Color::Cyan)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(comment, Style::default().fg(Color::White)),
                    ]));
                }
                UiEvent::Follow(nick) => {
                    gift_logs.push(Line::from(vec![
                        Span::styled(
                            "[FOLLOW] ",
                            Style::default()
                                .fg(Color::Yellow)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(nick, Style::default().fg(Color::Cyan)),
                    ]));
                }
                UiEvent::Gift(nick, gift_name) => {
                    gift_logs.push(Line::from(vec![
                        Span::styled(
                            "[GIFT] ",
                            Style::default()
                                .fg(Color::Magenta)
                                .add_modifier(Modifier::BOLD),
                        ),
                        Span::styled(
                            format!("{nick} -> {gift_name}"),
                            Style::default().fg(Color::LightYellow),
                        ),
                    ]));
                }
                UiEvent::Join(nick) => {
                    join_logs.push(Line::from(vec![
                        Span::styled(nick, Style::default().fg(Color::Green)),
                        Span::raw(" joined."),
                    ]));
                }
                UiEvent::System(info) => {
                    chat_logs.push(Line::from(Span::styled(
                        info,
                        Style::default().fg(Color::Yellow),
                    )));
                }
            }
            if chat_logs.len() > 200 {
                chat_logs.remove(0);
            }
            if gift_logs.len() > 200 {
                gift_logs.remove(0);
            }
            if join_logs.len() > 200 {
                join_logs.remove(0);
            }
        }
        terminal.draw(|f| {
            let main_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
                .split(f.area());

            let right_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(75), Constraint::Percentage(25)])
                .split(main_chunks[1]);

            let gift_scroll = gift_logs
                .len()
                .saturating_sub(main_chunks[0].height.saturating_sub(2) as usize)
                as u16;
            let chat_scroll = chat_logs
                .len()
                .saturating_sub(right_chunks[0].height.saturating_sub(2) as usize)
                as u16;
            let join_scroll = join_logs
                .len()
                .saturating_sub(right_chunks[1].height.saturating_sub(2) as usize)
                as u16;

            let gift_box = Paragraph::new(gift_logs.clone())
                .block(
                    Block::default()
                        .title(" Gift & Follow ")
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(Color::Magenta)),
                )
                .wrap(Wrap { trim: true })
                .scroll((gift_scroll, 0));

            let chat_box = Paragraph::new(chat_logs.clone())
                .block(
                    Block::default()
                        .title(" Live Chat (Press 'q' to Exit) ")
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(Color::Cyan)),
                )
                .wrap(Wrap { trim: true })
                .scroll((chat_scroll, 0));

            let join_box = Paragraph::new(join_logs.clone())
                .block(
                    Block::default()
                        .title(" People Joined ")
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(Color::Green)),
                )
                .wrap(Wrap { trim: true })
                .scroll((join_scroll, 0));

            f.render_widget(gift_box, main_chunks[0]);
            f.render_widget(chat_box, right_chunks[0]);
            f.render_widget(join_box, right_chunks[1]);
        })?;
        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') || key.code == KeyCode::Esc {
                    break;
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
