//! FOX desktop calculator, as a [`Component`](foxtk::prelude::Component).
//!
//! The keypad and the operator stack follow the FOX 1.6 calculator: scientific
//! functions, bases, angle units, memory, and parentheses. The window, title,
//! help, and memory icons are the original GIF and BMP files. Settings are
//! stored in the FOX registry under the same `SETTINGS` keys as the C++
//! calculator, except the display font, which is saved as a family and a size.
//! The window position and size use `x`, `y`, `w`, and `h`.
//! Double-click a color well to edit it. Help opens a read-only text dialog.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use foxtk::prelude::*;

const STACK: usize = 32;
const DECIMAL_LIMIT: i32 = 16;
const GOLDEN_RATIO: f64 = 1.618_033_988_749_895;
const MOD_INV: u8 = 1;
const MOD_HYP: u8 = 2;
const MOD_ENT: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Angle {
    Deg,
    #[default]
    Rad,
    Gra,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Exponent {
    Always,
    Never,
    #[default]
    Maybe,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dy {
    Or,
    Xor,
    And,
    Sub,
    Add,
    Mod,
    Idiv,
    Div,
    Mul,
    XToY,
    XToInvY,
    Per,
    Com,
    LPar,
}

#[derive(Clone, Copy)]
enum Key {
    Digit(u32),
    Point,
    Exp,
    Clear,
    ClearAll,
    PlusMin,
    Inverse,
    Hyper,
    Sin,
    Cos,
    Tan,
    Log,
    Ln,
    Pi,
    Fac,
    Per,
    Com,
    Recip,
    Power,
    Sqrt,
    Shl,
    Shr,
    Log2,
    LPar,
    RPar,
    And,
    Or,
    Xor,
    Not,
    Mul,
    Div,
    Mod,
    Add,
    Sub,
    Enter,
    MemRec,
    MemAdd,
    MemSub,
    MemClr,
    Base(u32),
    Angle(Angle),
}

#[derive(Clone)]
enum Event {
    Key(Key),
    Precision(i32),
    Exponent(Exponent),
    Beep(bool),
    Saved(Saved),
    Colors(Colors),
    Font(String, i32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Colors {
    digit: u32,
    hex: u32,
    operator: u32,
    function: u32,
    memory: u32,
    inverse: u32,
    hyper: u32,
    clear: u32,
    clear_all: u32,
    display: u32,
    number: u32,
    base: u32,
    angle: u32,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            digit: Color::from_rgb(94, 209, 204).bits(),
            hex: Color::from_rgb(151, 189, 206).bits(),
            operator: Color::from_rgb(255, 222, 163).bits(),
            function: Color::from_rgb(158, 213, 188).bits(),
            memory: Color::from_rgb(181, 207, 227).bits(),
            inverse: Color::from_rgb(224, 222, 69).bits(),
            hyper: Color::from_rgb(224, 222, 69).bits(),
            clear: Color::from_rgb(238, 148, 0).bits(),
            clear_all: Color::from_rgb(238, 118, 0).bits(),
            display: Color::from_rgb(255, 255, 255).bits(),
            number: Color::from_rgb(0, 0, 0).bits(),
            base: Color::from_rgb(203, 203, 203).bits(),
            angle: Color::from_rgb(203, 203, 203).bits(),
        }
    }
}

#[derive(Clone)]
struct Saved {
    colors: Colors,
    base: u32,
    angles: Angle,
    precision: usize,
    exponent: Exponent,
    beep: bool,
    recall: f64,
    font_family: String,
    font_size: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Saved {
    fn read(app: &foxtk::App) -> Self {
        let colors = Colors::default();
        Self {
            colors: Colors {
                digit: app
                    .read_color("SETTINGS", "digitcolor", Color::from_bits(colors.digit))
                    .bits(),
                hex: app
                    .read_color("SETTINGS", "hexdigitcolor", Color::from_bits(colors.hex))
                    .bits(),
                operator: app
                    .read_color(
                        "SETTINGS",
                        "operatorcolor",
                        Color::from_bits(colors.operator),
                    )
                    .bits(),
                function: app
                    .read_color(
                        "SETTINGS",
                        "functioncolor",
                        Color::from_bits(colors.function),
                    )
                    .bits(),
                memory: app
                    .read_color("SETTINGS", "memorycolor", Color::from_bits(colors.memory))
                    .bits(),
                inverse: app
                    .read_color("SETTINGS", "inversecolor", Color::from_bits(colors.inverse))
                    .bits(),
                hyper: app
                    .read_color("SETTINGS", "hypercolor", Color::from_bits(colors.hyper))
                    .bits(),
                clear: app
                    .read_color("SETTINGS", "clearcolor", Color::from_bits(colors.clear))
                    .bits(),
                clear_all: app
                    .read_color(
                        "SETTINGS",
                        "clearallcolor",
                        Color::from_bits(colors.clear_all),
                    )
                    .bits(),
                display: app
                    .read_color("SETTINGS", "displaycolor", Color::from_bits(colors.display))
                    .bits(),
                number: app
                    .read_color(
                        "SETTINGS",
                        "displaynumbercolor",
                        Color::from_bits(colors.number),
                    )
                    .bits(),
                base: app
                    .read_color("SETTINGS", "numbasecolor", Color::from_bits(colors.base))
                    .bits(),
                angle: app
                    .read_color("SETTINGS", "anglemodecolor", Color::from_bits(colors.angle))
                    .bits(),
            },
            base: app.read_int("SETTINGS", "base", 10) as u32,
            angles: angle_from_registry(app.read_int("SETTINGS", "angles", 1)),
            precision: app.read_int("SETTINGS", "precision", 10).clamp(1, 30) as usize,
            exponent: exponent_from_registry(app.read_int("SETTINGS", "exponent", 2)),
            beep: app.read_int("SETTINGS", "beep", 1) != 0,
            recall: app.read_real("SETTINGS", "memory", 0.0),
            font_family: app.read_string("SETTINGS", "displayfontfamily", ""),
            font_size: app.read_int("SETTINGS", "displayfontsize", 0),
            x: app.read_int("SETTINGS", "x", 50),
            y: app.read_int("SETTINGS", "y", 50),
            w: app.read_int("SETTINGS", "w", 0),
            h: app.read_int("SETTINGS", "h", 0),
        }
    }
}

struct Model {
    display: String,
    numstack: [f64; STACK],
    numsp: usize,
    opstack: [Dy; STACK],
    opsp: isize,
    recall: f64,
    limit: i32,
    digits: i32,
    base: u32,
    angles: Angle,
    precision: usize,
    exponent: Exponent,
    beep: bool,
    modifiers: u8,
    colors: Colors,
    font_family: String,
    font_size: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            display: "0".into(),
            numstack: [0.0; STACK],
            numsp: 0,
            opstack: [Dy::Add; STACK],
            opsp: -1,
            recall: 0.0,
            limit: DECIMAL_LIMIT,
            digits: 1,
            base: 10,
            angles: Angle::Rad,
            precision: 10,
            exponent: Exponent::Maybe,
            beep: true,
            modifiers: 0,
            colors: Colors::default(),
            font_family: String::new(),
            font_size: 0,
            x: 50,
            y: 50,
            w: 0,
            h: 0,
        }
    }
}

impl Model {
    fn getnum(&self) -> f64 {
        self.numstack[self.numsp]
    }

    fn setnum(&mut self, num: f64) {
        self.numstack[self.numsp] = num;
    }

    fn pushnum(&mut self, num: f64) -> bool {
        if self.numsp + 1 >= STACK {
            self.show_error();
            return false;
        }
        self.numsp += 1;
        self.numstack[self.numsp] = num;
        true
    }

    fn popnum(&mut self) -> f64 {
        let value = self.numstack[self.numsp];
        if self.numsp > 0 {
            self.numsp -= 1;
        }
        value
    }

    fn press(&mut self, key: Key) {
        match key {
            Key::Digit(digit) => self.digit(digit),
            Key::Point => self.point(),
            Key::Exp => self.exponent_key(),
            Key::Clear => self.clear(),
            Key::ClearAll => self.clear_all(),
            Key::PlusMin => self.plus_min(),
            Key::Inverse => self.modifiers ^= MOD_INV,
            Key::Hyper => self.modifiers ^= MOD_HYP,
            Key::Sin => self.unary_trig(Trig::Sin),
            Key::Cos => self.unary_trig(Trig::Cos),
            Key::Tan => self.unary_trig(Trig::Tan),
            Key::Log => self.unary_log(false),
            Key::Ln => self.unary_log(true),
            Key::Pi => self.constant(),
            Key::Fac => self.unary(Un::Fac),
            Key::Per => self.dyadic(Dy::Per),
            Key::Com => self.dyadic(Dy::Com),
            Key::Recip => self.unary(Un::Recip),
            Key::Power => self.dyadic(if self.modifiers & MOD_INV == 0 {
                Dy::XToY
            } else {
                Dy::XToInvY
            }),
            Key::Sqrt => self.unary(if self.modifiers & MOD_INV == 0 {
                Un::Sqrt
            } else {
                Un::Square
            }),
            Key::Shl => self.unary(Un::Shl),
            Key::Shr => self.unary(if self.modifiers & MOD_INV == 0 {
                Un::Shr
            } else {
                Un::Sar
            }),
            Key::Log2 => self.unary(if self.modifiers & MOD_INV == 0 {
                Un::Log2
            } else {
                Un::Exp2
            }),
            Key::LPar => self.lparen(),
            Key::RPar => self.rparen(),
            Key::And => self.dyadic(Dy::And),
            Key::Or => self.dyadic(Dy::Or),
            Key::Xor => self.dyadic(Dy::Xor),
            Key::Not => self.unary(Un::Not),
            Key::Mul => self.dyadic(Dy::Mul),
            Key::Div => self.dyadic(Dy::Div),
            Key::Mod => self.dyadic(if self.modifiers & MOD_INV == 0 {
                Dy::Mod
            } else {
                Dy::Idiv
            }),
            Key::Add => self.dyadic(Dy::Add),
            Key::Sub => self.dyadic(Dy::Sub),
            Key::Enter => self.evaluate(),
            Key::MemRec => {
                let recall = self.recall;
                self.setnum(recall);
                self.set_display_value(recall);
                self.modifiers = 0;
            }
            Key::MemAdd => {
                self.recall += self.getnum();
                self.modifiers = 0;
            }
            Key::MemSub => {
                self.recall -= self.getnum();
                self.modifiers = 0;
            }
            Key::MemClr => {
                self.recall = 0.0;
                self.modifiers = 0;
            }
            Key::Base(base) => self.set_base(base),
            Key::Angle(angle) => self.angles = angle,
        }
    }

    fn digit(&mut self, digit: u32) {
        if self.base <= digit {
            return;
        }
        let hex = char::from_digit(digit, 16)
            .unwrap_or('0')
            .to_ascii_uppercase();
        if self.modifiers & MOD_ENT == 0 {
            self.display.clear();
            self.digits = 0;
        }
        if self.base == 10
            && let Some(mark) = self.display.find('E')
        {
            let mut pos = mark + 1;
            let bytes = self.display.as_bytes();
            if bytes.get(pos).is_some_and(|ch| *ch == b'+' || *ch == b'-') {
                pos += 1;
            }
            let exp = &self.display[pos..];
            let replace = exp.starts_with('0') || exp.len() >= 3;
            if replace {
                let mut shifted = exp.to_owned();
                if !shifted.is_empty() {
                    shifted.remove(0);
                }
                shifted.push(hex);
                self.display.truncate(pos);
                self.display.push_str(&shifted);
            } else {
                self.display.push(hex);
            }
        } else if self.digits < self.limit {
            self.display.push(hex);
            self.digits += 1;
        }
        let value = self.parse_display();
        self.setnum(value);
        self.modifiers |= MOD_ENT;
    }

    fn point(&mut self) {
        if self.modifiers & MOD_ENT == 0 {
            self.display = "0".into();
            self.digits = 1;
        }
        if self.base == 10 && !self.display.contains('.') && !self.display.contains('E') {
            self.display.push('.');
        }
        let value = self.parse_display();
        self.setnum(value);
        self.modifiers |= MOD_ENT;
    }

    fn exponent_key(&mut self) {
        if self.modifiers & MOD_ENT == 0 {
            self.display = "0".into();
            self.digits = 1;
        }
        if self.base == 10 && !self.display.contains('E') {
            self.display.push_str("E+0");
        }
        let value = self.parse_display();
        self.setnum(value);
        self.modifiers |= MOD_ENT;
    }

    fn plus_min(&mut self) {
        if self.modifiers & MOD_ENT == 0 {
            self.unary(Un::Neg);
            return;
        }
        if self.base == 10
            && let Some(mark) = self.display.find('E')
        {
            let sign_at = mark + 1;
            let sign = self.display.as_bytes().get(sign_at).copied();
            match sign {
                Some(b'+') => self.display.replace_range(sign_at..=sign_at, "-"),
                Some(b'-') => self.display.replace_range(sign_at..=sign_at, "+"),
                _ => self.display.insert(sign_at, '-'),
            }
        } else if let Some(rest) = self.display.strip_prefix('-') {
            self.display = rest.to_owned();
        } else if self.display.starts_with('+') {
            self.display.replace_range(0..1, "-");
        } else if self.display != "0" {
            self.display.insert(0, '-');
        }
        let value = self.parse_display();
        self.setnum(value);
    }

    fn clear(&mut self) {
        self.set_display_value(0.0);
        self.setnum(0.0);
        self.modifiers = 0;
    }

    fn clear_all(&mut self) {
        self.numstack = [0.0; STACK];
        self.numsp = 0;
        self.opsp = -1;
        self.modifiers = 0;
        self.set_display_value(0.0);
    }

    fn set_base(&mut self, base: u32) {
        let (base, limit) = match base {
            2 => (2, 32),
            8 => (8, 11),
            16 => (16, 8),
            _ => (10, DECIMAL_LIMIT),
        };
        self.base = base;
        self.limit = limit;
        let value = self.getnum();
        self.set_display_value(value);
        self.modifiers = 0;
    }

    fn set_precision(&mut self, precision: i32) {
        self.precision = precision.clamp(1, 30) as usize;
        let value = self.getnum();
        self.set_display_value(value);
        self.modifiers = 0;
    }

    fn restore(&mut self, saved: Saved) {
        self.colors = saved.colors;
        self.recall = saved.recall;
        self.beep = saved.beep;
        self.exponent = saved.exponent;
        self.angles = saved.angles;
        self.font_family = saved.font_family;
        self.font_size = saved.font_size;
        self.x = saved.x;
        self.y = saved.y;
        self.w = saved.w;
        self.h = saved.h;
        self.precision = saved.precision.clamp(1, 30);
        self.set_base(saved.base);
    }

    fn set_exponent(&mut self, exponent: Exponent) {
        self.exponent = exponent;
        let value = self.getnum();
        self.set_display_value(value);
        self.modifiers = 0;
    }

    fn lparen(&mut self) {
        if self.opsp + 1 >= STACK as isize {
            self.show_error();
            return;
        }
        self.opsp += 1;
        self.opstack[self.opsp as usize] = Dy::LPar;
        self.setnum(0.0);
        self.set_display_value(0.0);
        self.modifiers = 0;
    }

    fn rparen(&mut self) {
        while self.opsp >= 0 {
            let op = self.opstack[self.opsp as usize];
            self.opsp -= 1;
            if op == Dy::LPar {
                break;
            }
            self.dyop(op);
        }
        let value = self.getnum();
        self.set_display_value(value);
        self.modifiers = 0;
    }

    fn dyadic(&mut self, op: Dy) {
        let push = self.opsp < 0
            || self.opstack[self.opsp as usize] == Dy::LPar
            || priority(op) > priority(self.opstack[self.opsp as usize]);
        if push {
            if self.opsp + 1 >= STACK as isize {
                self.show_error();
                return;
            }
            if !self.pushnum(self.getnum()) {
                return;
            }
            self.opsp += 1;
            self.opstack[self.opsp as usize] = op;
        } else {
            let pending = self.opstack[self.opsp as usize];
            self.dyop(pending);
            if !self.pushnum(self.getnum()) {
                return;
            }
            self.opstack[self.opsp as usize] = op;
        }
        self.modifiers = 0;
    }

    fn evaluate(&mut self) {
        while self.opsp >= 0 {
            let op = self.opstack[self.opsp as usize];
            self.opsp -= 1;
            if op != Dy::LPar {
                self.dyop(op);
            }
        }
        let value = self.getnum();
        self.set_display_value(value);
        self.modifiers = 0;
    }

    fn dyop(&mut self, op: Dy) {
        let val = self.popnum();
        let acc = self.getnum();
        let acc = match op {
            Dy::Or => f64::from(as_u32(acc) | as_u32(val)),
            Dy::Xor => f64::from(as_u32(acc) ^ as_u32(val)),
            Dy::And => f64::from(as_u32(acc) & as_u32(val)),
            Dy::Sub => acc - val,
            Dy::Add => acc + val,
            Dy::Mod => acc % val.abs(),
            Dy::Idiv => (acc / val).trunc(),
            Dy::Div => acc / val,
            Dy::Mul => acc * val,
            Dy::XToY => acc.powf(val),
            Dy::XToInvY => acc.powf(1.0 / val),
            Dy::Per => permutations(acc, val),
            Dy::Com => combinations(acc, val),
            Dy::LPar => acc,
        };
        self.setnum(acc);
        self.set_display_value(acc);
        self.modifiers = 0;
    }

    fn unary(&mut self, op: Un) {
        let val = self.getnum();
        let acc = match op {
            Un::Not => f64::from(!as_u32(val)),
            Un::Neg => -val,
            Un::Shl => f64::from(as_u32(val) << 1),
            Un::Shr => f64::from(as_u32(val) >> 1),
            Un::Sar => f64::from((as_u32(val) >> 1) | (as_u32(val) & 0x8000_0000)),
            Un::Recip => 1.0 / val,
            Un::Fac => factorial(val),
            Un::Sqrt => val.sqrt(),
            Un::Square => val * val,
            Un::Log2 => val.log2(),
            Un::Exp2 => 2.0_f64.powf(val),
            Un::Log => val.log10(),
            Un::Exp10 => 10.0_f64.powf(val),
            Un::Ln => val.ln(),
            Un::Exp => val.exp(),
        };
        self.setnum(acc);
        self.set_display_value(acc);
        self.modifiers = 0;
    }

    fn unary_trig(&mut self, which: Trig) {
        let val = self.getnum();
        let inv = self.modifiers & MOD_INV != 0;
        let hyp = self.modifiers & MOD_HYP != 0;
        let acc = match (which, inv, hyp) {
            (Trig::Sin, false, false) => self.trig_arg(val).sin(),
            (Trig::Cos, false, false) => self.trig_arg(val).cos(),
            (Trig::Tan, false, false) => self.trig_arg(val).tan(),
            (Trig::Sin, true, false) => self.trig_res(val.asin()),
            (Trig::Cos, true, false) => self.trig_res(val.acos()),
            (Trig::Tan, true, false) => self.trig_res(val.atan()),
            (Trig::Sin, false, true) => val.sinh(),
            (Trig::Cos, false, true) => val.cosh(),
            (Trig::Tan, false, true) => val.tanh(),
            (Trig::Sin, true, true) => (val + (val * val + 1.0).sqrt()).ln(),
            (Trig::Cos, true, true) => (val + (val * val - 1.0).sqrt()).ln(),
            (Trig::Tan, true, true) => 0.5 * ((1.0 + val) / (1.0 - val)).ln(),
        };
        self.setnum(acc);
        self.set_display_value(acc);
        self.modifiers = 0;
    }

    fn unary_log(&mut self, natural: bool) {
        let inverse = self.modifiers & MOD_INV != 0;
        let op = match (natural, inverse) {
            (false, false) => Un::Log,
            (false, true) => Un::Exp10,
            (true, false) => Un::Ln,
            (true, true) => Un::Exp,
        };
        self.unary(op);
    }

    fn constant(&mut self) {
        let inv = self.modifiers & MOD_INV != 0;
        let hyp = self.modifiers & MOD_HYP != 0;
        let value = match (hyp, inv) {
            (false, false) => std::f64::consts::PI,
            (false, true) => std::f64::consts::E,
            (true, false) => GOLDEN_RATIO,
            (true, true) => 1.0 / GOLDEN_RATIO,
        };
        self.setnum(value);
        self.set_display_value(value);
        self.modifiers = 0;
    }

    fn trig_arg(&self, ang: f64) -> f64 {
        match self.angles {
            Angle::Deg => ang.to_radians(),
            Angle::Gra => ang * (std::f64::consts::PI / 200.0),
            Angle::Rad => ang,
        }
    }

    fn trig_res(&self, res: f64) -> f64 {
        match self.angles {
            Angle::Deg => res.to_degrees(),
            Angle::Gra => res * (200.0 / std::f64::consts::PI),
            Angle::Rad => res,
        }
    }

    fn parse_display(&self) -> f64 {
        if self.base == 10 {
            self.display.parse::<f64>().unwrap_or(0.0)
        } else {
            u32::from_str_radix(self.display.trim(), self.base).unwrap_or(0) as f64
        }
    }

    fn set_display_value(&mut self, mut val: f64) {
        if val.is_nan() {
            self.show_error();
            return;
        }
        if val.is_infinite() {
            self.display = if val.is_sign_negative() {
                "-INF".into()
            } else {
                "+INF".into()
            };
            self.beep();
            return;
        }
        if self.base == 10 {
            if val == 0.0 {
                val = 0.0;
            }
            self.display = format_decimal(val, self.precision, self.exponent);
        } else {
            self.display = format_integer(as_u32(val), self.base);
        }
    }

    fn show_error(&mut self) {
        self.display = "ERROR".into();
        self.beep();
    }

    fn beep(&self) {
        if self.beep {
            eprint!("\u{7}");
        }
    }

    fn decimal(&self) -> bool {
        self.base == 10
    }
}

#[derive(Clone, Copy)]
enum Un {
    Not,
    Neg,
    Shl,
    Shr,
    Sar,
    Recip,
    Fac,
    Sqrt,
    Square,
    Log2,
    Exp2,
    Log,
    Exp10,
    Ln,
    Exp,
}

#[derive(Clone, Copy)]
enum Trig {
    Sin,
    Cos,
    Tan,
}

fn priority(op: Dy) -> u8 {
    match op {
        Dy::Or | Dy::Xor | Dy::And => 1,
        Dy::Sub | Dy::Add => 2,
        Dy::Mod | Dy::Idiv | Dy::Div | Dy::Mul => 3,
        Dy::XToY | Dy::XToInvY => 4,
        Dy::Per | Dy::Com => 5,
        Dy::LPar => 8,
    }
}

fn as_u32(val: f64) -> u32 {
    let n = val.floor();
    if !n.is_finite() {
        return 0;
    }
    n.rem_euclid(4_294_967_296.0) as u32
}

fn factorial(n: f64) -> f64 {
    let mut num = n.floor();
    if num < 0.0 || num != n {
        return f64::NAN;
    }
    let mut result: f64 = 1.0;
    while num > 0.0 {
        if !result.is_finite() {
            break;
        }
        result *= num;
        num -= 1.0;
    }
    result
}

fn permutations(n: f64, r: f64) -> f64 {
    let mut num = n.floor();
    let mut den = r.floor();
    if num < 0.0 || den < 0.0 || den > num || num != n || den != r {
        return f64::NAN;
    }
    let mut result: f64 = 1.0;
    while den > 0.0 {
        if !result.is_finite() {
            break;
        }
        result *= num;
        num -= 1.0;
        den -= 1.0;
    }
    result
}

fn combinations(n: f64, r: f64) -> f64 {
    let mut num = n.floor();
    let mut den = r.floor();
    if num < 0.0 || den < 0.0 || den > num || num != n || den != r {
        return f64::NAN;
    }
    let mut numerator: f64 = 1.0;
    let mut denominator: f64 = 1.0;
    while den > 0.0 {
        if !numerator.is_finite() {
            break;
        }
        numerator *= num;
        denominator *= den;
        num -= 1.0;
        den -= 1.0;
    }
    numerator / denominator
}

fn format_integer(value: u32, base: u32) -> String {
    match base {
        2 => format!("{value:b}"),
        8 => format!("{value:o}"),
        16 => format!("{value:X}"),
        _ => format!("{value}"),
    }
}

fn format_decimal(val: f64, precision: usize, exponent: Exponent) -> String {
    if val == 0.0 {
        return "0".into();
    }
    let prec = precision.min(16);
    let scientific = match exponent {
        Exponent::Always => true,
        Exponent::Never => false,
        Exponent::Maybe => {
            let abs = val.abs();
            abs >= 10f64.powi(prec as i32) || abs < 1e-4
        }
    };
    if scientific {
        normalize_exponent(&format!("{val:.prec$e}"))
    } else {
        trim_trailing_zeros(&format!("{val:.prec$}"))
    }
}

fn normalize_exponent(text: &str) -> String {
    let Some(mark) = text.find('e').or_else(|| text.find('E')) else {
        return text.to_owned();
    };
    let (mant, exp) = text.split_at(mark);
    let exp = &exp[1..];
    let (sign, digits) = if let Some(rest) = exp.strip_prefix('+') {
        ("+", rest)
    } else if let Some(rest) = exp.strip_prefix('-') {
        ("-", rest)
    } else {
        ("+", exp)
    };
    format!("{mant}E{sign}{digits}")
}

fn trim_trailing_zeros(text: &str) -> String {
    let Some((head, frac)) = text.split_once('.') else {
        return text.to_owned();
    };
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        head.to_owned()
    } else {
        format!("{head}.{frac}")
    }
}

