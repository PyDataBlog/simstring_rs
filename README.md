# simstring_rust

[![Build Status](https://github.com/PyDataBlog/simstring_rs/actions/workflows/CI.yml/badge.svg)](https://github.com/PyDataBlog/simstring_rs/actions)
[![Project docs](https://img.shields.io/badge/docs-user%20guide-blue.svg)](https://pydatablog.github.io/simstring_rs/)
[![docs.rs](https://docs.rs/simstring_rust/badge.svg)](https://docs.rs/simstring_rust)
[![Crates.io](https://img.shields.io/crates/v/simstring_rust.svg)](https://crates.io/crates/simstring_rust)
[![PyPI version](https://badge.fury.io/py/simstring-rust.svg)](https://badge.fury.io/py/simstring-rust)
[![Python versions](https://img.shields.io/badge/python-3.10%E2%80%933.15-blue.svg)](https://github.com/PyDataBlog/simstring_rs/blob/main/pyproject.toml)
[![Rust](https://img.shields.io/badge/rust-1.89%2B-blue.svg?maxAge=3600)](https://github.com/PyDataBlog/simstring_rs)
[![Codecov](https://img.shields.io/codecov/c/github/PyDataBlog/simstring_rs?token=XJM8O8TD4U)](https://codecov.io/gh/PyDataBlog/simstring_rs)

A native Rust implementation of the [SimString](https://www.chokkan.org/software/simstring/)
algorithm (CPMerge) for fast, **exact** threshold-based approximate string
matching. Give it a corpus and a query, and it returns every string at least
`alpha`-similar — no missing matches, no fabricated ones.

Ships as both the **Rust crate** [`simstring_rust`](https://crates.io/crates/simstring_rust)
and the **Python package** [`simstring-rust`](https://pypi.org/project/simstring-rust/).

## Documentation

- **User guide** (concepts, measures, custom extractors, snapshots, performance): <https://pydatablog.github.io/simstring_rs/>
- **Rust API reference**: <https://docs.rs/simstring_rust>
- **Python API reference**: <https://pydatablog.github.io/simstring_rs/api/python.html>
- **Benchmarks**: [BENCHMARKS.md](https://github.com/PyDataBlog/simstring_rs/blob/main/BENCHMARKS.md)
- **Changelog**: [CHANGELOG.md](https://github.com/PyDataBlog/simstring_rs/blob/main/CHANGELOG.md)

## Features

- ✅ Exact threshold retrieval over large corpora (CPMerge / ScanCount join)
- ✅ Character n-gram, word n-gram, and custom feature extractors with Unicode support
- ✅ Five measures (`Cosine`, `Dice`, `Jaccard`, `Overlap`, `ExactMatch`) plus direct pairwise `similarity`
- ✅ Binary database snapshots (`save_to_file` / `load_from_file`) shared across Rust and Python
- ✅ Thread-safe concurrent searches in Rust and GIL-releasing searches in Python
- [ ] Building databases directly from text files ([issue #9](https://github.com/PyDataBlog/simstring_rs/issues/9))
- [ ] MeCab-based tokenizer support ([issue #44](https://github.com/PyDataBlog/simstring_rs/issues/44))

## Installation

Requires Rust 1.89+ (edition 2024). Python wheels support Python 3.10–3.15 on Linux, macOS, and Windows.

**Rust** (`Cargo.toml`):

```toml
[dependencies]
simstring_rust = "0.7.0"
```

**Python**:

```bash
pip install simstring-rust
```

## Quick start (Rust)

```rust
use std::sync::Arc;

use simstring_rust::database::HashDb;
use simstring_rust::extractors::CharacterNgrams;
use simstring_rust::measures::Cosine;
use simstring_rust::Searcher;

fn main() {
    let mut db = HashDb::new(Arc::new(CharacterNgrams::new(2, "$")));
    db.insert("hello".to_string());
    db.insert("help".to_string());
    db.insert("world".to_string());

    let searcher = Searcher::new(&db, Cosine);
    for (text, score) in searcher.ranked_search("hell", 0.5).unwrap() {
        println!("- {text} ({score:.4})");
    }
    // - hello (0.7303)
    // - help (0.6000)
}
```

See [`examples/basic.rs`](https://github.com/PyDataBlog/simstring_rs/blob/main/examples/basic.rs)
and the [Rust getting started guide](https://pydatablog.github.io/simstring_rs/getting-started/rust.html).

## Quick start (Python)

```python
from simstring_rust.database import HashDb
from simstring_rust.extractors import CharacterNgrams
from simstring_rust.measures import Cosine
from simstring_rust.searcher import Searcher

db = HashDb(CharacterNgrams(2, "$"))
for name in ["apple", "apply", "apples"]:
    db.insert(name)

searcher = Searcher(db, Cosine())

print(searcher.ranked_search("appl", 0.7))
# [('apple', 0.7302967433402214), ('apply', 0.7302967433402214)]

print(searcher.search("appl", 0.7))
# ['apple', 'apply']
```

See [`examples/python_basic.py`](https://github.com/PyDataBlog/simstring_rs/blob/main/examples/python_basic.py),
the [Python getting started guide](https://pydatablog.github.io/simstring_rs/getting-started/python.html),
or `help(simstring_rust)` in Python.

## Pairwise similarity & snapshots

Score two strings directly without building a database:

```rust
use simstring_rust::{CharacterNgrams, Cosine, similarity};

let score = similarity("first string", "second string", &CharacterNgrams::new(3, "$"), Cosine);
```

```python
from simstring_rust import similarity
from simstring_rust.extractors import CharacterNgrams
from simstring_rust.measures import Cosine

score = similarity("first string", "second string", CharacterNgrams(3, "$"), Cosine())
```

Save and restore built-in `HashDb` indexes with `save_to_file` / `load_from_file` — see
[`examples/persistence.rs`](https://github.com/PyDataBlog/simstring_rs/blob/main/examples/persistence.rs),
[`examples/python_persistence.py`](https://github.com/PyDataBlog/simstring_rs/blob/main/examples/python_persistence.py),
and the [persistence guide](https://pydatablog.github.io/simstring_rs/guides/persistence.html).

For extractors, measures, threshold selection, concurrency, and `0.3` / `0.4` migration notes, see the
[user guide](https://pydatablog.github.io/simstring_rs/).

## Contributing

Bug reports, feature requests, and pull requests are welcome — see
[CONTRIBUTING.md](https://github.com/PyDataBlog/simstring_rs/blob/main/CONTRIBUTING.md)
for local setup, test commands, and the release process, and
[AGENTS.md](https://github.com/PyDataBlog/simstring_rs/blob/main/AGENTS.md)
for coding-agent guidelines.

## License

This project is licensed under the MIT License.

## Acknowledgements

Inspired by the [SimString](https://www.chokkan.org/software/simstring/)
project by Naoki Okazaki and Yasuhito Asanuma, and the original CPMerge
algorithm paper [SimString: A Fast and Flexible Method for Approximate String
Matching](https://www.aclweb.org/anthology/D10-1044/) (Okazaki & Tsujii, 2010).
