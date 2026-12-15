#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RangeSpec<'a> {
    Default,
    TwoDot {
        base: &'a str,
        head: &'a str,
        display: &'a str,
    },
    ThreeDot {
        left: &'a str,
        right: &'a str,
        display: &'a str,
    },
    Single {
        rev: &'a str,
    },
}

pub(crate) fn split_range_spec(spec: Option<&str>) -> RangeSpec<'_> {
    let Some(raw) = spec.map(str::trim).filter(|s| !s.is_empty()) else {
        return RangeSpec::Default;
    };

    if let Some((left, right)) = raw.split_once("...") {
        return RangeSpec::ThreeDot {
            left: default_head(left),
            right: default_head(right),
            display: raw,
        };
    }

    if let Some((base, head)) = raw.split_once("..") {
        return RangeSpec::TwoDot {
            base: default_head(base),
            head: default_head(head),
            display: raw,
        };
    }

    RangeSpec::Single { rev: raw }
}

fn default_head(part: &str) -> &str {
    if part.is_empty() { "HEAD" } else { part }
}
