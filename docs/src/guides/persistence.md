# Saving and loading databases

`HashDb` can serialize a complete index and its built-in extractor
configuration into a versioned binary snapshot, then restore it later without
re-extracting features from the corpus.

## Rust

```rust
use std::sync::Arc;

use simstring_rust::{CharacterNgrams, HashDb};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut db = HashDb::new(Arc::new(CharacterNgrams::new(2, "$")));
    db.insert("hello".into());
    db.save_to_file(".", "names.ssdb")?;

    let mut restored = HashDb::load_from_file(".", "names.ssdb")?;
    restored.insert("help".into());
    Ok(())
}
```

See [`examples/persistence.rs`](https://github.com/PyDataBlog/simstring_rs/blob/main/examples/persistence.rs)
for a complete runnable example.

## Python

```python
from pathlib import Path

from simstring_rust.database import HashDb
from simstring_rust.extractors import CharacterNgrams

db = HashDb(CharacterNgrams(2, "$"))
db.insert("hello")
db.save_to_file(Path("."), "names.ssdb")

restored = HashDb.load_from_file(Path("."), "names.ssdb")
restored.insert("help")
restored.insert("halo")
```

See [`examples/python_persistence.py`](https://github.com/PyDataBlog/simstring_rs/blob/main/examples/python_persistence.py)
for a complete runnable example.

## Guarantees and errors

- **Round-trip fidelity.** Loading preserves strings, duplicate insertions,
  insertion order, extractor configuration, and search results, returning a
  mutable `HashDb`.
- **Path requirements.** The target directory must already exist, and
  `file_name` must be a single filename (no path separators or `..`).
- **Atomic replacement.** `save_to_file` writes to a temporary file in the same
  directory, syncs it, and atomically replaces any existing target file only
  after a complete write.
- **Error mapping.**
  - Rust returns [`PersistenceError`](https://docs.rs/simstring_rust/latest/simstring_rust/database/enum.PersistenceError.html).
  - Python raises `OSError` for filesystem errors, `ValueError` for invalid
    snapshots or filenames, and `TypeError` for unsupported extractors.

## Supported extractors

- Built-in `CharacterNgrams` and `WordNgrams` are supported out of the box.
- Custom Rust `FeatureExtractor` implementations are unsupported by default. A
  wrapper that emits the exact same features as a built-in extractor can opt in
  by implementing `persistence_config()`.
- Python `CustomExtractor` objects cannot be saved; calling `save_to_file`
  raises `TypeError` without modifying the destination.

## Binary format and limits (v2, with v1 loading)

`save_to_file` writes the **v2** snapshot format, using a versioned header,
CRC32 checksum, and Postcard payload with portable integer IDs shared
identically between Rust and Python across supported platforms.
`load_from_file` reads both **v2** and legacy **v1** snapshots transparently
(saving a database loaded from v1 writes v2). Unsupported format versions are
rejected explicitly, and compatibility is guarded by versioned fixtures in
`tests/fixtures/` (`persistence_v1_*.hex` and `persistence_v2_*.hex`).

- Loading temporarily holds both the encoded payload and decoded structures in
  memory.
- Feature IDs use `FeatureId` (`lasso::LargeSpur`, `NonZeroUsize`-backed) keys
  in memory and zero-based `u64` values in v2 snapshots. Snapshot dictionary
  counts are checked against platform `isize::MAX` capacity (up to
  **9,223,372,036,854,775,807** distinct interned features on 64-bit platforms
  and **2,147,483,647** on 32-bit platforms, bounded by available memory).
- Legacy v1 snapshots store zero-based `u32` feature IDs (up to
  **4,294,967,295** distinct interned features) and remain strictly validated
  against v1 bounds when loaded.
- String IDs and explicit sizes/counts use `u64` in snapshots and are checked
  against native `usize` capacity when loaded.

## Benchmarking persistence

Measure indexing, saving, and loading times locally with:

```bash
cargo bench --bench persistence -- unigrams
```
