```tyrus
import * as simd from "tyrus:simd";
import { SimdError } from "tyrus:simd";

const left: f32[] = [1.0, 2.0, 3.0, 4.0, 5.0];
const right: f32[] = [10.0, 20.0, 30.0, 40.0, 50.0];
const result: Result<f32[], SimdError> = simd.add(left, right);

match (result) {
    Ok(values) => { console.log(values); }
    Err(error) => { console.error(error.code, error.message); }
}
```

The same operation accepts integer arrays. Unsigned addition wraps at the element width:

```tyrus
const unsignedLeft: u8[] = [255; 5];
const unsignedRight: u8[] = [1; 5];
const unsignedResult: Result<u8[], SimdError> = simd.add(unsignedLeft, unsignedRight);

match (unsignedResult) {
    Ok(values) => { console.log(values); }
    Err(error) => { console.error(error.code, error.message); }
}
```
