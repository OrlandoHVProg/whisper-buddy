/// Calculate RMS (Root Mean Square) energy of 16-bit PCM samples.
pub fn calculate_rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }

    let sum_sq: f64 = samples
        .iter()
        .map(|&s| (s as f64) * (s as f64))
        .sum();

    (sum_sq / samples.len() as f64).sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rms_silence() {
        let silence = vec![0i16; 1600];
        let rms = calculate_rms(&silence);
        assert!(rms < 1.0);
    }

    #[test]
    fn test_rms_signal() {
        // Generate a simple signal
        let signal: Vec<i16> = (0..1600).map(|i| ((i % 100) * 100) as i16).collect();
        let rms = calculate_rms(&signal);
        assert!(rms > 0.0);
    }
}