struct Calculator {
    display: foxtk::TextField,
    bases: [foxtk::Button; 4],
    angles: [foxtk::Button; 3],
    inverse: foxtk::Button,
    hyper: foxtk::Button,
    recip: foxtk::Button,
    power: foxtk::Button,
    sqrt: foxtk::Button,
    log2: foxtk::Button,
    pi: foxtk::Button,
    shift_right: foxtk::Button,
    factorial: foxtk::Button,
    permut: foxtk::Button,
    combin: foxtk::Button,
    sin: foxtk::Button,
    cos: foxtk::Button,
    tan: foxtk::Button,
    log: foxtk::Button,
    ln: foxtk::Button,
    point: foxtk::Button,
    exp: foxtk::Button,
    modulo: foxtk::Button,
    digits: [foxtk::Button; 16],
    plus_min: foxtk::Button,
    shift_left: foxtk::Button,
    operators: [foxtk::Button; 14],
    memory_keys: [foxtk::Button; 4],
    clear: foxtk::Button,
    clear_all: foxtk::Button,
    live_colors: Rc<RefCell<Colors>>,
    live_font: Rc<RefCell<(String, i32)>>,
    live_settings: Rc<RefCell<(Exponent, usize, bool)>>,
    updates: Cell<u8>,
    placed: Cell<bool>,
}

