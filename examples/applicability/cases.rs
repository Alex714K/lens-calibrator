use lens_calibrator::{Geometry, Pair, Size};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Registration,
    Cubic,
    Quintic,
    WeakRadial,
    Translation,
    Scale,
    UnequalSizes,
    UnevenDensity,
    HigherNoise,
    ClusteredOutliers,
    InnerClusteredOutliers,
    CenterOnly,
    MissingSector,
    HorizontalShear,
    VerticalShear,
    Rotation,
    AnisotropicScale,
    Perspective,
    Tangential,
    DisplacedCenter,
    Mixed,
}

pub const FAMILIES: [Family; 21] = [
    Family::Registration,
    Family::Cubic,
    Family::Quintic,
    Family::WeakRadial,
    Family::Translation,
    Family::Scale,
    Family::UnequalSizes,
    Family::UnevenDensity,
    Family::HigherNoise,
    Family::ClusteredOutliers,
    Family::InnerClusteredOutliers,
    Family::CenterOnly,
    Family::MissingSector,
    Family::HorizontalShear,
    Family::VerticalShear,
    Family::Rotation,
    Family::AnisotropicScale,
    Family::Perspective,
    Family::Tangential,
    Family::DisplacedCenter,
    Family::Mixed,
];

impl Family {
    pub fn out_of_family(self) -> bool {
        (self as usize) >= (Self::HorizontalShear as usize)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Level {
    Nominal,
    Weak,
    Moderate,
    Strong,
}

impl Level {
    pub fn amplitude(self) -> f64 {
        match self {
            Self::Nominal => 0.0,
            Self::Weak => 0.12,
            Self::Moderate => 0.85,
            Self::Strong => 2.4,
        }
    }
}

struct Random(u64);

impl Random {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 * (1.0 / (1_u64 << 53) as f64)
    }

    fn between(&mut self, min: f64, max: f64) -> f64 {
        min + (max - min) * self.unit()
    }
}

struct Truth {
    radius_ratio: f64,
    source_center: [f64; 2],
    output_center: [f64; 2],
    output_radius: f64,
    shift: [f64; 2],
    gain: f64,
    cubic: f64,
    quintic: f64,
    family: Family,
    parameter: f64,
}

impl Truth {
    fn output_vector(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [
            (x - self.output_center[0]) / self.output_radius,
            (y - self.output_center[1]) / self.output_radius,
        ]
    }

    fn radial(&self, [x, y]: [f64; 2], [cx, cy]: [f64; 2]) -> [f64; 2] {
        let dx = x - cx;
        let dy = y - cy;
        let radius = dx.hypot(dy);
        let gain = self.cubic * radius.powi(2) + self.quintic * radius.powi(4);
        [self.gain * x + gain * dx, self.gain * y + gain * dy]
    }

    fn deformed(&self, p: [f64; 2], t: f64) -> [f64; 2] {
        if self.family == Family::DisplacedCenter {
            return self.radial(p, [t, -0.61 * t]);
        }
        let [x, y] = self.radial(p, [0.0; 2]);
        match self.family {
            Family::HorizontalShear => [x + t * y, y],
            Family::VerticalShear => [x, y + t * x],
            Family::Rotation => {
                let (sin, cos) = t.sin_cos();
                [cos * x - sin * y, sin * x + cos * y]
            }
            Family::AnisotropicScale => [(1.0 + t) * x, (1.0 - t) * y],
            Family::Perspective => {
                let denominator = 1.0 + t * (0.79 * x - y);
                [x / denominator, y / denominator]
            }
            Family::Tangential => {
                let radius_squared = x * x + y * y;
                [
                    x + t * (1.48 * x * y + radius_squared + 2.0 * x * x),
                    y + t * (2.0 * x * y + 0.74 * (radius_squared + 2.0 * y * y)),
                ]
            }
            Family::Mixed => {
                let denominator = 1.0 + t * (x + 0.59 * y);
                [
                    (x + t * (0.45 * x + 0.57 * y)) / denominator,
                    (y - t * (0.31 * x + 0.45 * y)) / denominator,
                ]
            }
            _ => [x, y],
        }
    }

    fn source_radius(&self) -> f64 {
        self.radius_ratio * self.output_radius
    }

    fn choose_parameter(&mut self, outputs: &[[f64; 2]], amplitude: f64, sign: f64) {
        if amplitude == 0.0 {
            return;
        }
        let points: Vec<_> = outputs
            .iter()
            .map(|&output| {
                let p = self.output_vector(output);
                (p, self.radial(p, [0.0; 2]))
            })
            .collect();
        let mut lower = 0.0;
        let mut upper = 0.7;
        for _ in 0..30 {
            let t = (lower + upper) * 0.5;
            let peak = points
                .iter()
                .map(|&(p, [x, y])| {
                    let [u, v] = self.deformed(p, sign * t);
                    (u - x).hypot(v - y) * self.source_radius()
                })
                .fold(0.0_f64, f64::max);
            if peak < amplitude {
                lower = t;
            } else {
                upper = t;
            }
        }
        self.parameter = sign * (lower + upper) * 0.5;
    }

