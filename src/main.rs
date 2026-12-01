
use std::io::{self, IsTerminal, Write};
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{
        self, EnterAlternateScreen, LeaveAlternateScreen,
    },
    cursor::{Hide, Show},
};

use ratatui::{
    backend::CrosstermBackend,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
    Terminal,
};

use unicode_categories::UnicodeCategories;
use unicode_segmentation::UnicodeSegmentation;

// ============================================================
// FRIBIDI NATIVE INTERFACE
// ============================================================

#[link(name = "fribidi")]
unsafe extern "C" {
    fn fribidi_log2vis(
        str: *const u32,
        len: i32,
        pbase_dir: *mut u32,
        visual_str: *mut u32,
        logical_to_visual: *mut i32,
        visual_to_logical: *mut i32,
        embedding_levels: *mut u8,
    ) -> u8;

    fn fribidi_get_bidi_type(
        ch: u32,
    ) -> u32;
}

// ============================================================
// FRIBIDI PROCESSING
// ============================================================

mod slovoklad_bidi {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Direction {
        Rtl,
        Ltr,
    }

    impl Direction {
        pub fn as_str(&self) -> &'static str {
            match self {
                Direction::Rtl => "RTL",
                Direction::Ltr => "LTR",
            }
        }
    }

    // --------------------------------------------------------
    // Determine whether a character belongs to an RTL range.
    // --------------------------------------------------------

    pub fn rtl_char(ch: char) -> bool {
        let cp = ch as u32;

        (0x0590..=0x08FF).contains(&cp)
            || (0xFB1D..=0xFDFF).contains(&cp)
            || (0xFE70..=0xFEFF).contains(&cp)
    }

    // --------------------------------------------------------
    // Determine paragraph direction from first strong letter.
    // --------------------------------------------------------

    pub fn paragraph_direction(text: &str) -> Direction {
        let first_strong = text
            .graphemes(true)
            .flat_map(|cluster| cluster.chars())
            .find(|ch| ch.is_letter() && !ch.is_mark());

        match first_strong {
            Some(ch) if rtl_char(ch) => Direction::Rtl,
            _ => Direction::Ltr,
        }
    }

    // --------------------------------------------------------
    // Convert logical Unicode text into visual Unicode text.
    // FriBidi performs the complete bidi transformation.
    // --------------------------------------------------------

    pub fn visual_text(text: &str) -> String {
        if text.is_empty() {
            return String::new();
        }

        let logical_codepoints: Vec<u32> =
            text.chars().map(|ch| ch as u32).collect();

        let count = logical_codepoints.len();

        let Ok(count_i32) = i32::try_from(count) else {
            return text.to_string();
        };

        let mut visual_codepoints = vec![0u32; count];
        let mut logical_to_visual = vec![0i32; count];
        let mut visual_to_logical = vec![0i32; count];
        let mut embedding_levels = vec![0u8; count];

        let base_codepoint = match paragraph_direction(text) {
            Direction::Rtl => 0x05D0,
            Direction::Ltr => 0x0041,
        };

        let mut base_direction = unsafe {
            fribidi_get_bidi_type(base_codepoint)
        };

        let result = unsafe {
            fribidi_log2vis(
                logical_codepoints.as_ptr(),
                count_i32,
                &mut base_direction,
                visual_codepoints.as_mut_ptr(),
                logical_to_visual.as_mut_ptr(),
                visual_to_logical.as_mut_ptr(),
                embedding_levels.as_mut_ptr(),
            )
        };

        if result == 0 {
            return text.to_string();
        }

        visual_codepoints
            .into_iter()
            .filter_map(char::from_u32)
            .collect()
    }
}

// ============================================================
// CONFIGURATION
// ============================================================

// Disable terminal-side bidi processing.
// FriBidi must be the only bidi engine.

const USE_BIDI_DISABLE: bool = true;

const TEXT: &str =
    "שָׁלוֹם עֲלֵיכֶם, מַה שְּׁלוֹמְךָ?";

// ============================================================
// TERMINAL INFORMATION
// ============================================================

fn print_terminal_information(visual: &str) {
    println!("Ratatui: {}", env!("CARGO_PKG_VERSION"));

    println!(
        "TERM_PROGRAM: {:?}",
        std::env::var("TERM_PROGRAM").ok()
    );

    println!(
        "TERM_PROGRAM_VERSION: {:?}",
        std::env::var("TERM_PROGRAM_VERSION").ok()
    );

    println!(
        "TERM: {:?}",
        std::env::var("TERM").ok()
    );

    println!("TTY: {}", io::stdout().is_terminal());

    println!();

    println!(
        "Terminal bidi disabled: {}",
        USE_BIDI_DISABLE
    );

    println!();

    println!("Logical text: {}", TEXT);
    println!("Visual text:  {}", visual);

    println!();

    println!("Press q to quit.");
}

