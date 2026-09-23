use super::*;

#[test]
fn emits_vector_add_with_scalar_tail_and_recoverable_errors() {
    let ir = compile_module_to_ir(
        r#"
        import * as simd from "tyrus:simd";
        import { SimdError } from "tyrus:simd";

        function addValues(left: f32[], right: f32[]): Result<f32[], SimdError> {
            return simd.add(left, right);
        }
        "#,
        "simd-array-add",
    );

    assert!(ir.contains("fadd <4 x float>"));
    assert!(ir.contains("fadd float"));
    assert!(ir.contains("ERR_SIMD_LENGTH_MISMATCH"));
    assert!(ir.contains("ERR_SIMD_OUT_OF_MEMORY"));
}
