//! Shared pure validators used by semantic analysis and the native runtime.

pub fn is_email(value: &str) -> bool {
    if value.is_empty()
        || value
            .bytes()
            .any(|byte| byte.is_ascii_whitespace() || byte.is_ascii_control())
        || value.matches('@').count() != 1
    {
        return false;
    }
    let (local, domain) = value.split_once('@').unwrap();
    if local.is_empty()
        || domain.is_empty()
        || local.starts_with('.')
        || local.ends_with('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || local.contains("..")
        || domain.contains("..")
        || !domain.contains('.')
    {
        return false;
    }
    if !local.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
    }) {
        return false;
    }
    let mut labels = domain.split('.');
    let Some(tld) = labels.next_back() else {
        return false;
    };
    if tld.len() < 2 {
        return false;
    }
    domain.split('.').all(|label| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    })
}

pub fn is_cep(value: &str) -> bool {
    has_ascii_digits(value, 8)
        || (value.len() == 9
            && has_ascii_digits(&value[..5], 5)
            && &value[5..6] == "-"
            && has_ascii_digits(&value[6..], 3))
}

pub fn is_cpf(value: &str) -> bool {
    let Some(digits) = normalize_cpf(value) else {
        return false;
    };
    if digits.windows(2).all(|window| window[0] == window[1]) {
        return false;
    }
    let first = cpf_check_digit(&digits[..9], 10);
    let second = cpf_check_digit(&digits[..10], 11);
    digits[9] == first && digits[10] == second
}

pub fn is_cnpj(value: &str) -> bool {
    let Some(chars) = normalize_cnpj(value) else {
        return false;
    };
    let first = cnpj_check_digit(&chars[..12], &[5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    let mut second_input = chars[..12].to_vec();
    second_input.push((first + b'0') as char);
    let second = cnpj_check_digit(&second_input, &[6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2]);
    cnpj_digit_value(chars[12]) == Some(first) && cnpj_digit_value(chars[13]) == Some(second)
}

fn has_ascii_digits(value: &str, count: usize) -> bool {
    value.len() == count && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn normalize_cpf(value: &str) -> Option<Vec<u8>> {
    let bytes = value.as_bytes();
    if bytes.len() == 11 && bytes.iter().all(u8::is_ascii_digit) {
        return Some(bytes.iter().map(|byte| byte - b'0').collect());
    }
    if bytes.len() == 14
        && bytes[3] == b'.'
        && bytes[7] == b'.'
        && bytes[11] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| matches!(index, 3 | 7 | 11) || byte.is_ascii_digit())
    {
        return Some(
            bytes
                .iter()
                .filter(|byte| byte.is_ascii_digit())
                .map(|byte| byte - b'0')
                .collect(),
        );
    }
    None
}

fn cpf_check_digit(digits: &[u8], first_weight: u8) -> u8 {
    let sum: u32 = digits
        .iter()
        .enumerate()
        .map(|(index, digit)| u32::from(*digit) * u32::from(first_weight - index as u8))
        .sum();
    let remainder = sum % 11;
    if remainder < 2 {
        0
    } else {
        (11 - remainder) as u8
    }
}

fn normalize_cnpj(value: &str) -> Option<Vec<char>> {
    let bytes = value.as_bytes();
    let raw = if bytes.len() == 14 {
        if !bytes[..12].iter().all(u8::is_ascii_alphanumeric)
            || !bytes[12..].iter().all(u8::is_ascii_digit)
        {
            return None;
        }
        value.to_string()
    } else if bytes.len() == 18
        && bytes[2] == b'.'
        && bytes[6] == b'.'
        && bytes[10] == b'/'
        && bytes[15] == b'-'
    {
        let mut raw = String::with_capacity(14);
        for (index, byte) in bytes.iter().enumerate() {
            if matches!(index, 2 | 6 | 10 | 15) {
                continue;
            }
            if raw.len() < 12 {
                if !byte.is_ascii_alphanumeric() {
                    return None;
                }
            } else if !byte.is_ascii_digit() {
                return None;
            }
            raw.push(*byte as char);
        }
        raw
    } else {
        return None;
    };
    Some(
        raw.chars()
            .map(|character| character.to_ascii_uppercase())
            .collect(),
    )
}

fn cnpj_check_digit(chars: &[char], weights: &[u8]) -> u8 {
    let sum: u32 = chars
        .iter()
        .zip(weights)
        .map(|(character, weight)| u32::from(cnpj_base_value(*character)) * u32::from(*weight))
        .sum();
    let remainder = sum % 11;
    if remainder < 2 {
        0
    } else {
        (11 - remainder) as u8
    }
}

fn cnpj_base_value(character: char) -> u8 {
    character as u8 - b'0'
}

fn cnpj_digit_value(character: char) -> Option<u8> {
    character.to_digit(10).map(|value| value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_email_addresses() {
        assert!(is_email("hello@example.com"));
        assert!(is_email("hello.user+tag@example.co"));
        assert!(!is_email("hello@example"));
        assert!(!is_email("hello@@example.com"));
        assert!(!is_email(".hello@example.com"));
        assert!(!is_email("hello@example..com"));
    }

    #[test]
    fn validates_brazilian_postal_codes() {
        assert!(is_cep("01001000"));
        assert!(is_cep("01001-000"));
        assert!(!is_cep("0100-1000"));
        assert!(!is_cep("01001-00A"));
    }

    #[test]
    fn validates_brazilian_cpf_values() {
        assert!(is_cpf("529.982.247-25"));
        assert!(is_cpf("52998224725"));
        assert!(!is_cpf("529.982.247-26"));
        assert!(!is_cpf("111.111.111-11"));
    }

    #[test]
    fn validates_brazilian_cnpj_values() {
        assert!(is_cnpj("11.222.333/0001-81"));
        assert!(is_cnpj("11222333000181"));
        assert!(is_cnpj("AB.CDE.F12/3456-80"));
        assert!(is_cnpj("ABCDEF12345680"));
        assert!(!is_cnpj("AB.CDE.F12/3456-81"));
        assert!(!is_cnpj("AB.CDE.F12/3456-AA"));
    }
}