impl Calculator {
    fn paint(&self, model: &Model) {
        let colors = model.colors;
        for button in &self.digits[..10] {
            paint(button, colors.digit);
        }
        for button in &self.digits[10..] {
            paint(button, colors.hex);
        }
        for button in [
            &self.plus_min,
            &self.recip,
            &self.power,
            &self.sqrt,
            &self.log2,
            &self.pi,
            &self.shift_left,
            &self.shift_right,
            &self.factorial,
            &self.permut,
            &self.combin,
            &self.sin,
            &self.cos,
            &self.tan,
            &self.log,
            &self.ln,
        ] {
            paint(button, colors.function);
        }
        for button in &self.operators {
            paint(button, colors.operator);
        }
        for button in &self.memory_keys {
            paint(button, colors.memory);
        }
        paint(&self.inverse, colors.inverse);
        paint(&self.hyper, colors.hyper);
        paint(&self.clear, colors.clear);
        paint(&self.clear_all, colors.clear_all);
        for button in &self.bases {
            paint_group(button, colors.base);
        }
        for button in &self.angles {
            paint_group(button, colors.angle);
        }
        let display = Color::from_bits(colors.display);
        self.display.set_back_color(display);
        self.display.set_hilite_color(display.hilite());
        self.display.set_shadow_color(display.shadow());
        self.display.set_text_color(Color::from_bits(colors.number));
        if !model.font_family.is_empty() && model.font_size > 0 {
            self.display.set_font(&model.font_family, model.font_size);
        }
        *self.live_colors.borrow_mut() = colors;
        *self.live_font.borrow_mut() = (model.font_family.clone(), model.font_size);
    }

