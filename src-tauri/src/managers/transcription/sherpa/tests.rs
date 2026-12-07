//! Contract-DLL tests only: fixture strings are not speech recognition or WER proof.
use super::*;
use sha2::{Digest, Sha256};
use std::fs;
use std::mem::{offset_of, size_of, size_of_val};
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

struct ContractDll {
    library: Library,
    path: PathBuf,
    _directory: TempDir,
}

impl ContractDll {
    fn new(omit_reset: bool) -> Self {
        let directory = tempfile::tempdir().unwrap();
        for (name, contents) in [
            (
                "official_config.h",
                include_str!("test_support/official_config.h"),
            ),
            (
                "layout_oracle.inc",
                include_str!("test_support/layout_oracle.inc"),
            ),
            (
                "contract_fixture.c",
                include_str!("test_support/contract_fixture.c"),
            ),
        ] {
            fs::write(directory.path().join(name), contents).unwrap();
        }
        let mut command = Command::new("cl.exe");
        command.current_dir(directory.path()).args([
            "/nologo",
            "/TC",
            "/LD",
            "/W4",
            "/WX",
            "/D_CRT_SECURE_NO_WARNINGS",
        ]);
        if omit_reset {
            command.arg("/DOMIT_RESET=1");
        }
        let output = command
            .args(["contract_fixture.c", "/link", "/OUT:contract.dll"])
            .output()
            .expect("the installed MSVC compiler must be available for ABI contract tests");
        assert!(
            output.status.success(),
            "contract DLL compile failed:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let path = directory.path().join("contract.dll");
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: this test compiled the DLL just above and owns its absolute path.
        let library = Library(
            unsafe {
                LoadLibraryExW(
                    PCWSTR(wide.as_ptr()),
                    None,
                    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
                )
            }
            .unwrap(),
        );
        Self {
            library,
            path,
            _directory: directory,
        }
    }

    unsafe fn symbol<T: Copy>(&self, name: &'static [u8]) -> T {
        let address = unsafe { GetProcAddress(self.library.0, PCSTR(name.as_ptr())) }.unwrap();
        assert_eq!(size_of::<T>(), size_of_val(&address));
        // SAFETY: callers supply the precise test-export signature below.
        unsafe { std::mem::transmute_copy(&address) }
    }

    fn mode(&self, value: i32) {
        let set: unsafe extern "C" fn(i32) = unsafe { self.symbol(b"FixtureSetMode\0") };
        unsafe { set(value) };
    }

    fn stat(&self, id: i32) -> i32 {
        let get: unsafe extern "C" fn(i32) -> i32 = unsafe { self.symbol(b"FixtureStat\0") };
        unsafe { get(id) }
    }

    fn log(&self) -> String {
        let get: unsafe extern "C" fn() -> *const std::ffi::c_char =
            unsafe { self.symbol(b"FixtureLog\0") };
        native_string(unsafe { get() }).unwrap()
    }

    fn engine(&self) -> Result<SherpaEngine> {
        let paths = ModelPaths {
            manifest_sha256: String::new(),
            encoder: self.path.with_file_name("fixture-encoder.onnx"),
            decoder: self.path.with_file_name("fixture-decoder.onnx"),
            joiner: self.path.with_file_name("fixture-joiner.onnx"),
            tokens: self.path.with_file_name("fixture-tokens.txt"),
        };
        SherpaEngine::load(&self.path, &paths)
    }
}

fn error<T>(result: Result<T>) -> String {
    match result {
        Err(error) => format!("{error:#}"),
        Ok(_) => panic!("expected an error"),
    }
}

#[test]
fn rust_layout_matches_independently_compiled_official_c_config() {
    let dll = ContractDll::new(false);
    let c_size: unsafe extern "C" fn(*const std::ffi::c_char) -> usize =
        unsafe { dll.symbol(b"FixtureSize\0") };
    let c_offset: unsafe extern "C" fn(*const std::ffi::c_char, *const std::ffi::c_char) -> usize =
        unsafe { dll.symbol(b"FixtureOffset\0") };
    macro_rules! layout {
        ($name:ident { $($field:ident),+ }) => {{
            let name = CString::new(stringify!($name)).unwrap();
            assert_eq!(size_of::<abi::$name>(), unsafe { c_size(name.as_ptr()) }, stringify!($name));
            $(let field = CString::new(stringify!($field)).unwrap();
              assert_eq!(offset_of!(abi::$name, $field), unsafe { c_offset(name.as_ptr(), field.as_ptr()) },
                         concat!(stringify!($name), ".", stringify!($field)));)+
        }};
    }
    layout!(OnlineTransducerModelConfig {
        encoder,
        decoder,
        joiner
    });
    layout!(OnlineParaformerModelConfig { encoder, decoder });
    layout!(OnlineZipformer2CtcModelConfig { model });
    layout!(OnlineNemoCtcModelConfig { model });
    layout!(OnlineToneCtcModelConfig { model });
    layout!(OnlineModelConfig {
        transducer,
        paraformer,
        zipformer2_ctc,
        tokens,
        num_threads,
        provider,
        debug,
        model_type,
        modeling_unit,
        bpe_vocab,
        tokens_buf,
        tokens_buf_size,
        nemo_ctc,
        t_one_ctc
    });
    layout!(FeatureConfig {
        sample_rate,
        feature_dim
    });
    layout!(OnlineCtcFstDecoderConfig { graph, max_active });
    layout!(HomophoneReplacerConfig {
        dict_dir,
        lexicon,
        rule_fsts
    });
    layout!(OnlineRecognizerConfig {
        feat_config,
        model_config,
        decoding_method,
        max_active_paths,
        enable_endpoint,
        rule1_min_trailing_silence,
        rule2_min_trailing_silence,
        rule3_min_utterance_length,
        hotwords_file,
        hotwords_score,
        ctc_fst_decoder_config,
        rule_fsts,
        rule_fars,
        blank_penalty,
        hotwords_buf,
        hotwords_buf_size,
        hr
    });
}

#[test]
fn loader_rejects_absent_dll_wrong_version_null_metadata_and_missing_export() {
    let dll = ContractDll::new(false);
    assert!(error(Api::load(&dll.path.with_file_name("absent.dll"))).contains("missing"));
    dll.mode(1);
    assert!(error(Api::load(&dll.path)).contains("Expected Sherpa 2.0.1"));
    dll.mode(6);
    assert!(error(Api::load(&dll.path)).contains("null string"));
    assert_eq!(dll.stat(0), 0);
    let incomplete = ContractDll::new(true);
    assert!(error(Api::load(&incomplete.path))
        .contains("Missing Sherpa export: SherpaOnnxOnlineStreamReset"));
    assert_eq!(incomplete.stat(0), 0);
}

#[test]
fn null_native_handles_are_rejected_and_valid_recognizer_is_released() {
    let dll = ContractDll::new(false);
    dll.mode(2);
    assert!(error(dll.engine()).contains("could not load"));
    assert_eq!(dll.stat(1), 0);
    dll.mode(0);
    let mut engine = dll.engine().unwrap();
    dll.mode(3);
    assert!(error(engine.start()).contains("could not create a stream"));
    drop(engine);
    assert_eq!(dll.stat(3), 0);
    assert_eq!(dll.stat(1), 1);
    assert_eq!(
        dll.stat(9),
        0,
        "C must observe the configured official struct fields"
    );
}

#[test]
fn contract_stream_accumulates_endpoints_flushes_tail_and_releases_in_order() {
    let dll = ContractDll::new(false);
    let mut engine = dll.engine().unwrap();
    engine.start().unwrap();
    assert!(engine.is_streaming());
    engine.push_audio(vec![0.25; CHUNK_SAMPLES]).unwrap();
    assert_eq!(
        engine.poll_partial().unwrap().as_deref(),
        Some("fixture one")
    );
    engine.push_audio(vec![0.25; CHUNK_SAMPLES]).unwrap();
    assert_eq!(
        engine.poll_partial().unwrap().as_deref(),
        Some("fixture one fixture two")
    );
    assert_eq!(
        dll.stat(2),
        1,
        "endpoint reset must preserve the stream object"
    );
    assert_eq!(dll.stat(8), 1);
    assert_eq!(
        engine.finish().unwrap().text,
        "fixture one fixture two tail"
    );
    assert_eq!(
        dll.stat(6),
        dll.stat(7),
        "every allocated JSON result must be freed"
    );
    assert_eq!(
        dll.stat(12),
        1,
        "finish supplies the 4800-sample silence tail"
    );
    assert_eq!(dll.stat(13), 0, "the tail must contain only zeros");
    assert_eq!(dll.stat(14), 1);
    let log = dll.log();
    assert!(log.contains("silence|finished|decode|"), "{log}");
    assert_eq!(dll.stat(3), 1);
    drop(engine);
    assert!(dll.log().ends_with("destroy_stream|destroy_recognizer|"));
    assert_eq!(
        dll.stat(10),
        0,
        "recognizer must never be destroyed before its active stream"
    );
    assert_eq!(dll.stat(11), 0, "all feeds must use the same live stream");
    assert_eq!(dll.stat(9), 0);
}

#[test]
fn malformed_and_null_json_fail_without_leaking_result_or_stream() {
    for mode in [4, 5] {
        let dll = ContractDll::new(false);
        let mut engine = dll.engine().unwrap();
        dll.mode(mode);
        assert!(run_engine(&mut engine, [vec![0.25; CHUNK_SAMPLES]], |_| {}).is_err());
        assert_eq!(dll.stat(6), dll.stat(7));
        assert_eq!(dll.stat(6), i32::from(mode == 4));
        assert_eq!(
            dll.stat(3),
            1,
            "controller cancels the stream after result failure"
        );
        drop(engine);
        assert_eq!(dll.stat(1), 1);
        assert_eq!(dll.stat(10), 0);
    }
}

#[test]
fn cancellation_and_restart_discard_pending_text_and_release_each_stream_once() {
    let dll = ContractDll::new(false);
    let mut engine = dll.engine().unwrap();
    engine.start().unwrap();
    engine.push_audio(vec![0.25; CHUNK_SAMPLES]).unwrap();
    engine.cancel();
    engine.cancel();
    assert_eq!(engine.poll_partial().unwrap(), None);
    assert!(error(engine.push_audio(vec![0.25])).contains("No active"));
    assert_eq!(dll.stat(3), 1);
    engine.start().unwrap();
    assert_eq!(dll.stat(2), 2);
    assert_eq!(engine.poll_partial().unwrap(), None);
    drop(engine);
    assert_eq!(dll.stat(3), 2);
    assert_eq!(dll.stat(1), 1);
    assert_eq!(dll.stat(10), 0);
    assert!(dll.log().ends_with("destroy_stream|destroy_recognizer|"));
}

fn bundle_fixture() -> (TempDir, serde_json::Value) {
    let root = tempfile::tempdir().unwrap();
    let mut manifest = serde_json::Map::new();
    for name in ["encoder", "decoder", "joiner", "tokens"] {
        let bytes = format!("fixture-only {name}; not an ONNX model");
        let file = format!("{name}.fixture");
        fs::write(root.path().join(&file), bytes.as_bytes()).unwrap();
        manifest.insert(
            name.to_string(),
            serde_json::json!({ "file": file,
            "sha256": format!("{:x}", Sha256::digest(bytes.as_bytes())) }),
        );
    }
    let manifest = serde_json::Value::Object(manifest);
    fs::write(
        root.path().join("model.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    (root, manifest)
}

#[test]
fn local_bundle_checksums_verify_and_corruption_is_preserved_for_recovery() {
    let (root, manifest) = bundle_fixture();
    let paths =
        tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), false))
            .unwrap();
    assert!(paths.encoder.ends_with("encoder.fixture"));
    fs::write(&paths.encoder, "corrupt fixture bytes").unwrap();
    let before = fs::read(&paths.encoder).unwrap();
    let manifest_before = fs::read(root.path().join("model.json")).unwrap();
    let result =
        tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), false));
    assert!(error(result).contains("SHA256 mismatch"));
    assert_eq!(fs::read(&paths.encoder).unwrap(), before);
    assert_eq!(
        fs::read(root.path().join("model.json")).unwrap(),
        manifest_before
    );
    assert!(ModelManager::verify_sherpa_file(
        &paths.decoder,
        manifest["decoder"]["sha256"].as_str().unwrap()
    )
    .is_ok());
}

