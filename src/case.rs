use std::fmt;

const SPECIAL: [(char, &str); 29] = [
    ('Æ', "Ae"),
    ('Ð', "D"),
    ('Ø', "O"),
    ('Þ', "Th"),
    ('ß', "ss"),
    ('æ', "ae"),
    ('ð', "d"),
    ('ø', "o"),
    ('þ', "th"),
    ('Đ', "D"),
    ('đ', "d"),
    ('Ħ', "H"),
    ('ħ', "h"),
    ('ı', "i"),
    ('Ĳ', "IJ"),
    ('ĳ', "ij"),
    ('ĸ', "k"),
    ('Ŀ', "L"),
    ('ŀ', "l"),
    ('Ł', "L"),
    ('ł', "l"),
    ('ŉ', "'n"),
    ('Ŋ', "N"),
    ('ŋ', "n"),
    ('Œ', "Oe"),
    ('œ', "oe"),
    ('Ŧ', "T"),
    ('ŧ', "t"),
    ('ſ', "s"),
];

const DEBURR: &str = "\u{c0}A\u{c1}A\u{c2}A\u{c3}A\u{c4}A\u{c5}A\u{c7}C\u{c8}E\u{c9}E\u{ca}E\u{cb}E\u{cc}I\
\u{cd}I\u{ce}I\u{cf}I\u{d1}N\u{d2}O\u{d3}O\u{d4}O\u{d5}O\u{d6}O\u{d9}U\u{da}U\u{db}U\
\u{dc}U\u{dd}Y\u{e0}a\u{e1}a\u{e2}a\u{e3}a\u{e4}a\u{e5}a\u{e7}c\u{e8}e\u{e9}e\u{ea}e\
\u{eb}e\u{ec}i\u{ed}i\u{ee}i\u{ef}i\u{f1}n\u{f2}o\u{f3}o\u{f4}o\u{f5}o\u{f6}o\u{f9}u\
\u{fa}u\u{fb}u\u{fc}u\u{fd}y\u{ff}y\u{100}A\u{101}a\u{102}A\u{103}a\u{104}A\u{105}a\
\u{106}C\u{107}c\u{108}C\u{109}c\u{10a}C\u{10b}c\u{10c}C\u{10d}c\u{10e}D\u{10f}d\u{112}E\
\u{113}e\u{114}E\u{115}e\u{116}E\u{117}e\u{118}E\u{119}e\u{11a}E\u{11b}e\u{11c}G\u{11d}g\
\u{11e}G\u{11f}g\u{120}G\u{121}g\u{122}G\u{123}g\u{124}H\u{125}h\u{128}I\u{129}i\u{12a}I\
\u{12b}i\u{12c}I\u{12d}i\u{12e}I\u{12f}i\u{130}I\u{134}J\u{135}j\u{136}K\u{137}k\u{139}L\
\u{13a}l\u{13b}L\u{13c}l\u{13d}L\u{13e}l\u{143}N\u{144}n\u{145}N\u{146}n\u{147}N\u{148}n\
\u{14c}O\u{14d}o\u{14e}O\u{14f}o\u{150}O\u{151}o\u{154}R\u{155}r\u{156}R\u{157}r\u{158}R\
\u{159}r\u{15a}S\u{15b}s\u{15c}S\u{15d}s\u{15e}S\u{15f}s\u{160}S\u{161}s\u{162}T\u{163}t\
\u{164}T\u{165}t\u{168}U\u{169}u\u{16a}U\u{16b}u\u{16c}U\u{16d}u\u{16e}U\u{16f}u\u{170}U\
\u{171}u\u{172}U\u{173}u\u{174}W\u{175}w\u{176}Y\u{177}y\u{178}Y\u{179}Z\u{17a}z\u{17b}Z\
\u{17c}z\u{17d}Z\u{17e}z\u{1a0}O\u{1a1}o\u{1af}U\u{1b0}u\u{1cd}A\u{1ce}a\u{1cf}I\u{1d0}i\
\u{1d1}O\u{1d2}o\u{1d3}U\u{1d4}u\u{1d5}U\u{1d6}u\u{1d7}U\u{1d8}u\u{1d9}U\u{1da}u\u{1db}U\
\u{1dc}u\u{1de}A\u{1df}a\u{1e0}A\u{1e1}a\u{1e6}G\u{1e7}g\u{1e8}K\u{1e9}k\u{1ea}O\u{1eb}o\
\u{1ec}O\u{1ed}o\u{1f0}j\u{1f4}G\u{1f5}g\u{1f8}N\u{1f9}n\u{1fa}A\u{1fb}a\u{200}A\u{201}a\
\u{202}A\u{203}a\u{204}E\u{205}e\u{206}E\u{207}e\u{208}I\u{209}i\u{20a}I\u{20b}i\u{20c}O\
\u{20d}o\u{20e}O\u{20f}o\u{210}R\u{211}r\u{212}R\u{213}r\u{214}U\u{215}u\u{216}U\u{217}u\
\u{218}S\u{219}s\u{21a}T\u{21b}t\u{21e}H\u{21f}h\u{226}A\u{227}a\u{228}E\u{229}e\u{22a}O\
\u{22b}o\u{22c}O\u{22d}o\u{22e}O\u{22f}o\u{230}O\u{231}o\u{232}Y\u{233}y\u{1e00}A\u{1e01}a\
\u{1e02}B\u{1e03}b\u{1e04}B\u{1e05}b\u{1e06}B\u{1e07}b\u{1e08}C\u{1e09}c\u{1e0a}D\u{1e0b}d\
\u{1e0c}D\u{1e0d}d\u{1e0e}D\u{1e0f}d\u{1e10}D\u{1e11}d\u{1e12}D\u{1e13}d\u{1e14}E\u{1e15}e\
\u{1e16}E\u{1e17}e\u{1e18}E\u{1e19}e\u{1e1a}E\u{1e1b}e\u{1e1c}E\u{1e1d}e\u{1e1e}F\u{1e1f}f\
\u{1e20}G\u{1e21}g\u{1e22}H\u{1e23}h\u{1e24}H\u{1e25}h\u{1e26}H\u{1e27}h\u{1e28}H\u{1e29}h\
\u{1e2a}H\u{1e2b}h\u{1e2c}I\u{1e2d}i\u{1e2e}I\u{1e2f}i\u{1e30}K\u{1e31}k\u{1e32}K\u{1e33}k\
\u{1e34}K\u{1e35}k\u{1e36}L\u{1e37}l\u{1e38}L\u{1e39}l\u{1e3a}L\u{1e3b}l\u{1e3c}L\u{1e3d}l\
\u{1e3e}M\u{1e3f}m\u{1e40}M\u{1e41}m\u{1e42}M\u{1e43}m\u{1e44}N\u{1e45}n\u{1e46}N\u{1e47}n\
\u{1e48}N\u{1e49}n\u{1e4a}N\u{1e4b}n\u{1e4c}O\u{1e4d}o\u{1e4e}O\u{1e4f}o\u{1e50}O\u{1e51}o\
\u{1e52}O\u{1e53}o\u{1e54}P\u{1e55}p\u{1e56}P\u{1e57}p\u{1e58}R\u{1e59}r\u{1e5a}R\u{1e5b}r\
\u{1e5c}R\u{1e5d}r\u{1e5e}R\u{1e5f}r\u{1e60}S\u{1e61}s\u{1e62}S\u{1e63}s\u{1e64}S\u{1e65}s\
\u{1e66}S\u{1e67}s\u{1e68}S\u{1e69}s\u{1e6a}T\u{1e6b}t\u{1e6c}T\u{1e6d}t\u{1e6e}T\u{1e6f}t\
\u{1e70}T\u{1e71}t\u{1e72}U\u{1e73}u\u{1e74}U\u{1e75}u\u{1e76}U\u{1e77}u\u{1e78}U\u{1e79}u\
\u{1e7a}U\u{1e7b}u\u{1e7c}V\u{1e7d}v\u{1e7e}V\u{1e7f}v\u{1e80}W\u{1e81}w\u{1e82}W\u{1e83}w\
\u{1e84}W\u{1e85}w\u{1e86}W\u{1e87}w\u{1e88}W\u{1e89}w\u{1e8a}X\u{1e8b}x\u{1e8c}X\u{1e8d}x\
\u{1e8e}Y\u{1e8f}y\u{1e90}Z\u{1e91}z\u{1e92}Z\u{1e93}z\u{1e94}Z\u{1e95}z\u{1e96}h\u{1e97}t\
\u{1e98}w\u{1e99}y\u{1ea0}A\u{1ea1}a\u{1ea2}A\u{1ea3}a\u{1ea4}A\u{1ea5}a\u{1ea6}A\u{1ea7}a\
\u{1ea8}A\u{1ea9}a\u{1eaa}A\u{1eab}a\u{1eac}A\u{1ead}a\u{1eae}A\u{1eaf}a\u{1eb0}A\u{1eb1}a\
\u{1eb2}A\u{1eb3}a\u{1eb4}A\u{1eb5}a\u{1eb6}A\u{1eb7}a\u{1eb8}E\u{1eb9}e\u{1eba}E\u{1ebb}e\
\u{1ebc}E\u{1ebd}e\u{1ebe}E\u{1ebf}e\u{1ec0}E\u{1ec1}e\u{1ec2}E\u{1ec3}e\u{1ec4}E\u{1ec5}e\
\u{1ec6}E\u{1ec7}e\u{1ec8}I\u{1ec9}i\u{1eca}I\u{1ecb}i\u{1ecc}O\u{1ecd}o\u{1ece}O\u{1ecf}o\
\u{1ed0}O\u{1ed1}o\u{1ed2}O\u{1ed3}o\u{1ed4}O\u{1ed5}o\u{1ed6}O\u{1ed7}o\u{1ed8}O\u{1ed9}o\
\u{1eda}O\u{1edb}o\u{1edc}O\u{1edd}o\u{1ede}O\u{1edf}o\u{1ee0}O\u{1ee1}o\u{1ee2}O\u{1ee3}o\
\u{1ee4}U\u{1ee5}u\u{1ee6}U\u{1ee7}u\u{1ee8}U\u{1ee9}u\u{1eea}U\u{1eeb}u\u{1eec}U\u{1eed}u\
\u{1eee}U\u{1eef}u\u{1ef0}U\u{1ef1}u\u{1ef2}Y\u{1ef3}y\u{1ef4}Y\u{1ef5}y\u{1ef6}Y\u{1ef7}y\
\u{1ef8}Y\u{1ef9}y";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// Identifier casing styles.
pub enum Case {
    /// camelCase.
    Camel,
    /// kebab-case.
    Kebab,
    /// snake_case.
    Snake,
    /// PascalCase.
    Pascal,
    /// Start case (Every Word Capitalized).
    Start,
    /// UPPERCASE.
    Upper,
    /// Sentence case.
    Sentence,
    /// lowercase.
    Lower,
}