    fn place(&self, model: &Model) {
        if self.placed.get() || self.updates.get() == 0 {
            return;
        }
        self.placed.set(true);
        self.display.place_shell(model.x, model.y, model.w, model.h);
    }

    fn persist(&self, model: &Model) {
        if self.updates.get() == 0 {
            self.updates.set(1);
            return;
        }
        let app = self.display.app();
        let colors = model.colors;
        app.write_int("SETTINGS", "base", model.base as i32);
        app.write_int("SETTINGS", "angles", model.angles as i32);
        app.write_int("SETTINGS", "exponent", exponent_to_registry(model.exponent));
        app.write_int("SETTINGS", "precision", model.precision as i32);
        app.write_int("SETTINGS", "beep", i32::from(model.beep));
        app.write_real("SETTINGS", "memory", model.recall);
        app.write_color("SETTINGS", "digitcolor", Color::from_bits(colors.digit));
        app.write_color("SETTINGS", "hexdigitcolor", Color::from_bits(colors.hex));
        app.write_color(
            "SETTINGS",
            "operatorcolor",
            Color::from_bits(colors.operator),
        );
        app.write_color(
            "SETTINGS",
            "functioncolor",
            Color::from_bits(colors.function),
        );
        app.write_color("SETTINGS", "memorycolor", Color::from_bits(colors.memory));
        app.write_color("SETTINGS", "inversecolor", Color::from_bits(colors.inverse));
        app.write_color("SETTINGS", "hypercolor", Color::from_bits(colors.hyper));
        app.write_color("SETTINGS", "clearcolor", Color::from_bits(colors.clear));
        app.write_color(
            "SETTINGS",
            "clearallcolor",
            Color::from_bits(colors.clear_all),
        );
        app.write_color("SETTINGS", "displaycolor", Color::from_bits(colors.display));
        app.write_color(
            "SETTINGS",
            "displaynumbercolor",
            Color::from_bits(colors.number),
        );
        app.write_color("SETTINGS", "numbasecolor", Color::from_bits(colors.base));
        app.write_color("SETTINGS", "anglemodecolor", Color::from_bits(colors.angle));
        app.write_string("SETTINGS", "displayfontfamily", &model.font_family);
        app.write_int("SETTINGS", "displayfontsize", model.font_size);
        write_geometry(&app, &self.display);
    }
}

