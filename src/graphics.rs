use crate::result::Result;
use core::cmp::min;

/// abstract the 1-dim vram to the 2-dim image.
/// ## Diagram
/// ```
/// 1-dim vram
/// (| | | |....| | |)
/// -> (to)
/// 2-dim image
/// (
/// | | | ... | | |
/// | | | ... | | |
/// ...
/// | | | ... | | |
/// )
/// ```
pub trait Bitmap {
    fn bytes_per_pixel(&self) -> i64; // ピクセル自体は何byteか (|++...++|)
    fn pixels_per_line(&self) -> i64; // 一行にいくつピクセルが並んでるか (| | |...| | |)
    fn width(&self) -> i64;
    fn height(&self) -> i64;
    fn buf_mut(&mut self) -> *mut u8;
    /// # Safety
    ///
    /// Returned pointer is valid as log as the given coordinates are valid
    /// which means that passing is_in_*_range tests.
    unsafe fn unchecked_pixel_at_mut(&mut self, x: i64, y: i64) -> *mut u32 {
        //
        // (y(縦) * | | .. | | + x(横)) * (|++...++|)
        //
        self.buf_mut()
            .add(((y * self.pixels_per_line() + x) * self.bytes_per_pixel()) as usize)
            as *mut u32
    }
    fn pixel_at_mut(&mut self, x: i64, y: i64) -> Option<&mut u32> {
        if self.is_in_x_range(x) && self.is_in_y_range(y) {
            // SAFETY: (x, y) is always validated by checkes above.
            unsafe { Some(&mut *(self.unchecked_pixel_at_mut(x, y))) }
        } else {
            None
        }
    }
    fn is_in_x_range(&self, px: i64) -> bool {
        0 <= px && px < min(self.width(), self.pixels_per_line())
    }
    fn is_in_y_range(&self, py: i64) -> bool {
        0 <= py && py < self.height()
    }
}

/// # Safety
///
/// (x, y) must be a valid point in the buf
unsafe fn unchecked_draw_point<T: Bitmap>(buf: &mut T, color: u32, x: i64, y: i64) {
    *buf.unchecked_pixel_at_mut(x, y) = color;
}

fn draw_point<T: Bitmap>(buf: &mut T, color: u32, x: i64, y: i64) -> Result<()> {
    *(buf
        .pixel_at_mut(x, y)
        .ok_or("pixel point is Out of Range!")?) = color;
    Ok(())
}

pub fn fill_rect<T: Bitmap>(
    buf: &mut T,
    color: u32,
    px: i64,
    py: i64,
    w: i64,
    h: i64,
) -> Result<()> {
    if !buf.is_in_x_range(px)
        || !buf.is_in_y_range(py)
        || !buf.is_in_x_range(px + w - 1)
        || !buf.is_in_y_range(py + h - 1)
    {
        return Err("view_rect: Out of Range");
    }
    for y in py..py + h {
        for x in px..px + w {
            unsafe {
                unchecked_draw_point(buf, color, x, y);
            }
        }
    }
    Ok(())
}
/// ## Calculation
/// ```
/// ib = floor((db/da) * ia + 0.5)
/// <=> ib = floor((2 * db * ia + da) / (2 * da))
/// ```
/// Since `/` for i64 operation rounds towards zero (`floor`) due to https://doc.rust-lang.org/std/primitive.i64.html#impl-Div-for-i64,
/// ```
/// <=> ib = (2 * db * ia + da) / da / 2
/// ```
fn calc_slope_point(da: i64, db: i64, ia: i64) -> Option<i64> {
    if da < db {
        None
    } else if da == 0 {
        Some(0)
    } else if (0..=da).contains(&ia) {
        Some((2 * db * ia + da) / da / 2)
    } else {
        None
    }
}

fn draw_line<T: Bitmap>(buf: &mut T, color: u32, x0: i64, y0: i64, x1: i64, y1: i64) -> Result<()> {
    if !buf.is_in_x_range(x0)
        || !buf.is_in_x_range(x1)
        || !buf.is_in_y_range(y0)
        || !buf.is_in_y_range(y1)
    {
        return Err("draw_line terminal points out of range");
    }

    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sign_x = (x1 - x0).signum();
    let sign_y = (y1 - y0).signum();

    if dx > dy {
        for (rx, ry) in
            (0..dx).flat_map(|in_x| calc_slope_point(dx, dy, in_x).map(|in_y| (in_x, in_y)))
        {
            draw_point(buf, color, x0 + rx * sign_x, y0 + ry * sign_y)?;
        }
    } else {
        for (rx, ry) in
            (0..dy).flat_map(|in_y| calc_slope_point(dy, dx, in_y).map(|in_x| (in_x, in_y)))
        {
            draw_point(buf, color, x0 + rx * sign_x, y0 + ry * sign_y)?;
        }
    }
    Ok(())
}

pub fn draw_font_fg<T: Bitmap>(buf: &mut T, x: i64, y: i64, color: u32, c: char) {
    if let Some(font) = lookup_font(c) {
        for (dy, row) in font.iter().enumerate() {
            for (dx, pixel) in row.iter().enumerate() {
                let color = match pixel {
                    '*' => color,
                    _ => continue,
                };
                let _ = draw_point(buf, color, x + dx as i64, y + dy as i64);
            }
        }
    }
}

fn lookup_font(c: char) -> Option<[[char; 8]; 16]> {
    const FONT_SOURCE: &str = include_str!("./font.txt");
    if let Ok(c_wanted) = u8::try_from(c) {
        let mut src_line = FONT_SOURCE.split('\n');
        while let Some(row) = src_line.next() {
            if let Some(line) = row.strip_prefix("0x") {
                // e.g "0x41" -> "41"
                if let Ok(c_entry) = u8::from_str_radix(line, 16) {
                    // e.g. "41" -> 0x41: u8
                    //
                    if c_entry != c_wanted {
                        continue;
                    }

                    let mut font = [['*'; 8]; 16];
                    // →
                    // ↓
                    // not changing src_line split's state
                    for (y, line) in src_line.clone().take(16).enumerate() {
                        for (x, c) in line.chars().enumerate() {
                            if let Some(e) = font[y].get_mut(x) {
                                *e = c;
                            }
                        }
                    }
                    return Some(font);
                }
            }
        }
    }
    None
}

pub fn draw_test_pattern<T: Bitmap>(buf: &mut T) {
    let w = 128;
    let left = buf.width() - w - 1;
    let colors = [0x000000, 0xff0000, 0x00ff00, 0x0000ff];
    let h = 64;
    for (i, c) in colors.iter().enumerate() {
        let y = i as i64 * h;
        fill_rect(buf, *c, left, y, h, h).expect("fill_rect failed");
        fill_rect(buf, !*c, left + h, y, h, h).expect("fill_rect failed");
    }
    let points = [(0, 0), (0, w), (w, 0), (w, w)];
    for (x0, y0) in points.iter() {
        for (x1, y1) in points.iter() {
            let _ = draw_line(buf, 0xffffff, left + *x0, *y0, left + *x1, *y1);
        }
    }
    draw_str_fg(buf, left, h * colors.len() as i64, 0x00ff00, "0123456789");
    draw_str_fg(buf, left, h * colors.len() as i64 + 16, 0x00ff00, "ABCDEF");
}

pub fn draw_str_fg<T: Bitmap>(buf: &mut T, x: i64, y: i64, color: u32, s: &str) {
    for (i, c) in s.chars().enumerate() {
        draw_font_fg(buf, x + i as i64 * 8, y, color, c);
    }
}
