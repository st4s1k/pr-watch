pub(crate) struct Search {
    flags: &'static str,
    valued: &'static str,
    long_flags: &'static [&'static str],
    long_valued: &'static [&'static str],
}

const GREP: Search = Search {
    flags: "abcEFGHhIiLlnoPqRrsUvwxZz",
    valued: "ABCDdm",
    long_flags: &[
        "--color",
        "--colour",
        "--count",
        "--extended-regexp",
        "--files-with-matches",
        "--fixed-strings",
        "--ignore-case",
        "--invert-match",
        "--line-number",
        "--no-filename",
        "--only-matching",
        "--perl-regexp",
        "--quiet",
        "--recursive",
        "--with-filename",
        "--word-regexp",
    ],
    long_valued: &[
        "--after-context",
        "--before-context",
        "--context",
        "--exclude",
        "--exclude-dir",
        "--include",
        "--max-count",
    ],
};

const RG: Search = Search {
    flags: ".0FHILNPSUacilnopqsuvwxz",
    valued: "ABCEMTdgjmrt",
    long_flags: &[
        "--count",
        "--files-with-matches",
        "--fixed-strings",
        "--hidden",
        "--ignore-case",
        "--invert-match",
        "--line-number",
        "--multiline",
        "--no-filename",
        "--no-ignore",
        "--only-matching",
        "--smart-case",
        "--with-filename",
        "--word-regexp",
    ],
    long_valued: &[
        "--after-context",
        "--before-context",
        "--color",
        "--context",
        "--glob",
        "--max-count",
        "--max-depth",
        "--type",
        "--type-not",
    ],
};

type Rest<'a, 'i> = &'i mut dyn Iterator<Item = (usize, &'a str)>;

struct Found<'a> {
    first: Option<usize>,
    named: Vec<usize>,
    files: Vec<&'a str>,
    given: bool,
    known: bool,
}

impl<'a> Found<'a> {
    fn pattern(&mut self, attached: bool, rest: Rest<'a, '_>) {
        self.given = true;
        if !attached {
            self.named.extend(rest.next().map(|(next, _)| next));
        }
    }

    fn file(&mut self, attached: Option<&'a str>, rest: Rest<'a, '_>) {
        self.given = true;
        self.files
            .extend(attached.or_else(|| rest.next().map(|(_, file)| file)));
    }
}

impl Search {
    pub(crate) fn of(program: &str) -> Option<&'static Search> {
        match program {
            "grep" => Some(&GREP),
            "rg" => Some(&RG),
            _ => None,
        }
    }

    pub(crate) fn paths<'a>(&self, args: &'a [String], expandable: &[String]) -> Vec<&'a str> {
        let found = self.read(args);
        let mut paths: Vec<&str> = args
            .iter()
            .enumerate()
            .filter(|(at, arg)| {
                !(found.known && found.named.contains(at) && !expandable.contains(arg))
            })
            .map(|(_, arg)| arg.as_str())
            .collect();
        paths.extend(found.files);
        paths
    }

    fn read<'a>(&self, args: &'a [String]) -> Found<'a> {
        let mut found = Found {
            first: None,
            named: Vec::new(),
            files: Vec::new(),
            given: false,
            known: true,
        };
        let mut options = true;
        let mut rest = args.iter().map(String::as_str).enumerate();
        while let Some((at, arg)) = rest.next() {
            if options && arg == "--" {
                options = false;
            } else if options && arg.starts_with("--") {
                self.long(arg, &mut found, &mut rest);
            } else if let Some(cluster) = arg.strip_prefix('-').filter(|c| options && !c.is_empty())
            {
                self.short(cluster, &mut found, &mut rest);
            } else {
                found.first = found.first.or(Some(at));
            }
        }
        if !found.given {
            found.named.extend(found.first);
        }
        found
    }

    fn long<'a>(&self, arg: &'a str, found: &mut Found<'a>, rest: Rest<'a, '_>) {
        let (name, value) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (arg, None),
        };
        match name {
            "--regexp" => found.pattern(value.is_some(), rest),
            "--file" => found.file(value, rest),
            _ if self.long_valued.contains(&name) => {
                if value.is_none() {
                    rest.next();
                }
            }
            _ => found.known &= self.long_flags.contains(&name),
        }
    }

    fn short<'a>(&self, cluster: &'a str, found: &mut Found<'a>, rest: Rest<'a, '_>) {
        let Some((at, flag)) = cluster
            .char_indices()
            .find(|(_, flag)| !self.flags.contains(*flag))
        else {
            return;
        };
        let value = Some(&cluster[at + flag.len_utf8()..]).filter(|value| !value.is_empty());
        match flag {
            'e' => found.pattern(value.is_some(), rest),
            'f' => found.file(value, rest),
            _ if self.valued.contains(flag) => {
                if value.is_none() {
                    rest.next();
                }
            }
            _ => found.known = false,
        }
    }
}