impl Component for Calculator {
    type Event = Event;
    type State = Model;

    fn handle(
        event: Self::Event,
        model: &mut Self::State,
        _: Sender<Self::Event>,
    ) -> ComponentOutcome {
        match event {
            Event::Key(key) => model.press(key),
            Event::Precision(precision) => model.set_precision(precision),
            Event::Exponent(exponent) => model.set_exponent(exponent),
            Event::Beep(beep) => model.beep = beep,
            Event::Saved(saved) => model.restore(saved),
            Event::Colors(colors) => model.colors = colors,
            Event::Font(family, size) => {
                model.font_family = family;
                model.font_size = size;
            }
        }
        ComponentOutcome::Changed
    }

    fn update(&self, model: &Self::State) {
        self.display.update(&model.display);
        let decimal = model.decimal();
        let inv = model.modifiers & MOD_INV != 0;
        let hyp = model.modifiers & MOD_HYP != 0;
        engage(&self.inverse, inv);
        engage(&self.hyper, hyp);
        label(&self.recip, "1/x", decimal);
        label(&self.power, if inv { "x^1/y" } else { "x^y" }, decimal);
        label(&self.sqrt, if inv { "x^2" } else { "sqrt" }, decimal);
        label(&self.log2, if inv { "2^x" } else { "2log" }, decimal);
        label(
            &self.pi,
            match (hyp, inv) {
                (false, false) => "pi",
                (false, true) => "e",
                (true, false) => "phi",
                (true, true) => "1/phi",
            },
            decimal,
        );
        label(&self.shift_right, if inv { "SAR" } else { "SHR" }, true);
        label(&self.factorial, "x!", decimal);
        label(&self.permut, "nPr", decimal);
        label(&self.combin, "nCr", decimal);
        label(&self.sin, &trig_label("sin", inv, hyp), decimal);
        label(&self.cos, &trig_label("cos", inv, hyp), decimal);
        label(&self.tan, &trig_label("tan", inv, hyp), decimal);
        label(&self.log, if inv { "10^x" } else { "log" }, decimal);
        label(&self.ln, if inv { "e^x" } else { "ln" }, decimal);
        label(&self.point, ".", decimal);
        label(&self.exp, "EXP", decimal);
        label(&self.modulo, if inv { "div" } else { "mod" }, decimal);
        for (index, button) in self.digits.iter().enumerate() {
            button.set_enable((index as u32) < model.base);
        }
        for (button, base) in self.bases.iter().zip([16, 10, 8, 2]) {
            engage(button, model.base == base);
        }
        for (button, angle) in self.angles.iter().zip([Angle::Deg, Angle::Rad, Angle::Gra]) {
            engage(button, model.angles == angle);
        }
        *self.live_settings.borrow_mut() = (model.exponent, model.precision, model.beep);
        self.paint(model);
        self.place(model);
        self.persist(model);
    }

