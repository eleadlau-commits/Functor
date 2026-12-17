use std::collections::HashSet;

pub struct Names {
    set: HashSet<String>,
}

const BASIC: &[&str] = &[
    "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa",
    "lambda", "mu", "nu", "xi", "omicron", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi",
    "psi", "omega", "Gamma", "Delta", "Theta", "Lambda", "Xi", "Pi", "Sigma", "Upsilon", "Phi",
    "Psi", "Omega", "sum", "prod", "integral", "infty", "partial", "nabla", "in", "to", "le", "ge",
    "eq", "lt", "gt", "sin", "cos", "tan", "log", "ln", "exp", "lim", "max", "min", "sup", "inf",
    "hat", "bar", "dot", "tilde", "arrow", "circle", "square", "slash", "cdot", "times", "plus",
    "minus", "implies", "iff", "forall", "exists", "rule", "radical", "lparen", "rparen", "lbrace",
    "rbrace", "lbracket", "rbracket",
];

impl Names {
    pub fn empty() -> Self {
        Names {
            set: HashSet::new(),
        }
    }

    pub fn basic() -> Self {
        Self::from_list(BASIC.iter().copied())
    }

    pub fn from_list<'a>(list: impl IntoIterator<Item = &'a str>) -> Self {
        Names {
            set: list.into_iter().map(String::from).collect(),
        }
    }

    pub fn add(&mut self, name: &str) {
        self.set.insert(name.to_string());
    }

    pub fn has_prefix(&self, start: &str) -> bool {
        self.set.iter().any(|n| n.starts_with(start))
    }

    pub fn has(&self, name: &str) -> bool {
        self.set.contains(name)
    }
}
