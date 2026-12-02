use fm_modulator::fm_modulate;
use am_modulator::{am_modulate_iq, AmMode};
use sstv_encoder::{encode_sstv, Mode};
use image::{DynamicImage, RgbImage};

#[test]
fn test_fm_modulator_pipeline_execution() {
    let audio_samples = vec![0.0f32, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5];
    let iq = fm_modulate(&audio_samples, 48_000, 288_000, 75_000.0, 0.0);
    assert!(!iq.is_empty());
    // Amplitud envolvente debe ser constante ~1.0
    for (i, q) in &iq {
        let mag = (i * i + q * q).sqrt();
        assert!((mag - 1.0).abs() < 0.01);
    }
}

#[test]
fn test_am_modulator_pipeline_execution() {
    let audio_samples = vec![0.0f32, 0.5, 1.0, 0.5, 0.0, -0.5, -1.0, -0.5];
    let iq_dsb = am_modulate_iq(&audio_samples, 48_000, 288_000, 0.85, AmMode::DsbFc, 0.0);
    assert!(!iq_dsb.is_empty());

    let iq_ssb = am_modulate_iq(&audio_samples, 48_000, 288_000, 1.0, AmMode::SsbUsb, 0.0);
    assert!(!iq_ssb.is_empty());
}

#[test]
fn test_sstv_pipeline_execution() {
    // Imagen mínima de prueba Robot 36 (320x240)
    let img = DynamicImage::ImageRgb8(RgbImage::new(320, 240));
    let samples = encode_sstv(&img, Mode::Robot36, 48_000);
    assert!(samples.is_ok());
    let audio = samples.unwrap();
    assert!(!audio.is_empty());
}

#[test]
fn test_digital_mod_pipeline_execution() {
    use ask_modulator::{modulate_ook, AskConfig};
    use fsk_modulator::{modulate_2fsk, FskConfig};
    use psk_modulator::{modulate_bpsk, modulate_qpsk, PskConfig};

    let bits = vec![1, 0, 1, 0, 1, 1, 0, 0];

    // OOK
    let ook_cfg = AskConfig::default();
    let iq_ook = modulate_ook(&bits, &ook_cfg);
    assert!(!iq_ook.is_empty());

    // FSK
    let fsk_cfg = FskConfig::default();
    let iq_fsk = modulate_2fsk(&bits, &fsk_cfg);
    assert!(!iq_fsk.is_empty());

    // BPSK
    let bpsk_cfg = PskConfig::default();
    let iq_bpsk = modulate_bpsk(&bits, &bpsk_cfg);
    assert!(!iq_bpsk.is_empty());

    // QPSK
    let iq_qpsk = modulate_qpsk(&bits, &bpsk_cfg);
    assert!(!iq_qpsk.is_empty());
}

#[test]
fn test_cw_modulator_pipeline_execution() {
    use cw_modulator::{generate_cw_audio, generate_cw_iq, CwConfig};

    let cfg = CwConfig::default();
    let audio = generate_cw_audio("CQ CQ", &cfg);
    assert!(!audio.is_empty());

    let iq = generate_cw_iq("CQ CQ", &cfg);
    assert!(!iq.is_empty());
}

#[test]
fn test_signal_generator_pipeline_execution() {
    use signal_generator::{generate_chirp_iq, generate_sine_iq, generate_square_iq, WaveformConfig};

    let cfg = WaveformConfig::default();
    let iq_sine = generate_sine_iq(&cfg);
    assert!(!iq_sine.is_empty());

    let iq_square = generate_square_iq(&cfg);
    assert!(!iq_square.is_empty());

    let iq_chirp = generate_chirp_iq(100.0, 1000.0, 0.1, 48000, 1.0);
    assert!(!iq_chirp.is_empty());
}
