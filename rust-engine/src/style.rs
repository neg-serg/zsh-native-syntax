/// Named terminal colors (the 8 basic colors).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedColor {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
}

/// Color specification for highlighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    Named(NamedColor),
    Palette(u8),
    TrueColor(u8, u8, u8),
    Default,
}

/// Parsed representation of a highlight style specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleSpec {
    pub fg: Option<Color>,
    pub bg: Option<Color>,
    pub bold: bool,
    pub underline: bool,
    pub italic: bool,
    pub standout: bool,
    pub strikethrough: bool,
}

impl Default for StyleSpec {
    fn default() -> Self {
        StyleSpec {
            fg: None,
            bg: None,
            bold: false,
            underline: false,
            italic: false,
            standout: false,
            strikethrough: false,
        }
    }
}

impl StyleSpec {
    /// Parse a style spec string like "fg=green,bold" or "none".
    pub fn parse(s: &str) -> Result<StyleSpec, ()> {
        let s = s.trim();
        if s.is_empty() || s == "none" {
            return Ok(StyleSpec::default());
        }

        let mut spec = StyleSpec::default();

        for part in s.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }

            if let Some(color_str) = part.strip_prefix("fg=") {
                spec.fg = Some(parse_color(color_str)?);
            } else if let Some(color_str) = part.strip_prefix("bg=") {
                spec.bg = Some(parse_color(color_str)?);
            } else {
                match part {
                    "bold" => spec.bold = true,
                    "underline" => spec.underline = true,
                    "italic" => spec.italic = true,
                    "standout" => spec.standout = true,
                    "strikethrough" => spec.strikethrough = true,
                    "none" => {} // ignore — already default
                    _ => return Err(()),
                }
            }
        }

        Ok(spec)
    }

    /// Parse F-Sy-H shorthand format: bare number → fg, bare color name → fg,
    /// `bg:N` → bg, attributes pass through. Also accepts standard `fg=`/`bg=` format.
    ///
    /// Examples: "63", "blue", "63,bold", "bg:19", "177,bg:19", "24,bold,italic",
    ///           "black,bold", "none", "#1e88e5"
    pub fn parse_shorthand(s: &str) -> Result<StyleSpec, ()> {
        let s = s.trim();
        if s.is_empty() || s == "none" {
            return Ok(StyleSpec::default());
        }

        // If it contains "fg=" or "bg=", use standard parser
        if s.contains("fg=") || s.contains("bg=") {
            return StyleSpec::parse(s);
        }

        let mut spec = StyleSpec::default();

        for part in s.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }

            // bg:N or bg:colorname — background color
            if let Some(bg_str) = part.strip_prefix("bg:") {
                spec.bg = Some(parse_color(bg_str)?);
                continue;
            }

            // Attributes
            match part {
                "bold" => { spec.bold = true; continue; }
                "underline" => { spec.underline = true; continue; }
                "italic" => { spec.italic = true; continue; }
                "standout" => { spec.standout = true; continue; }
                "strikethrough" => { spec.strikethrough = true; continue; }
                "none" => { continue; }
                _ => {}
            }

            // Try as color (number, named, or #hex) — treat as foreground
            if spec.fg.is_none() {
                spec.fg = Some(parse_color(part)?);
            } else {
                // Already have fg — unknown token
                return Err(());
            }
        }

        Ok(spec)
    }

    /// Format as a zsh region_highlight attribute string.
    pub fn to_region_highlight_string(&self) -> String {
        let mut parts = Vec::new();

        if let Some(ref fg) = self.fg {
            parts.push(format!("fg={}", color_to_string(fg)));
        }
        if let Some(ref bg) = self.bg {
            parts.push(format!("bg={}", color_to_string(bg)));
        }
        if self.bold {
            parts.push("bold".to_string());
        }
        if self.underline {
            parts.push("underline".to_string());
        }
        if self.italic {
            parts.push("italic".to_string());
        }
        if self.standout {
            parts.push("standout".to_string());
        }
        if self.strikethrough {
            parts.push("strikethrough".to_string());
        }

        if parts.is_empty() {
            "none".to_string()
        } else {
            parts.join(",")
        }
    }

    /// Returns true if this style has no visual effect.
    pub fn is_none(&self) -> bool {
        self.fg.is_none()
            && self.bg.is_none()
            && !self.bold
            && !self.underline
            && !self.italic
            && !self.standout
            && !self.strikethrough
    }
}

fn parse_color(s: &str) -> Result<Color, ()> {
    match s {
        "default" => Ok(Color::Default),
        "black" => Ok(Color::Named(NamedColor::Black)),
        "red" => Ok(Color::Named(NamedColor::Red)),
        "green" => Ok(Color::Named(NamedColor::Green)),
        "yellow" => Ok(Color::Named(NamedColor::Yellow)),
        "blue" => Ok(Color::Named(NamedColor::Blue)),
        "magenta" => Ok(Color::Named(NamedColor::Magenta)),
        "cyan" => Ok(Color::Named(NamedColor::Cyan)),
        "white" => Ok(Color::Named(NamedColor::White)),
        s if s.starts_with('#') && s.len() == 7 => {
            let r = u8::from_str_radix(&s[1..3], 16).map_err(|_| ())?;
            let g = u8::from_str_radix(&s[3..5], 16).map_err(|_| ())?;
            let b = u8::from_str_radix(&s[5..7], 16).map_err(|_| ())?;
            Ok(Color::TrueColor(r, g, b))
        }
        s => {
            let n: u8 = s.parse().map_err(|_| ())?;
            Ok(Color::Palette(n))
        }
    }
}

fn color_to_string(c: &Color) -> String {
    match c {
        Color::Named(n) => match n {
            NamedColor::Black => "black".to_string(),
            NamedColor::Red => "red".to_string(),
            NamedColor::Green => "green".to_string(),
            NamedColor::Yellow => "yellow".to_string(),
            NamedColor::Blue => "blue".to_string(),
            NamedColor::Magenta => "magenta".to_string(),
            NamedColor::Cyan => "cyan".to_string(),
            NamedColor::White => "white".to_string(),
        },
        Color::Palette(n) => n.to_string(),
        Color::TrueColor(r, g, b) => format!("#{:02x}{:02x}{:02x}", r, g, b),
        Color::Default => "default".to_string(),
    }
}
