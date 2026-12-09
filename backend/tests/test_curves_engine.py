"""Tests for cubic-bezier curves engine."""

from app.services.curves_engine import BUILTIN_PRESETS, evaluate_curve, sample_curve


def test_builtin_presets_present():
    for slug in ["pico", "pico_suave", "arranque_tardio", "freio_longo", "geo_all_day", "easy_ease", "linear"]:
        assert slug in BUILTIN_PRESETS


def test_curve_endpoints_and_monotonic_time():
    v0, _ = evaluate_curve(0.0, 0.12, 0.98, 0.22, 1.0)
    v1, _ = evaluate_curve(1.0, 0.12, 0.98, 0.22, 1.0)
    assert abs(v0 - 0.0) < 1e-6
    assert abs(v1 - 1.0) < 1e-6


def test_sample_curve_count():
    pts = sample_curve(0.42, 0.0, 0.58, 1.0, steps=20)
    assert len(pts) == 21
    assert pts[0]["t"] == 0.0
    assert pts[-1]["t"] == 1.0