#[test]
fn invalid_bundle_paths_hashes_and_missing_files_fail_offline() {
    for name in [
        "../outside.onnx",
        "subdir/encoder.onnx",
        "C:\\outside.onnx",
        "encoder:alternate-stream",
        ".",
        "..",
    ] {
        let (root, mut manifest) = bundle_fixture();
        manifest["encoder"]["file"] = name.into();
        fs::write(
            root.path().join("model.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        let result =
            tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), false));
        assert!(
            error(result).contains("Invalid bundle filename or SHA256"),
            "{name}"
        );
    }
    let (root, mut manifest) = bundle_fixture();
    manifest["encoder"]["sha256"] = "not-a-sha256".into();
    fs::write(
        root.path().join("model.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    assert!(error(tauri::async_runtime::block_on(
        ModelManager::prepare_sherpa_bundle(root.path(), false)
    ))
    .contains("Invalid bundle filename or SHA256"));
    let (root, _) = bundle_fixture();
    fs::remove_file(root.path().join("encoder.fixture")).unwrap();
    assert!(error(tauri::async_runtime::block_on(
        ModelManager::prepare_sherpa_bundle(root.path(), false)
    ))
    .contains("Missing model asset"));
    assert!(!root.path().join("encoder.fixture").exists());
}

#[test]
fn bundle_manifest_hash_identifies_exact_bytes_and_duplicate_files_are_rejected() {
    let (root, mut manifest) = bundle_fixture();
    let bytes = fs::read(root.path().join("model.json")).unwrap();
    let first =
        tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), false))
            .unwrap();
    assert_eq!(
        first.manifest_sha256,
        format!("{:x}", Sha256::digest(&bytes))
    );
    let pretty = serde_json::to_vec_pretty(&manifest).unwrap();
    fs::write(root.path().join("model.json"), &pretty).unwrap();
    let second =
        tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), false))
            .unwrap();
    assert_eq!(
        second.manifest_sha256,
        format!("{:x}", Sha256::digest(&pretty))
    );
    assert_ne!(first.manifest_sha256, second.manifest_sha256);
    manifest["decoder"]["file"] = manifest["encoder"]["file"].clone();
    fs::write(
        root.path().join("model.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    assert!(error(tauri::async_runtime::block_on(
        ModelManager::prepare_sherpa_bundle(root.path(), false)
    ))
    .contains("asset names must be distinct"));
}

