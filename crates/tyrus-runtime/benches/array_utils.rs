use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use std::hint::black_box;
use std::ptr;
use tyrus_runtime::{tyrus_array_unique_values, TyrusArray};

fn unique_benchmark(c: &mut Criterion) {
    let mut group = c.benchmark_group("array_utils");
    for size in [32_usize, 1024, 16_384] {
        let values = (0..size)
            .map(|value| (value % 257) as i32)
            .collect::<Vec<_>>();
        let input = TyrusArray {
            data: values.as_ptr() as *mut u8,
            length: values.len(),
            capacity: values.len(),
        };
        group.bench_with_input(
            BenchmarkId::new("unique_values", size),
            &input,
            |bench, input| {
                bench.iter(|| unsafe {
                    let mut output = TyrusArray {
                        data: ptr::null_mut(),
                        length: 0,
                        capacity: 0,
                    };
                    let status = tyrus_array_unique_values(
                        black_box(input),
                        &mut output,
                        std::mem::size_of::<i32>(),
                        0,
                    );
                    assert_eq!(status, 0);
                    libc::free(output.data.cast());
                });
            },
        );
    }
    group.finish();
}

criterion_group!(benches, unique_benchmark);
criterion_main!(benches);