    fn pair(&self, output: [f64; 2]) -> Pair {
        let [x, y] = self.deformed(self.output_vector(output), self.parameter);
        let radius = self.source_radius();
        Pair {
            output,
            source: [
                self.source_center[0] + self.shift[0] + radius * x,
                self.source_center[1] + self.shift[1] + radius * y,
            ],
        }
    }
}

pub struct Case {
    pub geometry: Geometry,
    pub training: Vec<Pair>,
    pub control: Vec<Pair>,
    pub amplitude_px: f64,
}

fn half_extent(size: Size) -> [f64; 2] {
    [
        f64::from(size.width - 1) * 0.5,
        f64::from(size.height - 1) * 0.5,
    ]
}

fn radius(size: Size) -> f64 {
    f64::from(size.width).hypot(f64::from(size.height)) * 0.5
}

pub fn generate(seed: u64, family: Family, level: Level, replica: usize) -> Case {
    // Separate replica streams. The three strengths use paired noise, geometry and radial truth.
    let mut random = Random(
        seed ^ ((replica as u64 + 1).wrapping_mul(0x59ecbf8628e62c99))
            ^ ((family as u64 + 1).wrapping_mul(0x12cc39a5e6084293)),
    );
    let sign = if replica.is_multiple_of(2) { 1.0 } else { -1.0 };
    let mut dimensions = [(1230, 820), (1020, 1470), (1730, 1030)][replica % 3];
    if family == Family::UnequalSizes {
        dimensions = (1230, 820);
    }
    let output = Size {
        width: dimensions.0,
        height: dimensions.1,
    };
    let source = if family == Family::UnequalSizes {
        Size {
            width: 1490,
            height: 1170,
        }
    } else {
        output
    };
    let [half_width, half_height] = half_extent(output);
    let geometry = Geometry { output, source };
    let radial_order = match family {
        Family::Registration => 0,
        Family::Cubic | Family::WeakRadial => 1,
        Family::DisplacedCenter => 1 + replica % 2,
        Family::Mixed => 2,
        _ if family.out_of_family() => replica % 3,
        _ => 2,
    };
    let cubic = sign
        * if family == Family::WeakRadial {
            let corner_radius = half_width.hypot(half_height) / radius(output);
            random.between(0.09, 0.20) / (radius(source) * corner_radius.powi(3))
        } else if radial_order > 0 {
            random.between(0.013, 0.034)
        } else {
            0.0
        };
    let quintic = if radial_order == 2 {
        -sign * random.between(0.009, 0.015)
    } else {
        0.0
    };
    let plain = matches!(
        family,
        Family::Registration | Family::Cubic | Family::Quintic | Family::WeakRadial
    );
    let shift = if plain || family == Family::Scale {
        [0.0; 2]
    } else {
        let y_sign = if random.unit() < 0.5 { 1.0 } else { -1.0 };
        [
            sign * random.between(3.0, 12.0),
            y_sign * random.between(3.0, 12.0),
        ]
    };
    let mut truth = Truth {
        output_center: half_extent(output),
        source_center: half_extent(source),
        output_radius: radius(output),
        radius_ratio: radius(source) / radius(output),
        shift,
        gain: if plain || family == Family::Translation {
            0.95
        } else {
            random.between(0.91, 0.97)
        },
        cubic,
        quintic,
        family,
        parameter: 0.0,
    };
    let test_positions: Vec<_> = (0..37)
        .flat_map(|y| {
            (0..49).map(move |x| {
                [
                    f64::from(output.width - 1) * f64::from(x) / 48.0,
                    f64::from(output.height - 1) * f64::from(y) / 36.0,
                ]
            })
        })
        .collect();
    truth.choose_parameter(&test_positions, level.amplitude(), sign);
    let parameter = truth.parameter;
    let control: Vec<_> = test_positions.into_iter().map(|p| truth.pair(p)).collect();
    truth.parameter = 0.0;
    let amplitude_px = control
        .iter()
        .map(|pair| {
            let [x, y] = truth.pair(pair.output).source;
            (pair.source[0] - x).hypot(pair.source[1] - y)
        })
        .fold(0.0, f64::max);
    truth.parameter = parameter;
    let noise = if family == Family::HigherNoise {
        0.24
    } else {
        0.06
    };
    let mut training = Vec::new();
    for row in 0..20 {
        for col in 0..28 {
            let u = (f64::from(col) + random.unit()) / 28.0 * 2.0 - 1.0;
            let v = (f64::from(row) + random.unit()) / 20.0 * 2.0 - 1.0;
            if (family == Family::CenterOnly && u.abs().max(v.abs()) > 0.28)
                || (family == Family::MissingSector && u > 0.0 && v < 0.0)
            {
                continue;
            }
            let p = [half_width * (1.0 + u), half_height * (1.0 + v)];
            let mut pair = truth.pair(p);
            pair.source[0] += random.between(-noise, noise);
            pair.source[1] += random.between(-noise, noise);
            training.push(pair);
        }
    }
    match family {
        Family::UnevenDensity => {
            for _ in 0..500 {
                let mut pair = truth.pair([
                    half_width * (1.0 + random.between(-0.15, 0.15)),
                    half_height * (1.0 + random.between(-0.15, 0.15)),
                ]);
                pair.source[0] += random.between(-noise, noise);
                pair.source[1] += random.between(-noise, noise);
                training.push(pair);
            }
        }
        Family::ClusteredOutliers | Family::InnerClusteredOutliers => {
            let inner = if family == Family::ClusteredOutliers {
                0.68
            } else {
                0.48
            };
            for _ in 0..36 {
                let mut pair = truth.pair([
                    half_width * (1.0 + sign * random.between(inner, inner + 0.15)),
                    half_height * (1.0 - sign * random.between(inner, inner + 0.15)),
                ]);
                pair.source[0] += sign * 3.8 + random.between(-noise, noise);
                pair.source[1] += -sign * 2.6 + random.between(-noise, noise);
                training.push(pair);
            }
        }
        _ => {}
    }
    training.retain(|pair| {
        let [x, y] = pair.source;
        (0.0..=f64::from(source.width - 1)).contains(&x)
            && (0.0..=f64::from(source.height - 1)).contains(&y)
    });
    Case {
        geometry,
        training,
        control,
        amplitude_px,
    }
}