#[test]
fn unsafe_partial_directory_fails_before_any_network_and_preserves_existing_files() {
    let (root, _) = bundle_fixture();
    fs::remove_file(root.path().join("encoder.fixture")).unwrap();
    let partial = root.path().join("encoder.fixture.partial");
    fs::create_dir(&partial).unwrap();
    fs::write(partial.join("preserve.txt"), "existing recovery data").unwrap();
    let manifest_before = fs::read(root.path().join("model.json")).unwrap();
    // Every fixture manifest has an empty URL list. Even a validation regression
    // cannot issue a network call while exercising this download-destination guard.
    let result =
        tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), true));
    assert!(error(result).contains("Unsafe bundle download destination"));
    assert_eq!(
        fs::read(partial.join("preserve.txt")).unwrap(),
        b"existing recovery data"
    );
    assert_eq!(
        fs::read(root.path().join("model.json")).unwrap(),
        manifest_before
    );
    assert!(!root.path().join("encoder.fixture").exists());
}

#[test]
fn bundle_rejects_asset_and_temporary_path_collisions_before_download() {
    for (name, expected) in [
        ("encoder.fixture.partial", "asset names must be distinct"),
        ("ENCODER.fixture", "asset names must be distinct"),
        ("encoder.fixture.", "Invalid bundle filename"),
        ("encoder.fixture ", "Invalid bundle filename"),
        ("ENCODE~1.FIX", "Invalid bundle filename"),
        ("encodér.fixture", "Invalid bundle filename"),
    ] {
        let (root, mut manifest) = bundle_fixture();
        manifest["decoder"]["file"] = name.into();
        fs::write(
            root.path().join("model.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        let original = fs::read(root.path().join("decoder.fixture")).unwrap();
        fs::remove_file(root.path().join("encoder.fixture")).unwrap();
        let result =
            tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(root.path(), true));
        assert!(
            error(result).contains(expected),
            "{name}: expected {expected}"
        );
        assert_eq!(
            fs::read(root.path().join("decoder.fixture")).unwrap(),
            original
        );
        assert!(!root.path().join("encoder.fixture").exists());
    }
}
