use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CurvePreset {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub p1x: f64,
    pub p1y: f64,
    pub p2x: f64,
    pub p2y: f64,
    pub graph_mode: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CurveSample {
    pub t: f64,
    pub value: f64,
    pub speed: f64,
}

pub fn builtin_presets() -> Vec<CurvePreset> {
    vec![
        CurvePreset {
            slug: "pico".to_string(),
            name: "Pico".to_string(),
            description: "Pico rápido de velocidade no início com desaceleração suave até o final.".to_string(),
            p1x: 0.12,
            p1y: 0.98,
            p2x: 0.22,
            p2y: 1.0,
            graph_mode: "speed".to_string(),
        },
        CurvePreset {
            slug: "pico_suave".to_string(),
            name: "Pico suave".to_string(),
            description: "Aceleração orgânica equilibrada com pico arredondado.".to_string(),
            p1x: 0.22,
            p1y: 0.92,
            p2x: 0.36,
            p2y: 1.0,
            graph_mode: "speed".to_string(),
        },
        CurvePreset {
            slug: "arranque_tardio".to_string(),
            name: "Arranque tardio".to_string(),
            description: "Começa devagar criando tensão e dispara no segundo tempo.".to_string(),
            p1x: 0.72,
            p1y: 0.0,
            p2x: 0.35,
            p2y: 1.0,
            graph_mode: "speed".to_string(),
        },
        CurvePreset {
            slug: "freio_longo".to_string(),
            name: "Freio longo".to_string(),
            description: "Entrada instantânea e assentamento cinematográfico prolongado.".to_string(),
            p1x: 0.08,
            p1y: 0.95,
            p2x: 0.18,
            p2y: 1.0,
            graph_mode: "speed".to_string(),
        },
        CurvePreset {
            slug: "geo_all_day".to_string(),
            name: "Geo All Day".to_string(),
            description: "Curva em S agressiva estilo motion graphics profissional.".to_string(),
            p1x: 0.65,
            p1y: 0.0,
            p2x: 0.15,
            p2y: 1.0,
            graph_mode: "speed".to_string(),
        },
        CurvePreset {
            slug: "easy_ease".to_string(),
            name: "Easy Ease".to_string(),
            description: "Curva clássica suave de entrada e saída (After Effects).".to_string(),
            p1x: 0.42,
            p1y: 0.0,
            p2x: 0.58,
            p2y: 1.0,
            graph_mode: "speed".to_string(),
        },
        CurvePreset {
            slug: "linear".to_string(),
            name: "Linear".to_string(),
            description: "Velocidade constante sem aceleração.".to_string(),
            p1x: 0.0,
            p1y: 0.0,
            p2x: 1.0,
            p2y: 1.0,
            graph_mode: "value".to_string(),
        },
    ]
}

#[inline]
fn bezier_coord(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

#[inline]
fn bezier_derivative(u: f64, p1: f64, p2: f64) -> f64 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

pub fn solve_u_for_x(t: f64, p1x: f64, p2x: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }

    let mut u = t;
    for _ in 0..8 {
        let err = bezier_coord(u, p1x, p2x) - t;
        if err.abs() < 1e-6 {
            return u;
        }
        let deriv = bezier_derivative(u, p1x, p2x);
        if deriv.abs() < 1e-6 {
            break;
        }
        u -= err / deriv;
        if !(0.0..=1.0).contains(&u) {
            break;
        }
    }

    let (mut lo, mut hi) = (0.0, 1.0);
    u = t;
    for _ in 0..24 {
        let x = bezier_coord(u, p1x, p2x);
        if (x - t).abs() < 1e-6 {
            return u;
        }
        if x < t {
            lo = u;
        } else {
            hi = u;
        }
        u = 0.5 * (lo + hi);
    }
    u
}

pub fn evaluate_curve(t: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> (f64, f64) {
    let t_clamped = t.clamp(0.0, 1.0);
    let u = solve_u_for_x(t_clamped, p1x, p2x);
    let value = bezier_coord(u, p1y, p2y);
    let dx = bezier_derivative(u, p1x, p2x);
    let dy = bezier_derivative(u, p1y, p2y);
    let speed = if dx.abs() > 1e-5 { dy / dx } else { 0.0 };
    (value, speed)
}

pub fn get_preset_points(slug: &str) -> CurvePreset {
    let presets = builtin_presets();
    presets
        .iter()
        .find(|p| p.slug == slug)
        .cloned()
        .unwrap_or_else(|| presets[0].clone())
}

fn round_to(val: f64, decimals: i32) -> f64 {
    let factor = 10f64.powi(decimals);
    (val * factor).round() / factor
}

pub fn sample_curve(p1x: f64, p1y: f64, p2x: f64, p2y: f64, steps: usize) -> Vec<CurveSample> {
    let steps = steps.max(1);
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            let (val, spd) = evaluate_curve(t, p1x, p1y, p2x, p2y);
            CurveSample {
                t: round_to(t, 4),
                value: round_to(val, 5),
                speed: round_to(spd, 5),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_builtin_presets_present() {
        let slugs: Vec<String> = builtin_presets().into_iter().map(|p| p.slug).collect();
        for expected in [
            "pico",
            "pico_suave",
            "arranque_tardio",
            "freio_longo",
            "geo_all_day",
            "easy_ease",
            "linear",
        ] {
            assert!(slugs.contains(&expected.to_string()));
        }
    }

    #[test]
    fn test_curve_endpoints_and_monotonic_time() {
        let (v0, _) = evaluate_curve(0.0, 0.12, 0.98, 0.22, 1.0);
        let (v1, _) = evaluate_curve(1.0, 0.12, 0.98, 0.22, 1.0);
        assert!((v0 - 0.0).abs() < 1e-6);
        assert!((v1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_sample_curve_count() {
        let pts = sample_curve(0.42, 0.0, 0.58, 1.0, 20);
        assert_eq!(pts.len(), 21);
        assert_eq!(pts[0].t, 0.0);
        assert_eq!(pts[20].t, 1.0);
    }
}