    fn new(parent: &impl CompositeExt, sender: Sender<Self::Event>) -> Self {
        let app = parent.app();
        let big = foxtk::Icon::from_gif(&app, include_bytes!("icons/bigcalc.gif"));
        let mini = foxtk::Icon::from_gif(&app, include_bytes!("icons/tinycalc.gif"));
        let question = foxtk::Icon::from_gif(&app, include_bytes!("icons/question.gif"));
        let memory_icon = foxtk::Icon::from_bmp(&app, include_bytes!("icons/constmem.bmp"));
        let palette = foxtk::Icon::from_gif(&app, include_bytes!("icons/colors.gif"));
        let about = foxtk::Icon::from_gif(&app, include_bytes!("icons/information.gif"));
        parent.set_window_icon(&big);
        parent.set_window_mini_icon(&mini);
        parent.on_close(|window| write_geometry(&window.app(), &window));
        let live_colors = Rc::new(RefCell::new(Colors::default()));
        let live_font = Rc::new(RefCell::new((String::new(), 0)));
        let live_settings = Rc::new(RefCell::new((Exponent::Maybe, 10, true)));
        let root = foxtk::VerticalFrame::new(parent)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::None)
            .with_pad(8)
            .with_spacing(1);
        let header = foxtk::HorizontalFrame::new(&root)
            .with_frame(FrameStyle::None)
            .with_pad(0)
            .with_spacing(0);
        let title = foxtk::Button::new(&header, "FOX Calculator")
            .with_icon(&big)
            .with_layout(Layout::FillY);
        title.set_text("FOX Calculator");
        title.with_callback({
            let sender = sender.clone();
            let live_colors = live_colors.clone();
            let live_font = live_font.clone();
            let live_settings = live_settings.clone();
            let big = same_icon(&big);
            let palette = same_icon(&palette);
            let about = same_icon(&about);
            move |button| {
                let colors = *live_colors.borrow();
                let font = live_font.borrow().clone();
                let settings = *live_settings.borrow();
                if let Some((colors, family, size, exponent, precision, beep)) =
                    edit_preferences(&button, colors, font, settings, &big, &palette, &about)
                {
                    let _ = sender.send(Event::Colors(colors));
                    let _ = sender.send(Event::Font(family, size));
                    let _ = sender.send(Event::Exponent(exponent));
                    let _ = sender.send(Event::Precision(precision as i32));
                    let _ = sender.send(Event::Beep(beep));
                }
                false
            }
        });
        let help = foxtk::Button::new(&header, "").with_icon(&question);
        help.set_text("");
        help.with_layout(Layout::FillY).with_callback(|button| {
            show_help(&button);
            false
        });
        let display = foxtk::TextField::new(&header)
            .with_editable(false)
            .with_num_columns(16)
            .with_justify(Justify::Right)
            .with_layout(Layout::Fill);
        let _memory = foxtk::Label::new(&root, "")
            .with_icon(&memory_icon)
            .with_layout(Layout::Right | Layout::FixHeight);
        let units = foxtk::HorizontalFrame::new(&root)
            .with_layout(Layout::FillX)
            .with_frame(FrameStyle::None)
            .with_pad(0)
            .with_spacing(8);
        let base_group = foxtk::HorizontalFrame::new(&units)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::Sunken)
            .with_pad(0)
            .with_spacing(0)
            .with_uniform_width();
        let angle_group = foxtk::HorizontalFrame::new(&units)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::Sunken)
            .with_pad(0)
            .with_spacing(0)
            .with_uniform_width();
        let base_titles = ["Hex", "Dec", "Oct", "Bin"];
        let base_values = [16, 10, 8, 2];
        let bases = std::array::from_fn(|slot| {
            key(
                &base_group,
                base_titles[slot],
                &sender,
                Event::Key(Key::Base(base_values[slot])),
            )
        });
        let angle_titles = ["Deg", "Rad", "Gra"];
        let angle_values = [Angle::Deg, Angle::Rad, Angle::Gra];
        let angles = std::array::from_fn(|slot| {
            key(
                &angle_group,
                angle_titles[slot],
                &sender,
                Event::Key(Key::Angle(angle_values[slot])),
            )
        });
        let keypad = foxtk::HorizontalFrame::new(&root)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::None)
            .with_pad(4)
            .with_spacing(0)
            .with_uniform_width();
        let functions = foxtk::Matrix::new(&keypad, 6)
            .with_pad(8)
            .with_spacing(1)
            .with_uniform_width()
            .with_uniform_height();
        let inverse = key(&functions, "inv", &sender, Event::Key(Key::Inverse));
        let plus_min = key(&functions, "+/-", &sender, Event::Key(Key::PlusMin));
        let recip = key(&functions, "1/x", &sender, Event::Key(Key::Recip));
        let power = key(&functions, "x^y", &sender, Event::Key(Key::Power));
        let sqrt = key(&functions, "sqrt", &sender, Event::Key(Key::Sqrt));
        let log2 = key(&functions, "2log", &sender, Event::Key(Key::Log2));

        let pi = key(&functions, "pi", &sender, Event::Key(Key::Pi));
        let shift_left = key(&functions, "SHL", &sender, Event::Key(Key::Shl));
        let shift_right = key(&functions, "SHR", &sender, Event::Key(Key::Shr));
        let factorial = key(&functions, "x!", &sender, Event::Key(Key::Fac));
        let permut = key(&functions, "nPr", &sender, Event::Key(Key::Per));
        let combin = key(&functions, "nCr", &sender, Event::Key(Key::Com));

        let hyper = key(&functions, "hyp", &sender, Event::Key(Key::Hyper));
        let sin = key(&functions, "sin", &sender, Event::Key(Key::Sin));
        let cos = key(&functions, "cos", &sender, Event::Key(Key::Cos));
        let tan = key(&functions, "tan", &sender, Event::Key(Key::Tan));
        let log = key(&functions, "log", &sender, Event::Key(Key::Log));
        let ln = key(&functions, "ln", &sender, Event::Key(Key::Ln));

        let mut digits: [Option<foxtk::Button>; 16] = std::array::from_fn(|_| None);
        for (offset, title) in ["A", "B", "C", "D", "E", "F"].into_iter().enumerate() {
            digits[10 + offset] = Some(key(
                &functions,
                title,
                &sender,
                Event::Key(Key::Digit((10 + offset) as u32)),
            ));
        }

        let keys = foxtk::Matrix::new(&keypad, 5)
            .with_pad(1)
            .with_spacing(2)
            .with_uniform_width()
            .with_uniform_height();
        let column = [
            (Key::MemRec, "MR"),
            (Key::Digit(7), "7"),
            (Key::Digit(4), "4"),
            (Key::Digit(1), "1"),
            (Key::Digit(0), "0"),
            (Key::MemAdd, "M+"),
            (Key::Digit(8), "8"),
            (Key::Digit(5), "5"),
            (Key::Digit(2), "2"),
            (Key::Point, "."),
            (Key::MemSub, "M-"),
            (Key::Digit(9), "9"),
            (Key::Digit(6), "6"),
            (Key::Digit(3), "3"),
            (Key::Exp, "EXP"),
            (Key::MemClr, "MC"),
            (Key::LPar, "("),
            (Key::Mul, "*"),
            (Key::Add, "+"),
            (Key::Enter, "="),
            (Key::Clear, "C"),
            (Key::RPar, ")"),
            (Key::Div, "/"),
            (Key::Sub, "-"),
            (Key::Mod, "mod"),
            (Key::ClearAll, "AC"),
            (Key::And, "AND"),
            (Key::Or, "OR"),
            (Key::Xor, "XOR"),
            (Key::Not, "NOT"),
        ];
        let mut operators: [Option<foxtk::Button>; 14] = std::array::from_fn(|_| None);
        let mut memory_keys: [Option<foxtk::Button>; 4] = std::array::from_fn(|_| None);
        let mut clear = None;
        let mut clear_all = None;
        for (key_id, title) in column {
            let button = key(&keys, title, &sender, Event::Key(key_id));
            match key_id {
                Key::Digit(digit) => digits[digit as usize] = Some(button),
                Key::Point => operators[0] = Some(button),
                Key::Exp => operators[1] = Some(button),
                Key::LPar => operators[2] = Some(button),
                Key::Mul => operators[3] = Some(button),
                Key::Add => operators[4] = Some(button),
                Key::Enter => operators[5] = Some(button),
                Key::RPar => operators[6] = Some(button),
                Key::Div => operators[7] = Some(button),
                Key::Sub => operators[8] = Some(button),
                Key::Mod => operators[9] = Some(button),
                Key::And => operators[10] = Some(button),
                Key::Or => operators[11] = Some(button),
                Key::Xor => operators[12] = Some(button),
                Key::Not => operators[13] = Some(button),
                Key::MemRec => memory_keys[0] = Some(button),
                Key::MemAdd => memory_keys[1] = Some(button),
                Key::MemSub => memory_keys[2] = Some(button),
                Key::MemClr => memory_keys[3] = Some(button),
                Key::Clear => clear = Some(button),
                Key::ClearAll => clear_all = Some(button),
                _ => {}
            }
        }
        let digits = digits.map(|button| button.expect("calculator digit"));
        let operators = operators.map(|button| button.expect("calculator operator"));
        let memory_keys = memory_keys.map(|button| button.expect("calculator memory key"));
        let clear = clear.expect("calculator clear");
        let clear_all = clear_all.expect("calculator clear all");
        let point = same_button(&operators[0]);
        let exp = same_button(&operators[1]);
        let modulo = same_button(&operators[9]);
        let _ = sender.send(Event::Saved(Saved::read(&parent.app())));
        Self {
            display,
            bases,
            angles,
            inverse,
            hyper,
            recip,
            power,
            sqrt,
            log2,
            pi,
            shift_right,
            factorial,
            permut,
            combin,
            sin,
            cos,
            tan,
            log,
            ln,
            point,
            exp,
            modulo,
            digits,
            plus_min,
            shift_left,
            operators,
            memory_keys,
            clear,
            clear_all,
            live_colors,
            live_font,
            live_settings,
            updates: Cell::new(0),
            placed: Cell::new(false),
        }
    }
}

fn show_help(owner: &impl WindowExt) {
    let dialog = foxtk::DialogBox::new(owner, "Calculator Help");
    let body = foxtk::VerticalFrame::new(&dialog)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None)
        .with_pad(6)
        .with_spacing(4);
    let text_frame = foxtk::HorizontalFrame::new(&body)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::Sunken)
        .with_pad(0);
    let text = foxtk::Text::new(&text_frame)
        .with_editable(false)
        .with_layout(Layout::Fill);
    text.set_text(HELP);
    let close = foxtk::HorizontalFrame::new(&body)
        .with_layout(Layout::FillX)
        .with_frame(FrameStyle::None)
        .with_pad(0);
    foxtk::Button::new(&close, "Close")
        .with_layout(Layout::Right)
        .with_callback(|button| {
            button.accept_dialog();
            false
        });
    let (x, y, _, _) = owner.shell_geometry();
    dialog.position(x + 80, y + 80, 680, 520);
    dialog.execute_placed();
}

