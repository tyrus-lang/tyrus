#[kani::proof]
fn signed_add_sign_check_matches_i8_range_overflow() {
    let left: i8 = kani::any();
    let right: i8 = kani::any();
    let wrapped = left.wrapping_add(right);
    let predicted = (left < 0) == (right < 0) && (left < 0) != (wrapped < 0);
    let exact = i16::from(left) + i16::from(right);
    assert_eq!(
        predicted,
        exact < i16::from(i8::MIN) || exact > i16::from(i8::MAX)
    );
}

#[kani::proof]
fn signed_sub_sign_check_matches_i8_range_overflow() {
    let left: i8 = kani::any();
    let right: i8 = kani::any();
    let wrapped = left.wrapping_sub(right);
    let predicted = (left < 0) != (right < 0) && (left < 0) != (wrapped < 0);
    let exact = i16::from(left) - i16::from(right);
    assert_eq!(
        predicted,
        exact < i16::from(i8::MIN) || exact > i16::from(i8::MAX)
    );
}

#[kani::proof]
fn widened_product_check_matches_i8_range_overflow() {
    let left: i8 = kani::any();
    let right: i8 = kani::any();
    let exact = i16::from(left) * i16::from(right);
    let wrapped = left.wrapping_mul(right);
    let predicted = exact != i16::from(wrapped);
    assert_eq!(
        predicted,
        exact < i16::from(i8::MIN) || exact > i16::from(i8::MAX)
    );
}
