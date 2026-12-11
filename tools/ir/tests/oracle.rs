use jb_check::total::{int_div, int_mod, int_neg};

#[test]
fn checked_integer_oracle() {
    assert_eq!(int_div(1, 0), Err("JB5003"));
    assert_eq!(int_div(i64::MIN, -1), Err("JB5001"));
    assert_eq!(int_mod(i64::MIN, -1), Ok(0));
    assert_eq!(int_mod(1, 0), Err("JB5003"));
    assert_eq!(int_neg(i64::MIN), Err("JB5001"));
}
