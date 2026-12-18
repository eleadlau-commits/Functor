mod print;
mod read;
mod tree;

pub use print::{print, print_unit};
pub use read::{read, Diag, Level, Options, Read};
pub use tree::{args, cells, plain, plain_unit, Base, Op, Row, Span, Unit};

pub const SIGNS: &str = "+-=<>/^_|!*':,;~&@#$%`\\[]{}";

pub const VALUE_WORDS: &[&str] = &[
    "top", "bottom", "center", "around", "sup", "sub", "presup", "presub", "over", "under", "left",
    "right", "next", "mid", "cell", "fit", "up", "italic", "bold", "frak", "script", "cal", "bb",
    "sans", "mono", "scale", "wide", "tall", "flip", "turn", "slant", "bend", "taper", "weight",
    "move", "x", "y", "func", "large", "side", "rel", "bin", "ord", "punct", "auto",
];

pub fn is_value_word(w: &str) -> bool {
    VALUE_WORDS.contains(&w)
}
