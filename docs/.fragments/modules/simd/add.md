```tyrus
import { simdAdd, SimdError } from "tyrus:simd";

const left: f32[] = [1.0, 2.0, 3.0, 4.0, 5.0];
const right: f32[] = [10.0, 20.0, 30.0, 40.0, 50.0];
const result: Result<f32[], SimdError> = simdAdd(left, right);

match (result) {
    Ok(values) => {
        print(values); // [11.0, 22.0, 33.0, 44.0, 55.0]
    }
    Err(error) => {
        printError(error.code, error.message); // ERR_SIMD_OUT_OF_MEMORY simdAdd could not allocate its result array
    }
}
```

The same operation accepts integer arrays. Unsigned addition wraps at the element width:

```tyrus
const unsignedLeft: u8[] = [255; 5];
const unsignedRight: u8[] = [1; 5];
const unsignedResult: Result<u8[], SimdError> = simdAdd(unsignedLeft, unsignedRight);

match (unsignedResult) {
    Ok(values) => {
        print(values); // [0, 0, 0, 0, 0]
    }
    Err(error) => {
        printError(error.code, error.message); // ERR_SIMD_OUT_OF_MEMORY simdAdd could not allocate its result array
    }
}
```
