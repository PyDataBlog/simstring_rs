use super::*;
use crate::{Cosine, Database, Searcher};

#[test]
fn feature_id_v1_boundaries() {
    for id in [0, 1, i32::MAX as u32, u32::MAX - 1] {
        let key = decode_feature_id_v1(id).unwrap();
        assert_eq!(key.into_usize() as u64, u64::from(id));
        assert_eq!(encode_feature_id_v2(key), u64::from(id));
    }
    assert!(matches!(
        decode_feature_id_v1(u32::MAX),
        Err(PersistenceError::InvalidSnapshot("feature ID overflow"))
    ));
}

#[test]
fn feature_id_v2_boundaries_match_large_spur() {
    let max_valid = u64::try_from(usize::MAX).unwrap_or(u64::MAX) - 1;
    for id in [0, 1, u64::from(i32::MAX as u32), u64::from(u32::MAX) - 1] {
        let key = decode_feature_id_v2(id).unwrap();
        assert_eq!(key.into_usize() as u64, id);
        assert_eq!(encode_feature_id_v2(key), id);
    }
    if usize::BITS >= 64 {
        for id in [u64::from(u32::MAX), i64::MAX as u64, max_valid] {
            let key = decode_feature_id_v2(id).unwrap();
            assert_eq!(key.into_usize() as u64, id);
            assert_eq!(encode_feature_id_v2(key), id);
        }
    }
    assert!(matches!(
        decode_feature_id_v2(max_valid + 1),
        Err(PersistenceError::InvalidSnapshot("feature ID overflow"))
    ));
    assert!(matches!(
        decode_feature_id_v2(u64::MAX),
        Err(PersistenceError::InvalidSnapshot("feature ID overflow"))
    ));
}

#[test]
fn dictionary_count_v1_includes_last_representable_feature_id() {
    let capacity = u64::from(u32::MAX);
    for len in [0, 1, capacity - 1, capacity] {
        assert!(validate_dictionary_len_v1(len).is_ok(), "count {len}");
    }
    for len in [capacity + 1, u64::MAX] {
        assert!(
            matches!(
                validate_dictionary_len_v1(len),
                Err(PersistenceError::InvalidSnapshot(
                    "too many dictionary entries"
                ))
            ),
            "count {len}"
        );
    }
}

#[test]
fn dictionary_count_v2_respects_platform_and_feature_id_capacity() {
    let capacity = isize::MAX as u64;
    for len in [0, 1, capacity - 1, capacity] {
        assert!(validate_dictionary_len_v2(len).is_ok(), "count {len}");
    }
    #[cfg(target_pointer_width = "64")]
    {
        assert!(validate_dictionary_len_v2(u64::from(u32::MAX)).is_ok());
        assert!(validate_dictionary_len_v2(u64::from(u32::MAX) + 1).is_ok());
    }
    for len in [capacity + 1, u64::MAX] {
        assert!(
            matches!(
                validate_dictionary_len_v2(len),
                Err(PersistenceError::InvalidSnapshot(
                    "too many dictionary entries"
                ))
            ),
            "count {len}"
        );
    }
}

fn database() -> HashDb {
    let mut db = HashDb::new(Arc::new(CharacterNgrams::new(2, "$")));
    for text in ["hello", "help", "hello", "東京🍕", ""] {
        db.insert(text.into());
    }
    db
}

fn snapshot_v2(db: &HashDb) -> SnapshotV2 {
    let reference = SnapshotRef {
        db,
        extractor: db.feature_extractor.persistence_config().unwrap().into(),
    };
    postcard::from_bytes(&postcard::to_stdvec(&reference).unwrap()).unwrap()
}

fn snapshot_v1(db: &HashDb) -> SnapshotV1 {
    let v2 = snapshot_v2(db);
    SnapshotV1 {
        extractor: v2.extractor,
        strings: v2.strings,
        dictionary: v2.dictionary,
        string_features: v2
            .string_features
            .into_iter()
            .map(|features| {
                features
                    .into_iter()
                    .map(|id| FeatureIdV1::try_from(id).unwrap())
                    .collect()
            })
            .collect(),
        postings: v2.postings,
        feature_sizes: v2.feature_sizes,
    }
}

fn write_snapshot<T: Serialize>(path: &Path, version: u32, snapshot: &T) {
    let payload = postcard::to_stdvec(snapshot).unwrap();
    let mut bytes = header(version, payload.len() as u64, crc32fast::hash(&payload)).to_vec();
    bytes.extend(payload);
    std::fs::write(path, bytes).unwrap();
}

