use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use zsh_native_syntax::{znsyn_engine_free, znsyn_engine_highlight, znsyn_engine_new, HighlightRegion};

/// Mock classifier: returns "external command" (code 2) for everything
unsafe extern "C" fn mock_classify(_name: *const u8, _len: usize) -> u8 {
    2 // External command
}

/// Mock path checker: returns 0 (not found)
unsafe extern "C" fn mock_path_check(_path: *const u8, _len: usize) -> u8 {
    0
}

fn bench_highlight(c: &mut Criterion) {
    let engine = unsafe { znsyn_engine_new(mock_classify, mock_path_check) };
    assert!(!engine.is_null());

    let inputs: Vec<(&str, String)> = vec![
        ("100-char", "echo hello world && ls -la /tmp | grep foo > /dev/null 2>&1; echo done # comment padding".to_string()),
        ("500-char", {
            let mut s = String::new();
            for i in 0..25 {
                s.push_str(&format!("echo 'test {}' | grep -c pattern > /dev/null 2>&1; ", i));
            }
            s.truncate(500);
            s
        }),
        ("1000-char", {
            let mut s = String::new();
            for i in 0..50 {
                s.push_str(&format!("FOO_{0}=bar_{0} echo \"hello ${{VAR_{0}}}\" | wc -l; ", i));
            }
            s.truncate(1000);
            s
        }),
        ("5000-char", {
            let mut s = String::new();
            for i in 0..250 {
                s.push_str(&format!("if cmd_{0}; then echo ${{res_{0}}} > /tmp/out_{0}; fi; ", i));
            }
            s.truncate(5000);
            s
        }),
    ];

    let mut group = c.benchmark_group("highlight");
    let mut regions = vec![HighlightRegion { start: 0, end: 0, style: 0 }; 2048];

    for (label, input) in &inputs {
        group.bench_with_input(BenchmarkId::new("parse", label), input, |b, input| {
            b.iter(|| {
                let mut out_len: usize = 0;
                unsafe {
                    znsyn_engine_highlight(
                        engine,
                        input.as_ptr(),
                        input.len(),
                        regions.as_mut_ptr(),
                        regions.len(),
                        &mut out_len,
                    );
                }
            })
        });
    }

    group.finish();

    unsafe {
        znsyn_engine_free(engine);
    }
}

criterion_group!(benches, bench_highlight);
criterion_main!(benches);