const HELP: &str = "\
The FOX Calculator

The keypad follows the FOX desktop calculator. Operators honor precedence, \
so 2+3*5 is 17. Parentheses change that order.

Entering numbers

Digits build the current entry. +/- changes its sign. The point key and EXP \
start a fraction or an exponent. C clears the entry. AC clears the stack.

Functions

inv and hyp change the keys above them: sin becomes asin or sinh, log becomes \
10^x, and sqrt becomes x^2. = evaluates the stack.

Bases and angles

Hex, Dec, Oct, and Bin reinterpret the display. Deg, Rad, and Gra select the \
angle unit for sin, cos, and tan.

Memory

MR recalls the saved value. M+ and M- add or subtract the display. MC clears \
the memory. The value is kept in the registry.

Preferences

The calculator icon opens preferences. Choose the display font, exponent \
format, precision, and whether errors beep on the Calculator page. Double-click \
a color well to edit a button group or the display. Position, size, colors, \
font, and memory are stored in the FOX registry and restored on the next start.
";

fn write_geometry(app: &foxtk::App, window: &impl WindowExt) {
    let (x, y, width, height) = window.shell_geometry();
    if width <= 0 || height <= 0 {
        return;
    }
    app.write_int("SETTINGS", "x", x);
    app.write_int("SETTINGS", "y", y);
    app.write_int("SETTINGS", "w", width);
    app.write_int("SETTINGS", "h", height);
}

fn same_button(button: &foxtk::Button) -> foxtk::Button {
    unsafe { foxtk::Button::from_raw(button.as_raw()) }
}

fn same_check(button: &foxtk::CheckButton) -> foxtk::CheckButton {
    unsafe { foxtk::CheckButton::from_raw(button.as_raw()) }
}

fn same_icon(icon: &foxtk::Icon) -> foxtk::Icon {
    unsafe { foxtk::Icon::from_raw(icon.as_raw()) }
}

fn same_switcher(switcher: &foxtk::Switcher) -> foxtk::Switcher {
    unsafe { foxtk::Switcher::from_raw(switcher.as_raw()) }
}

fn paint(button: &foxtk::Button, bits: u32) {
    let color = Color::from_bits(bits);
    button.set_back_color(color);
    button.set_hilite_color(color.hilite());
    button.set_shadow_color(color.shadow());
}

fn paint_group(button: &foxtk::Button, bits: u32) {
    let color = Color::from_bits(bits);
    let raised = |channel: u8| channel + ((255 - channel) * 3) / 8;
    button.set_back_color(color);
    button.set_hilite_color(Color::from_rgb(
        raised(color.red()),
        raised(color.green()),
        raised(color.blue()),
    ));
    button.set_shadow_color(color.shadow());
}

fn angle_from_registry(value: i32) -> Angle {
    match value {
        0 => Angle::Deg,
        2 => Angle::Gra,
        _ => Angle::Rad,
    }
}

fn exponent_from_registry(value: i32) -> Exponent {
    match value {
        1 => Exponent::Always,
        0 => Exponent::Never,
        _ => Exponent::Maybe,
    }
}

fn exponent_to_registry(exponent: Exponent) -> i32 {
    match exponent {
        Exponent::Always => 1,
        Exponent::Never => 0,
        Exponent::Maybe => 2,
    }
}

fn edit_preferences(
    owner: &impl WindowExt,
    colors: Colors,
    font: (String, i32),
    initial: (Exponent, usize, bool),
    calculator_icon: &foxtk::Icon,
    palette_icon: &foxtk::Icon,
    about_icon: &foxtk::Icon,
) -> Option<(Colors, String, i32, Exponent, usize, bool)> {
    let dialog = foxtk::DialogBox::new(owner, "Calculator Preferences");
    let body = foxtk::VerticalFrame::new(&dialog)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None)
        .with_pad(10)
        .with_spacing(4);
    let pages = foxtk::HorizontalFrame::new(&body)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None)
        .with_pad(0)
        .with_spacing(4);
    let side = foxtk::VerticalFrame::new(&pages)
        .with_layout(Layout::FillY)
        .with_frame(FrameStyle::Sunken)
        .with_pad(0)
        .with_spacing(0)
        .with_uniform_width()
        .with_uniform_height();
    let switcher = foxtk::Switcher::new(&pages);

    let settings_page = foxtk::VerticalFrame::new(&switcher)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None);
    foxtk::Label::new(&settings_page, "Calculator settings");
    foxtk::HorizontalSeparator::new(&settings_page);
    let controls = foxtk::Matrix::new(&settings_page, 2).with_spacing(4);
    foxtk::Label::new(&controls, "Display font:");
    let font_choice = Rc::new(RefCell::new(font));
    let chosen = font_choice.clone();
    foxtk::Button::new(&controls, "Set...").with_callback(move |button| {
        let dialog = foxtk::FontDialog::new(&button, "Change Display Font");
        let (family, size) = chosen.borrow().clone();
        if !family.is_empty() && size > 0 {
            dialog.set_font_selection(&family, size);
        }
        if dialog.execute() != 0 {
            *chosen.borrow_mut() = dialog.font_selection();
        }
        false
    });
    foxtk::Label::new(&controls, "Always show exponent:");
    let exponent = Rc::new(RefCell::new(initial.0));
    let always = foxtk::CheckButton::new(&controls, "").with_check(initial.0 == Exponent::Always);
    let never = foxtk::CheckButton::new(&controls, "").with_check(initial.0 == Exponent::Never);
    let never_for_always = same_check(&never);
    let always_for_never = same_check(&always);
    let exponent_for_always = exponent.clone();
    always.with_callback(move |button| {
        if button.check() {
            never_for_always.set_check(false);
            *exponent_for_always.borrow_mut() = Exponent::Always;
        } else {
            *exponent_for_always.borrow_mut() = Exponent::Maybe;
        }
        false
    });
    foxtk::Label::new(&controls, "Never show exponent:");
    let exponent_for_never = exponent.clone();
    never.with_callback(move |button| {
        if button.check() {
            always_for_never.set_check(false);
            *exponent_for_never.borrow_mut() = Exponent::Never;
        } else {
            *exponent_for_never.borrow_mut() = Exponent::Maybe;
        }
        false
    });
    foxtk::Label::new(&controls, "Precision:");
    let precision = Rc::new(Cell::new(initial.1));
    let spinner = foxtk::Spinner::new(&controls).with_range(1, 30);
    spinner.set_value(initial.1 as i32);
    let precision_for_spinner = precision.clone();
    spinner.with_callback(move |spinner| {
        precision_for_spinner.set(spinner.value().clamp(1, 30) as usize);
        false
    });
    foxtk::Label::new(&controls, "Beep on error:");
    let beep = Rc::new(Cell::new(initial.2));
    foxtk::CheckButton::new(&controls, "")
        .with_check(initial.2)
        .with_callback({
            let beep = beep.clone();
            move |button| {
                beep.set(button.check());
                false
            }
        });

    let colors_page = foxtk::VerticalFrame::new(&switcher)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None);
    foxtk::Label::new(&colors_page, "Color settings");
    foxtk::HorizontalSeparator::new(&colors_page);
    let color_columns = foxtk::HorizontalFrame::new(&colors_page)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None)
        .with_pad(0)
        .with_spacing(8);
    let color_values = [
        ("Digits:", colors.digit),
        ("Hex digits:", colors.hex),
        ("Operators:", colors.operator),
        ("Functions:", colors.function),
        ("Memory:", colors.memory),
        ("Inverse:", colors.inverse),
        ("Hyperbolic:", colors.hyper),
        ("Clear:", colors.clear),
        ("Clear all:", colors.clear_all),
        ("Display:", colors.display),
        ("Display number:", colors.number),
        ("Number base:", colors.base),
        ("Angle mode:", colors.angle),
    ];
    let mut wells = Vec::with_capacity(color_values.len());
    for column_values in color_values.chunks(5) {
        let column = foxtk::VerticalFrame::new(&color_columns)
            .with_layout(Layout::FillY)
            .with_frame(FrameStyle::None)
            .with_pad(0)
            .with_spacing(2);
        for (title, bits) in column_values {
            wells.push(color_well(&column, title, *bits));
        }
    }

    let about_page = foxtk::VerticalFrame::new(&switcher)
        .with_layout(Layout::Fill)
        .with_frame(FrameStyle::None);
    foxtk::Label::new(&about_page, "About FOX Calculator");
    foxtk::HorizontalSeparator::new(&about_page);
    let about_row = foxtk::HorizontalFrame::new(&about_page)
        .with_frame(FrameStyle::None)
        .with_pad(0)
        .with_spacing(8);
    foxtk::Label::new(&about_row, "").with_icon(calculator_icon);
    foxtk::Label::new(
        &about_row,
        "A programmer's desktop calculator.\nFOX Toolkit 1.6.",
    );

    let calculator_page = same_switcher(&switcher);
    let color_page = same_switcher(&switcher);
    let info_page = same_switcher(&switcher);
    foxtk::Button::new(&side, "Calculator")
        .with_icon(calculator_icon)
        .with_callback(move |_| {
            calculator_page.set_current(0);
            false
        });
    foxtk::Button::new(&side, "Colors")
        .with_icon(palette_icon)
        .with_callback(move |_| {
            color_page.set_current(1);
            false
        });
    foxtk::Button::new(&side, "About")
        .with_icon(about_icon)
        .with_callback(move |_| {
            info_page.set_current(2);
            false
        });

    foxtk::HorizontalSeparator::new(&body);
    let close_row = foxtk::HorizontalFrame::new(&body)
        .with_layout(Layout::FillX)
        .with_frame(FrameStyle::None)
        .with_pad(0);
    foxtk::Button::new(&close_row, "Close")
        .with_layout(Layout::Right)
        .with_callback(|button| {
            button.accept_dialog();
            false
        });

    if !dialog.execute() {
        return None;
    }
    let mut colors = colors;
    let values: Vec<_> = wells.iter().map(|well| well.rgba().bits()).collect();
    colors.digit = values[0];
    colors.hex = values[1];
    colors.operator = values[2];
    colors.function = values[3];
    colors.memory = values[4];
    colors.inverse = values[5];
    colors.hyper = values[6];
    colors.clear = values[7];
    colors.clear_all = values[8];
    colors.display = values[9];
    colors.number = values[10];
    colors.base = values[11];
    colors.angle = values[12];
    let (family, size) = font_choice.borrow().clone();
    Some((
        colors,
        family,
        size,
        *exponent.borrow(),
        precision.get(),
        beep.get(),
    ))
}