#[test]
fn rejects_inconsistent_indexes_with_valid_checksums() {
    let db = database();
    let directory = tempfile::tempdir().unwrap();
    let cases: &[fn(&mut SnapshotV2)] = &[
        |s| {
            s.strings.pop();
        },
        |s| {
            s.dictionary.push(s.dictionary[0].clone());
        },
        |s| {
            s.dictionary[1] = s.dictionary[0].clone();
        },
        |s| {
            s.string_features[0][0] = u64::MAX;
        },
        |s| {
            s.string_features[0][0] = u64::from(u32::MAX);
        },
        |s| {
            s.string_features[0].reverse();
        },
        |s| {
            s.postings[0][0].1[0] = u64::MAX;
        },
        |s| {
            s.postings
                .iter_mut()
                .flatten()
                .find(|(_, ids)| ids.len() > 1)
                .unwrap()
                .1
                .reverse();
        },
        |s| {
            s.postings[0][0].0 += 1;
        },
        |s| {
            s.postings[0][0].1.clear();
        },
        |s| {
            s.postings[0].clear();
        },
        |s| {
            s.feature_sizes.clear();
        },
        |s| {
            s.feature_sizes.push(u64::MAX);
        },
    ];
    for (index, mutate) in cases.iter().enumerate() {
        let mut value = snapshot_v2(&db);
        mutate(&mut value);
        write_snapshot(&directory.path().join("invalid.bin"), VERSION_V2, &value);
        assert!(
            HashDb::load_from_file(directory.path(), "invalid.bin").is_err(),
            "case {index}"
        );
    }

    let mut invalid_v1 = snapshot_v1(&db);
    invalid_v1.string_features[0][0] = u32::MAX;
    write_snapshot(
        &directory.path().join("invalid_v1.bin"),
        VERSION_V1,
        &invalid_v1,
    );
    assert!(matches!(
        HashDb::load_from_file(directory.path(), "invalid_v1.bin"),
        Err(PersistenceError::InvalidSnapshot("feature ID overflow"))
    ));

    let mut wide_id_in_v1 = snapshot_v2(&db);
    wide_id_in_v1.string_features[0][0] = u64::from(u32::MAX) + 1;
    write_snapshot(
        &directory.path().join("wide_id_v1.bin"),
        VERSION_V1,
        &wide_id_in_v1,
    );
    assert!(matches!(
        HashDb::load_from_file(directory.path(), "wide_id_v1.bin"),
        Err(PersistenceError::Codec(_))
    ));
}

#[test]
fn preserves_exact_state_and_dictionary_ids() {
    let db = database();
    for restored in [
        snapshot_v1(&db).restore().unwrap(),
        snapshot_v2(&db).restore().unwrap(),
    ] {
        assert_eq!(db.strings, restored.strings);
        assert_eq!(db.string_features, restored.string_features);
        assert_eq!(db.postings, restored.postings);
        assert_eq!(db.feature_sizes, restored.feature_sizes);
        assert!(db.interner.iter().eq(restored.interner.iter()));
    }
}

#[test]
fn restores_saved_features_instead_of_reextracting_text() {
    let mut value = snapshot_v2(&database());
    value.strings[0] = "stored label".into();
    let restored = value.restore().unwrap();
    let searcher = Searcher::new(&restored, Cosine);
    let results = searcher.search("hello", 1.0).unwrap();
    assert_eq!(results, ["hello", "stored label"]);
}

#[test]
fn validates_before_replacing_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let target = directory.path().join("db.bin");
    let mut db = database();
    db.save_to_file(directory.path(), "db.bin").unwrap();
    let original = std::fs::read(&target).unwrap();
    db.strings.pop();
    assert!(matches!(
        db.save_to_file(directory.path(), "db.bin"),
        Err(PersistenceError::InvalidSnapshot(_))
    ));
    assert_eq!(std::fs::read(target).unwrap(), original);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn retains_os_errors_when_postcard_discards_them() {
    struct FailingWriter;
    impl Write for FailingWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from_raw_os_error(28))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut writer = PayloadWriter::new(FailingWriter);
    assert!(postcard::to_io(&42u32, &mut writer).is_err());
    assert_eq!(writer.error.unwrap().raw_os_error(), Some(28));
}

#[test]
fn rejects_trailing_payload_and_invalid_encoding() {
    let directory = tempfile::tempdir().unwrap();
    let db = database();
    let mut payload = postcard::to_stdvec(&snapshot_v2(&db)).unwrap();
    payload.push(0);
    for version in [VERSION_V1, VERSION_V2] {
        for payload in [payload.clone(), vec![0xff; 32]] {
            let mut bytes =
                header(version, payload.len() as u64, crc32fast::hash(&payload)).to_vec();
            bytes.extend(payload);
            std::fs::write(directory.path().join("db.bin"), bytes).unwrap();
            assert!(HashDb::load_from_file(directory.path(), "db.bin").is_err());
        }
    }
    assert_eq!(db.total_strings(), 5);
}

#[test]
#[cfg(target_pointer_width = "64")]
fn v2_decodes_wide_feature_id_and_rejects_out_of_bounds_while_v1_fails_codec() {
    let directory = tempfile::tempdir().unwrap();
    // Single-feature string keeps `string_features[0]` sorted when mutating `[0][0]`,
    // proving the wide ID decodes through Postcard and `decode_feature_id_v2` before
    // failing specifically on dictionary bounds validation.
    let mut db = HashDb::new(Arc::new(CharacterNgrams::new(2, "$")));
    db.insert("".into());
    assert_eq!(db.string_features[0].len(), 1);

    let mut wide = snapshot_v2(&db);
    wide.string_features[0][0] = u64::from(u32::MAX) + 1;

    write_snapshot(&directory.path().join("wide_v2.bin"), VERSION_V2, &wide);
    assert!(matches!(
        HashDb::load_from_file(directory.path(), "wide_v2.bin"),
        Err(PersistenceError::InvalidSnapshot(
            "feature ID out of bounds"
        ))
    ));

    write_snapshot(&directory.path().join("wide_v1.bin"), VERSION_V1, &wide);
    assert!(matches!(
        HashDb::load_from_file(directory.path(), "wide_v1.bin"),
        Err(PersistenceError::Codec(_))
    ));

    let mut overflow = snapshot_v2(&db);
    overflow.string_features[0][0] = u64::MAX;
    write_snapshot(
        &directory.path().join("overflow_v2.bin"),
        VERSION_V2,
        &overflow,
    );
    assert!(matches!(
        HashDb::load_from_file(directory.path(), "overflow_v2.bin"),
        Err(PersistenceError::InvalidSnapshot("feature ID overflow"))
    ));
}