// ============================================================
// TERMINAL RESTORATION
// ============================================================

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();

        if USE_BIDI_DISABLE {
            let _ = write!(stdout, "\x1b[8h");
        }

        let _ = write!(stdout, "\x1b[0m\x1b[?25h");

        let _ = execute!(
            stdout,
            LeaveAlternateScreen,
            Show
        );

        let _ = stdout.flush();

        let _ = terminal::disable_raw_mode();
    }
}

// ============================================================
// TEXT VARIANTS
// ============================================================

fn create_paragraphs(
    visual_text: &str,
) -> (
    Paragraph<'static>,
    Paragraph<'static>,
    Paragraph<'static>,
    Paragraph<'static>,
) {
    // 1. Original logical text.

    let widget_logical =
        Paragraph::new(TEXT.to_string());

    // 2. Complete FriBidi visual text.

    let widget_visual =
        Paragraph::new(visual_text.to_string());

    // 3. FriBidi visual output represented as grapheme spans.

    let spans_visual: Vec<Span<'static>> =
        visual_text
            .graphemes(true)
            .map(|cluster| {
                Span::raw(cluster.to_string())
            })
            .collect();

    let widget_visual_spans =
        Paragraph::new(Line::from(spans_visual));

    // 4. FriBidi visual output represented as codepoint spans.

    let spans_codepoints: Vec<Span<'static>> =
        visual_text
            .chars()
            .map(|ch| {
                Span::raw(ch.to_string())
            })
            .collect();

    let widget_codepoint_spans =
        Paragraph::new(Line::from(spans_codepoints));

    (
        widget_logical,
        widget_visual,
        widget_visual_spans,
        widget_codepoint_spans,
    )
}

// ============================================================
// TERMINAL RENDERING
// ============================================================

fn draw_ui(
    frame: &mut ratatui::Frame<'_>,
    widgets: &(
        Paragraph<'static>,
        Paragraph<'static>,
        Paragraph<'static>,
        Paragraph<'static>,
    ),
    logical_clusters: usize,
    visual_clusters: usize,
) {
    let area = frame.area();

    let rows = [
        (
            0u16,
            "1. Original logical text (reference)",
            &widgets.0,
        ),
        (
            3,
            "2. FriBidi visual text",
            &widgets.1,
        ),
        (
            6,
            "3. FriBidi visual grapheme spans",
            &widgets.2,
        ),
        (
            9,
            "4. FriBidi visual codepoint spans",
            &widgets.3,
        ),
    ];

    for (offset, label, widget) in rows {
        let y = area.y.saturating_add(offset);

        if y >= area.y.saturating_add(area.height) {
            continue;
        }

        // Section label.

        frame.render_widget(
            Paragraph::new(label),
            Rect::new(
                area.x,
                y,
                area.width,
                1,
            ),
        );

        // Actual text.

        if y + 1 < area.y.saturating_add(area.height) {
            frame.render_widget(
                widget.clone(),
                Rect::new(
                    area.x,
                    y + 1,
                    area.width,
                    1,
                ),
            );
        }
    }

    // Information line.

    let info = format!(
        "Logical clusters: {} | Visual clusters: {} | Press q to quit",
        logical_clusters,
        visual_clusters,
    );

    let info_y = area.y + area.height.saturating_sub(1);

    if info_y > area.y {
        frame.render_widget(
            Paragraph::new(info),
            Rect::new(
                area.x,
                info_y,
                area.width,
                1,
            ),
        );
    }
}

// ============================================================
// MAIN
// ============================================================

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use slovoklad_bidi::{
        paragraph_direction,
        visual_text,
    };

    // FriBidi processing.

    let visual = visual_text(TEXT);

    let logical_clusters =
        TEXT.graphemes(true).count();

    let visual_clusters =
        visual.graphemes(true).count();

    print_terminal_information(&visual);

    println!(
        "Paragraph direction: {}",
        paragraph_direction(TEXT).as_str()
    );

    println!(
        "Logical clusters: {}",
        logical_clusters
    );

    println!(
        "Visual clusters: {}",
        visual_clusters
    );

    // Create all four text variants.

    let widgets = create_paragraphs(&visual);

    // Initialize terminal.

    terminal::enable_raw_mode()?;

    let _guard = TerminalGuard;

    let mut stdout = io::stdout();

    execute!(
        stdout,
        EnterAlternateScreen,
        Hide
    )?;

    if USE_BIDI_DISABLE {
        write!(stdout, "\x1b[8l")?;
        stdout.flush()?;
    }

    let backend = CrosstermBackend::new(stdout);

    let mut terminal = Terminal::new(backend)?;

    // Main event loop.

    let mut running = true;

    while running {
        terminal.draw(|frame| {
            draw_ui(
                frame,
                &widgets,
                logical_clusters,
                visual_clusters,
            );
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') {
                    running = false;
                }
            }
        }
    }

    // Explicitly drop terminal before restoring terminal state.

    drop(terminal);

    println!("Test completed.");

    Ok(())
}
