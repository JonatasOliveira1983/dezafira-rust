"""Cubic-Bezier motion curves engine (Value Graph & Speed Graph)."""

from dataclasses import dataclass
from typing import Dict, List, Tuple


@dataclass(frozen=True)
class CurvePreset:
    """Definition of a cubic-bezier motion curve."""

    slug: str
    name: str
    description: str
    p1x: float
    p1y: float
    p2x: float
    p2y: float
    graph_mode: str = "speed"


BUILTIN_PRESETS: Dict[str, CurvePreset] = {
    "pico": CurvePreset(
        slug="pico",
        name="Pico",
        description="Pico rápido de velocidade no início com desaceleração suave até o final.",
        p1x=0.12,
        p1y=0.98,
        p2x=0.22,
        p2y=1.0,
    ),
    "pico_suave": CurvePreset(
        slug="pico_suave",
        name="Pico suave",
        description="Aceleração orgânica equilibrada com pico arredondado.",
        p1x=0.22,
        p1y=0.92,
        p2x=0.36,
        p2y=1.0,
    ),
    "arranque_tardio": CurvePreset(
        slug="arranque_tardio",
        name="Arranque tardio",
        description="Começa devagar criando tensão e dispara no segundo tempo.",
        p1x=0.72,
        p1y=0.0,
        p2x=0.35,
        p2y=1.0,
    ),
    "freio_longo": CurvePreset(
        slug="freio_longo",
        name="Freio longo",
        description="Entrada instantânea e assentamento cinematográfico prolongado.",
        p1x=0.08,
        p1y=0.95,
        p2x=0.18,
        p2y=1.0,
    ),
    "geo_all_day": CurvePreset(
        slug="geo_all_day",
        name="Geo All Day",
        description="Curva em S agressiva estilo motion graphics profissional.",
        p1x=0.65,
        p1y=0.0,
        p2x=0.15,
        p2y=1.0,
    ),
    "easy_ease": CurvePreset(
        slug="easy_ease",
        name="Easy Ease",
        description="Curva clássica suave de entrada e saída (After Effects).",
        p1x=0.42,
        p1y=0.0,
        p2x=0.58,
        p2y=1.0,
    ),
    "linear": CurvePreset(
        slug="linear",
        name="Linear",
        description="Velocidade constante sem aceleração.",
        p1x=0.0,
        p1y=0.0,
        p2x=1.0,
        p2y=1.0,
        graph_mode="value",
    ),
}


def _bezier_coord(u: float, p1: float, p2: float) -> float:
    """Evaluate 1D cubic bezier with P0=0 and P3=1."""
    inv = 1.0 - u
    return 3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u


def _bezier_derivative(u: float, p1: float, p2: float) -> float:
    """Evaluate 1D cubic bezier derivative d/du with P0=0 and P3=1."""
    inv = 1.0 - u
    return 3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)


def solve_u_for_x(t: float, p1x: float, p2x: float) -> float:
    """Solve x(u) = t for u in [0, 1] using Newton-Raphson with bisection fallback."""
    if t <= 0.0:
        return 0.0
    if t >= 1.0:
        return 1.0

    u = t
    for _ in range(8):
        err = _bezier_coord(u, p1x, p2x) - t
        if abs(err) < 1e-6:
            return u
        deriv = _bezier_derivative(u, p1x, p2x)
        if abs(deriv) < 1e-6:
            break
        u -= err / deriv
        if u < 0.0 or u > 1.0:
            break

    lo, hi = 0.0, 1.0
    u = t
    for _ in range(24):
        x = _bezier_coord(u, p1x, p2x)
        if abs(x - t) < 1e-6:
            return u
        if x < t:
            lo = u
        else:
            hi = u
        u = 0.5 * (lo + hi)
    return u


def evaluate_curve(t: float, p1x: float, p1y: float, p2x: float, p2y: float) -> Tuple[float, float]:
    """Return (value, speed) at normalized time t in [0, 1]."""
    t_clamped = max(0.0, min(1.0, t))
    u = solve_u_for_x(t_clamped, p1x, p2x)
    value = _bezier_coord(u, p1y, p2y)
    dx = _bezier_derivative(u, p1x, p2x)
    dy = _bezier_derivative(u, p1y, p2y)
    speed = (dy / dx) if abs(dx) > 1e-5 else 0.0
    return value, speed


def get_preset_points(slug: str, custom_presets: Dict[str, CurvePreset] | None = None) -> CurvePreset:
    """Resolve preset by slug, falling back to 'pico' if unknown."""
    if custom_presets and slug in custom_presets:
        return custom_presets[slug]
    return BUILTIN_PRESETS.get(slug, BUILTIN_PRESETS["pico"])


def sample_curve(
    p1x: float,
    p1y: float,
    p2x: float,
    p2y: float,
    steps: int = 60,
) -> List[Dict[str, float]]:
    """Sample value and normalized speed across [0, 1] for UI plotting and animation."""
    points = []
    for i in range(steps + 1):
        t = i / steps
        val, spd = evaluate_curve(t, p1x, p1y, p2x, p2y)
        points.append({"t": round(t, 4), "value": round(val, 5), "speed": round(spd, 5)})
    return points