impl Case {
    /// The case by its commitlint name.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "camel-case" => Some(Self::Camel),
            "kebab-case" => Some(Self::Kebab),
            "snake-case" => Some(Self::Snake),
            "pascal-case" => Some(Self::Pascal),
            "start-case" => Some(Self::Start),
            "upper-case" | "uppercase" => Some(Self::Upper),
            "sentence-case" | "sentencecase" => Some(Self::Sentence),
            "lower-case" | "lowercase" | "lowerCase" => Some(Self::Lower),
            _ => None,
        }
    }
}

impl fmt::Display for Case {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Camel => "camel-case",
            Self::Kebab => "kebab-case",
            Self::Snake => "snake-case",
            Self::Pascal => "pascal-case",
            Self::Start => "start-case",
            Self::Upper => "upper-case",
            Self::Sentence => "sentence-case",
            Self::Lower => "lower-case",
        })
    }
}

/// Converts text into the case.
pub fn to_case(input: &str, case: Case) -> String {
    match case {
        Case::Camel => camel_case(&normalize_for_case(input)),
        Case::Kebab => join_words(&normalize_for_case(input), "-"),
        Case::Snake => join_words(&normalize_for_case(input), "_"),
        Case::Pascal => upper_first(&camel_case(&normalize_for_case(input))),
        Case::Start => start_case(&normalize_for_case(input)),
        Case::Upper => input.to_uppercase(),
        Case::Sentence => upper_first(input),
        Case::Lower => input.to_lowercase(),
    }
}

