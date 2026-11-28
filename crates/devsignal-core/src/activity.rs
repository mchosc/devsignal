use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Language {
    C,
    Cpp,
    Css,
    Go,
    Html,
    Java,
    JavaScript,
    Kotlin,
    Php,
    Python,
    Ruby,
    Rust,
    Shell,
    Sql,
    Swift,
    TypeScript,
    Vue,
    Unclassified,
}

impl Language {
    pub fn label(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cpp => "C++",
            Self::Css => "CSS",
            Self::Go => "Go",
            Self::Html => "HTML",
            Self::Java => "Java",
            Self::JavaScript => "JavaScript",
            Self::Kotlin => "Kotlin",
            Self::Php => "PHP",
            Self::Python => "Python",
            Self::Ruby => "Ruby",
            Self::Rust => "Rust",
            Self::Shell => "Shell",
            Self::Sql => "SQL",
            Self::Swift => "Swift",
            Self::TypeScript => "TypeScript",
            Self::Vue => "Vue",
            Self::Unclassified => "Unclassified",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Share {
    pub language: Language,
    pub percent: u8,
}
#[derive(Debug)]
pub struct Overflow;
pub type Totals = BTreeMap<Language, u128>;

pub struct LineCounts {
    languages: Totals,
    unclassified: Option<BTreeMap<UnclassifiedKind, u128>>,
}

impl LineCounts {
    pub fn new(explain_unclassified: bool) -> Self {
        Self {
            languages: Totals::new(),
            unclassified: explain_unclassified.then(BTreeMap::new),
        }
    }

    pub fn record(&mut self, path: &[u8], count: u64) -> Result<(), Overflow> {
        let language = classify(path);
        let total = self.languages.entry(language).or_default();
        *total = total.checked_add(u128::from(count)).ok_or(Overflow)?;
        if language == Language::Unclassified
            && let Some(buckets) = &mut self.unclassified
        {
            let subtotal = buckets
                .entry(UnclassifiedKind::from_path(path))
                .or_default();
            *subtotal = subtotal.checked_add(u128::from(count)).ok_or(Overflow)?;
        }
        Ok(())
    }

    pub fn language_percentages(&self) -> Result<Vec<Share>, Overflow> {
        percentages(&self.languages)
    }

    pub fn chart_summary(
        &self,
    ) -> Result<Option<crate::activity_summary::ActivitySummary>, Overflow> {
        crate::activity_summary::ActivitySummary::from_counts(&self.languages)
    }

    pub fn unclassified_percentages(&self) -> Result<Option<Vec<(&'static str, u8)>>, Overflow> {
        self.unclassified
            .as_ref()
            .map(|counts| {
                Ok(allocate(counts, UnclassifiedKind::label)?
                    .into_iter()
                    .map(|(kind, percent)| (kind.label(), percent))
                    .collect())
            })
            .transpose()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum UnclassifiedKind {
    Documentation,
    ConfigData,
    NoExtension,
    OtherExtension,
}

impl UnclassifiedKind {
    fn label(self) -> &'static str {
        match self {
            Self::Documentation => "Documentation / text",
            Self::ConfigData => "Config / data",
            Self::NoExtension => "No extension",
            Self::OtherExtension => "Other extensions",
        }
    }

    fn from_path(path: &[u8]) -> Self {
        let Some((_, ext)) = suffix(path).filter(|(dot, ext)| *dot > 0 && !ext.is_empty()) else {
            return Self::NoExtension;
        };
        match ext.to_ascii_lowercase().as_slice() {
            b"md" | b"markdown" | b"mdx" | b"rst" | b"adoc" | b"txt" => Self::Documentation,
            b"json" | b"jsonc" | b"jsonl" | b"ndjson" | b"yaml" | b"yml" | b"toml" | b"xml"
            | b"ini" | b"conf" | b"cfg" | b"properties" | b"csv" | b"tsv" => Self::ConfigData,
            _ => Self::OtherExtension,
        }
    }
}

pub fn percentages(totals: &Totals) -> Result<Vec<Share>, Overflow> {
    Ok(allocate(totals, Language::label)?
        .into_iter()
        .map(|(language, percent)| Share { language, percent })
        .collect())
}

fn allocate<K: Copy + Ord>(
    totals: &BTreeMap<K, u128>,
    label: impl Fn(K) -> &'static str,
) -> Result<Vec<(K, u8)>, Overflow> {
    use std::cmp::Reverse;

    let sum = totals
        .values()
        .try_fold(0u128, |sum, &count| sum.checked_add(count))
        .ok_or(Overflow)?;
    if sum == 0 {
        return Ok(Vec::new());
    }
    let mut rows = Vec::new();
    for (&language, &count) in totals.iter().filter(|(_, count)| **count > 0) {
        let scaled = count.checked_mul(100).ok_or(Overflow)?;
        rows.push((language, count, scaled / sum, scaled % sum));
    }
    rows.sort_unstable_by_key(|row| (Reverse(row.3), label(row.0)));
    let remainder = 100 - rows.iter().map(|row| row.2).sum::<u128>();
    for row in rows.iter_mut().take(remainder as usize) {
        row.2 += 1;
    }
    rows.sort_unstable_by_key(|row| (Reverse(row.2), Reverse(row.1), label(row.0)));
    Ok(rows
        .into_iter()
        .map(|(key, _, percent, _)| (key, percent as u8))
        .collect())
}

pub fn classify(path: &[u8]) -> Language {
    use Language::*;

    let Some((_, ext)) = suffix(path) else {
        return Unclassified;
    };
    match ext.to_ascii_lowercase().as_slice() {
        b"c" => C,
        b"cc" | b"cpp" | b"cxx" | b"hpp" | b"hxx" => Cpp,
        b"css" | b"scss" => Css,
        b"go" => Go,
        b"html" | b"htm" => Html,
        b"java" => Java,
        b"kt" | b"kts" => Kotlin,
        b"js" | b"jsx" | b"mjs" | b"cjs" => JavaScript,
        b"php" => Php,
        b"py" | b"pyi" => Python,
        b"rb" => Ruby,
        b"rs" => Rust,
        b"sh" | b"bash" | b"zsh" => Shell,
        b"sql" => Sql,
        b"swift" => Swift,
        b"ts" | b"tsx" | b"mts" | b"cts" => TypeScript,
        b"vue" => Vue,
        _ => Unclassified,
    }
}

fn suffix(path: &[u8]) -> Option<(usize, &[u8])> {
    let basename = path.rsplit(|&byte| byte == b'/').next()?;
    let dot = basename.iter().rposition(|&byte| byte == b'.')?;
    Some((dot, &basename[dot + 1..]))
}

pub fn excluded(path: &[u8], prefixes: &[String]) -> bool {
    const DEFAULTS: &[&[u8]] = &[
        b"vendor",
        b"node_modules",
        b"generated",
        b"third_party",
        b"target",
        b"dist",
        b"build",
    ];
    path.split(|&byte| byte == b'/')
        .any(|part| DEFAULTS.iter().any(|name| part.eq_ignore_ascii_case(name)))
        || prefixes.iter().any(|prefix| {
            path == prefix.as_bytes()
                || path
                    .strip_prefix(prefix.as_bytes())
                    .is_some_and(|tail| tail.starts_with(b"/"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largest_remainder_is_stable_and_preserves_unclassified() {
        let totals = Totals::from([
            (Language::Rust, 1),
            (Language::Python, 1),
            (Language::Unclassified, 1),
        ]);
        assert_eq!(
            percentages(&totals).unwrap(),
            vec![
                Share {
                    language: Language::Python,
                    percent: 34
                },
                Share {
                    language: Language::Rust,
                    percent: 33
                },
                Share {
                    language: Language::Unclassified,
                    percent: 33
                },
            ]
        );
        assert!(percentages(&Totals::new()).unwrap().is_empty());
        assert!(
            percentages(&Totals::from([
                (Language::Rust, u128::MAX),
                (Language::Python, 1)
            ]))
            .is_err()
        );
        assert!(percentages(&Totals::from([(Language::Rust, u128::MAX)])).is_err());
    }

    #[test]
    fn paths_use_only_byte_suffixes_and_component_exclusions() {
        assert_eq!(classify(b"dir/\xff\t.RS"), Language::Rust);
        assert_eq!(classify(b"dir.rs/script"), Language::Unclassified);
        let prefixes = ["custom/generated-output".to_owned()];
        assert!(excluded(b"src/VeNdOr/tool.rs", &prefixes));
        assert!(excluded(b"custom/generated-output/code.rs", &prefixes));
        assert!(excluded(b"custom/generated-output", &prefixes));
        assert!(!excluded(b"custom/generated-output-old/code.rs", &prefixes));
    }
}