fn color_well(parent: &impl CompositeExt, title: &str, bits: u32) -> foxtk::ColorWell {
    let row = foxtk::HorizontalFrame::new(parent)
        .with_layout(Layout::FillX)
        .with_frame(FrameStyle::None)
        .with_pad(0)
        .with_spacing(4);
    foxtk::Label::new(&row, title);
    let well = foxtk::ColorWell::new(&row);
    well.set_rgba(Color::from_bits(bits));
    well.set_help_text("Double-click to change this color");
    well
}

fn key(
    parent: &impl CompositeExt,
    title: &str,
    sender: &Sender<Event>,
    event: Event,
) -> foxtk::Button {
    foxtk::Button::new(parent, title)
        .with_layout(Layout::Fill)
        .with_callback({
            let sender = sender.clone();
            move |_| {
                let _ = sender.send(event.clone());
                false
            }
        })
}

fn label(button: &foxtk::Button, text: &str, enabled: bool) {
    if button.text() != text {
        button.set_text(text);
    }
    button.set_enable(enabled);
}

fn engage(button: &foxtk::Button, down: bool) {
    button.set_state(if down {
        ButtonState::Engaged
    } else {
        ButtonState::Up
    });
}

fn trig_label(name: &str, inv: bool, hyp: bool) -> String {
    let mut label = String::new();
    if inv {
        label.push('a');
    }
    label.push_str(name);
    if hyp {
        label.push('h');
    }
    label
}

fn main() {
    Calculator::run("Calculator", "", "FOX Calculator", 0, 0);
}

#[cfg(test)]
mod tests {
    use super::{
        Angle, Exponent, Key, Model, angle_from_registry, exponent_from_registry,
        exponent_to_registry,
    };

    fn run(keys: &[Key]) -> Model {
        let mut model = Model::default();
        for key in keys {
            model.press(*key);
        }
        model
    }

    #[test]
    fn addition_and_multiplication_honor_precedence() {
        let model = run(&[
            Key::Digit(2),
            Key::Add,
            Key::Digit(3),
            Key::Mul,
            Key::Digit(4),
            Key::Enter,
        ]);
        assert_eq!(model.getnum(), 14.0);
    }

    #[test]
    fn parentheses_group_before_multiplication() {
        let model = run(&[
            Key::LPar,
            Key::Digit(2),
            Key::Add,
            Key::Digit(3),
            Key::RPar,
            Key::Mul,
            Key::Digit(4),
            Key::Enter,
        ]);
        assert_eq!(model.getnum(), 20.0);
    }

    #[test]
    fn inverse_square_root_is_square() {
        let model = run(&[Key::Digit(9), Key::Inverse, Key::Sqrt]);
        assert_eq!(model.getnum(), 81.0);
    }

    #[test]
    fn factorial_of_eight() {
        let model = run(&[Key::Digit(8), Key::Fac]);
        assert_eq!(model.getnum(), 40_320.0);
    }

    #[test]
    fn hex_digits_and_base_change() {
        let mut model = run(&[Key::Base(16), Key::Digit(15), Key::Digit(15)]);
        assert_eq!(model.display, "FF");
        assert_eq!(model.getnum(), 255.0);
        model.press(Key::Base(10));
        assert_eq!(model.getnum(), 255.0);
        assert!(model.display.starts_with("255"));
    }

    #[test]
    fn sine_of_zero_radians_is_zero() {
        let model = run(&[Key::Angle(Angle::Rad), Key::Digit(0), Key::Sin]);
        assert_eq!(model.getnum(), 0.0);
    }

    #[test]
    fn registry_exponent_values_match_fox() {
        assert_eq!(exponent_from_registry(1), Exponent::Always);
        assert_eq!(exponent_from_registry(0), Exponent::Never);
        assert_eq!(exponent_from_registry(2), Exponent::Maybe);
        assert_eq!(exponent_to_registry(Exponent::Always), 1);
        assert_eq!(exponent_to_registry(Exponent::Never), 0);
        assert_eq!(exponent_to_registry(Exponent::Maybe), 2);
        assert_eq!(angle_from_registry(0), Angle::Deg);
        assert_eq!(angle_from_registry(1), Angle::Rad);
        assert_eq!(angle_from_registry(2), Angle::Gra);
    }

    #[test]
    fn memory_adds_and_recalls() {
        let model = run(&[
            Key::Digit(4),
            Key::MemAdd,
            Key::Clear,
            Key::Digit(1),
            Key::MemAdd,
            Key::MemRec,
        ]);
        assert_eq!(model.getnum(), 5.0);
    }
}