fn normalize_for_case(input: &str) -> String {
    deburr(input).replace(['\'', '\u{2019}'], "")
}

fn deburr(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if ('\u{300}'..='\u{36f}').contains(&c) || ('\u{fe20}'..='\u{fe23}').contains(&c) {
            continue;
        }
        if let Some((_, replacement)) = SPECIAL.iter().find(|(key, _)| *key == c) {
            out.push_str(replacement);
        } else if let Some(base) = deburr_base(c) {
            out.push(base);
        } else {
            out.push(c);
        }
    }
    out
}

fn deburr_base(c: char) -> Option<char> {
    if c.is_ascii() || !('\u{c0}'..='\u{1eff}').contains(&c) {
        return None;
    }
    let mut pairs = DEBURR.chars();
    while let (Some(key), Some(value)) = (pairs.next(), pairs.next()) {
        if key == c {
            return Some(value);
        }
    }
    None
}

fn words(input: &str) -> Vec<&str> {
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&(start, c)) = chars.get(i) {
        let next = chars.get(i + 1).map(|(_, n)| *n);
        if c.is_lowercase() || (c.is_uppercase() && next.is_some_and(char::is_lowercase)) {
            if c.is_uppercase() {
                i += 1;
            }
            while chars.get(i).is_some_and(|(_, n)| n.is_lowercase()) {
                i += 1;
            }
        } else if c.is_ascii_digit() {
            while chars.get(i).is_some_and(|(_, n)| n.is_ascii_digit()) {
                i += 1;
            }
        } else if c.is_uppercase() {
            while chars.get(i).is_some_and(|(_, n)| n.is_uppercase()) {
                i += 1;
            }
            if chars.get(i).is_some_and(|(_, n)| n.is_lowercase()) {
                i -= 1;
            }
        } else if c.is_alphabetic() {
            while chars.get(i).is_some_and(|(_, n)| n.is_alphabetic()) {
                i += 1;
            }
        } else {
            i += 1;
            continue;
        }
        let end = chars.get(i).map_or(input.len(), |(offset, _)| *offset);
        out.push(&input[start..end]);
    }
    out
}

fn camel_case(input: &str) -> String {
    let mut result = String::new();
    for (index, word) in words(input).into_iter().enumerate() {
        if index == 0 {
            result.push_str(&word.to_lowercase());
        } else {
            result.push_str(&capitalize(word));
        }
    }
    result
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(&chars.as_str().to_lowercase());
            out
        }
        None => String::new(),
    }
}

fn join_words(input: &str, separator: &str) -> String {
    words(input)
        .iter()
        .map(|word| word.to_lowercase())
        .collect::<Vec<String>>()
        .join(separator)
}

fn start_case(input: &str) -> String {
    let mut result = String::new();
    for word in words(input.trim()) {
        if !result.is_empty() {
            result.push(' ');
        }
        if word == word.to_uppercase() {
            result.push_str(word);
        } else {
            result.push_str(&upper_first(&word.to_lowercase()));
        }
    }
    result
}

fn upper_first(input: &str) -> String {
    let mut chars = input.chars();
    match chars.next() {
        Some(first) => {
            let mut out: String = first.to_uppercase().collect();
            out.push_str(chars.as_str());
            out
        }
        None => String::new(),
    }
}
