use lens_calibrator::{Geometry, Options, Order, Pair, Size, fit};
use std::{
    error::Error,
    f64::consts::TAU,
    fs::File,
    io::{BufWriter, Write},
};

struct Random(u64);
impl Random {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn signed(&mut self) -> f64 {
        2. * self.unit() - 1.
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
    fn noise(&mut self, blind: bool) -> f64 {
        if blind {
            self.signed() * 3_f64.sqrt()
        } else {
            (-2. * (1. - self.unit()).ln()).sqrt() * (TAU * self.unit()).cos()
        }
    }
}

fn tail(values: &mut [f64]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    values[(values.len() * 95).div_ceil(100) - 1]
}

// Normal equations for the analytic projection only. The radial displacement
// at r=1 is in source pixels. Symmetry removes both intercepts.
fn residual(size: Size, power: i32) -> f64 {
    let w = size.width as f64;
    let h = size.height as f64;
    let mut moments = [0.; 6];
    let mut grid = Vec::new();
    for i in 0..40 {
        for j in 0..40 {
            let x = (i as f64 - 19.5) * w / 20.;
            let y = (j as f64 - 19.5) * h / 20.;
            let u = (x * x + y * y) / (w * w + h * h);
            grid.push(u);
            for (k, m) in moments.iter_mut().enumerate() {
                *m += u.powi(k as i32);
            }
        }
    }
    let [_, a, b, c, d, _] = moments;
    let slope = if power == 1 {
        0.
    } else {
        (a * d - b * c) / (a * c - b * b)
    };
    let intercept = (moments[power as usize + 1] - b * slope) / a;
    for u in &mut grid {
        *u = u.sqrt() * (u.powi(power) - intercept - slope * *u).abs();
    }
    tail(&mut grid)
}

struct Scene {
    geo: Geometry,
    order: Order,
    scale: f64,
    b: f64,
    g: f64,
    shift: [f64; 2],
    shear: f64,
}

impl Scene {
    fn new(r: &mut Random, series: usize, blind: bool) -> Self {
        let (mut w, mut h) = match (blind, r.pick(2)) {
            (false, 0) => (1500, 1000),
            (false, _) => (1200, 900),
            (true, 0) => (1920, 1080),
            (true, _) => (1600, 1280),
        };
        if r.pick(2) == 0 {
            std::mem::swap(&mut w, &mut h);
        }
        let output = Size {
            width: w,
            height: h,
        };
        let resize = if r.pick(2) == 0 { 3 } else { 5 };
        let source = Size {
            width: w * resize / 4,
            height: h * resize / 4,
        };
        let order = match series {
            0..=2 => series,
            4 => 1 + r.pick(2),
            _ => r.pick(3),
        };
        let strength = if series == 4 {
            0.10 + 0.25 * r.unit()
        } else {
            0.75 + 1.25 * r.unit()
        };
        let signed = if r.pick(2) == 0 { strength } else { -strength };
        let (order, b, g) = match order {
            0 => (Order::Registration, 0., 0.),
            1 => (Order::Cubic, signed / residual(output, 1), 0.),
            _ => (
                Order::Quintic,
                12. * r.signed(),
                signed / residual(output, 2),
            ),
        };
        let scale = if blind {
            0.80 + 0.05 * r.signed()
        } else {
            0.85 + 0.03 * r.signed()
        };
        Self {
            geo: Geometry { output, source },
            order,
            scale,
            b,
            g,
            shift: [3. * r.signed(), 3. * r.signed()],
            shear: if series == 7 { 1. } else { 0. },
        }
    }

    // x,y are fractions of the distance between first and last pixel centres.
    fn pair(&self, x: f64, y: f64) -> Pair {
        let Size { width, height } = self.geo.output;
        let (w, h) = (width as f64, height as f64);
        let (dx, dy) = ((x - 0.5) * (w - 1.), (y - 0.5) * (h - 1.));
        let u = 4. * (dx * dx + dy * dy) / (w * w + h * h);
        let source = self.geo.source;
        let zoom = source.width as f64 / w;
        let factor = self.scale * zoom + 2. * (self.b * u + self.g * u * u) / w.hypot(h);
        Pair {
            output: [x * (w - 1.), y * (h - 1.)],
            source: [
                (source.width as f64 - 1.) / 2.
                    + self.shift[0]
                    + dx * factor
                    + self.shear * (2. * y - 1.),
                (source.height as f64 - 1.) / 2. + self.shift[1] + dy * factor,
            ],
        }
    }

    fn training(&self, r: &mut Random, series: usize, blind: bool) -> Vec<Pair> {
        let (nx, ny) = if r.pick(2) == 0 { (16, 12) } else { (24, 16) };
        let cluster = if r.pick(2) == 0 { 64 } else { 0 };
        let sigma = if series == 5 {
            0.2
        } else {
            [0., 0.05, 0.10][r.pick(3)]
        };
        let out = if series == 5 {
            0.08
        } else {
            0.02 * r.pick(2) as f64
        };
        let mask = if series == 3 { r.pick(6) } else { 6 };
        let mut points = Vec::new();
        let mut local = 0;
        for index in 0..nx * ny + cluster {
            let jitter = if blind { 0.46 } else { 0.35 };
            let (x, y) = if index < nx * ny {
                (
                    ((index % nx) as f64 + 0.5 + jitter * r.signed()) / nx as f64,
                    ((index / nx) as f64 + 0.5 + jitter * r.signed()) / ny as f64,
                )
            } else {
                let c = if blind { 0.72 } else { 0.5 };
                (c + 0.04 * r.signed(), c + 0.04 * r.signed())
            };
            let mut p = self.pair(x, y);
            let w = self.geo.output.width as f64;
            let h = self.geo.output.height as f64;
            let radius = ((x - 0.5) * (w - 1.)).hypot((y - 0.5) * (h - 1.)) * 2. / w.hypot(h);
            let corner = x < 0.5 && y < 0.5 && radius >= 0.75;
            if match mask {
                0 => radius < 0.35,
                1 => (radius - 0.55).abs() > 0.04,
                2 => radius >= 0.70,
                3 => corner,
                4 => (x - 0.5).abs() > 0.06,
                _ => false,
            } {
                continue;
            }
            for v in &mut p.source {
                *v += sigma * r.noise(blind);
            }
            if r.unit() < out {
                let (sin, cos) = (TAU * r.unit()).sin_cos();
                let length = 2. + 8. * r.unit();
                p.source[0] += length * cos;
                p.source[1] += length * sin;
            }
            if corner && mask == 5 {
                p.source[0] += 8.;
            }
            if corner && series == 6 {
                if local % 5 < 2 {
                    p.source[0] += 4.;
                }
                local += 1;
            }
            points.push(p);
        }
        points
    }
}

#[derive(Default)]
struct Stats {
    n: usize,
    refused: usize,
    over: usize,
    under: usize,
    miss: usize,
    worst: f64,
    maximum: f64,
}

impl Stats {
    fn record(
        &mut self,
        scene: &Scene,
        points: &[Pair],
        options: Options,
        log: &mut impl Write,
    ) -> Result<(), Box<dyn Error>> {
        let s = scene.geo.source;
        let radius = (s.width as f64).hypot(s.height as f64) / 2.;
        if scene.scale * radius <= 3. * scene.b.abs() + 5. * scene.g.abs()
            || points.iter().any(|p| {
                !(0.0..=s.width as f64 - 1.).contains(&p.source[0])
                    || !(0.0..=s.height as f64 - 1.).contains(&p.source[1])
            })
        {
            return Err("invalid synthetic truth or source".into());
        }
        self.n += 1;
        write!(log, "{:?},{},", scene.order, points.len())?;
        let f = match fit(scene.geo, points, options) {
            Ok(f) => f,
            Err(e) => {
                self.refused += 1;
                // Keep the outcome column scalar even for errors carrying field metrics.
                if matches!(e, lens_calibrator::Error::ModelMismatch(_)) {
                    writeln!(log, "ModelMismatch,,")?;
                } else {
                    writeln!(log, "{e:?},,")?;
                }
                return Ok(());
            }
        };
        self.over += usize::from(f.order > scene.order);
        self.under += usize::from(f.order < scene.order);
        let mut errors = Vec::with_capacity(65 * 65);
        for i in 0..=64 {
            for j in 0..=64 {
                let p = scene.pair(i as f64 / 64., j as f64 / 64.);
                let [x, y] = f.model.map(scene.geo, p.output)?;
                errors.push((x - p.source[0]).hypot(y - p.source[1]));
            }
        }
        let p95 = tail(&mut errors);
        let max = errors[errors.len() - 1];
        self.miss += usize::from(p95 > 0.25 || max > 0.5);
        self.worst = self.worst.max(p95);
        self.maximum = self.maximum.max(max);
        writeln!(log, "{:?},{p95},{max}", f.order)?;
        Ok(())
    }
    fn report(&self, name: &str, series: usize) {
        println!(
            "{name} {series} {} {} {} {} {} {:.6} {:.6}",
            self.n, self.refused, self.over, self.under, self.miss, self.worst, self.maximum
        );
    }
}

fn masks(
    grid: [usize; 4],
    options: Options,
    log: &mut impl Write,
    name: &str,
) -> Result<(), Box<dyn Error>> {
    let [nx, ny, k, step] = grid;
    let mut scene = Scene::new(&mut Random(301), 1, false);
    scene.geo = Geometry {
        output: Size {
            width: 1500,
            height: 1000,
        },
        source: Size {
            width: 1500,
            height: 1000,
        },
    };
    for count in 1..=2 {
        let mut stats = Stats::default();
        for i in 0..k {
            for j in if count == 1 { i..i + 1 } else { i + 1..k } {
                let mut points = Vec::new();
                for row in 0..72 {
                    for col in 0..72 {
                        let label = (col * nx / 72 + step * (row * ny / 72)) % k;
                        if label != i && label != j {
                            points.push(
                                scene.pair((col as f64 + 0.5) / 72., (row as f64 + 0.5) / 72.),
                            );
                        }
                    }
                }
                write!(log, "{},{i}-{j},", 7 + count)?;
                stats.record(&scene, &points, options, log)?;
            }
        }
        stats.report(name, 7 + count);
    }
    Ok(())
}

pub fn run(phase: &str, partition: &str, grid: [usize; 4]) -> Result<(), Box<dyn Error>> {
    let blind = phase == "final";
    let base = Options::default();
    let prior = Options {
        min_gain_px: 0.05,
        min_relative_gain: 0.10,
        tolerance_px: 0.50,
        min_consensus: 0.90,
        ..base
    };
    let mut settings = vec![(partition, base)];
    if partition == "prior" {
        settings = vec![
            ("prior", prior),
            (
                "strict",
                Options {
                    min_gain_px: 0.08,
                    min_relative_gain: 0.15,
                    tolerance_px: 0.40,
                    min_consensus: 0.95,
                    ..base
                },
            ),
            (
                "loose",
                Options {
                    min_gain_px: 0.03,
                    min_relative_gain: 0.05,
                    min_consensus: 0.85,
                    ..prior
                },
            ),
        ];
    } else if partition == "base" && !blind {
        settings.extend([
            (
                "A",
                Options {
                    min_gain_px: 0.05,
                    ..base
                },
            ),
            (
                "B",
                Options {
                    min_relative_gain: 0.10,
                    ..base
                },
            ),
            (
                "T",
                Options {
                    tolerance_px: 0.50,
                    ..base
                },
            ),
            (
                "F",
                Options {
                    min_consensus: 0.90,
                    ..base
                },
            ),
            ("joint", prior),
        ]);
    }
    for (name, options) in settings {
        let mut log = BufWriter::new(File::create(format!(
            "target/validation/{phase}-{name}.csv"
        ))?);
        writeln!(log, "series,seed_or_mask,truth,n,result,p95,max")?;
        for series in 0..8 {
            let mut stats = Stats::default();
            let trials = match (blind, series < 4) {
                (true, true) => 300,
                (false, false) => 15,
                _ => 60,
            };
            for i in 0..trials {
                let seed = if blind { 2_000_000 } else { 1_000_000 } + 10000 * series + i;
                let mut rng = Random(seed as u64);
                let scene = Scene::new(&mut rng, series, blind);
                let points = scene.training(&mut rng, series, blind);
                write!(log, "{series},{seed},")?;
                stats.record(&scene, &points, options, &mut log)?;
            }
            stats.report(name, series);
        }
        masks(grid, options, &mut log, name)?;
        log.flush()?;
    }
    Ok(())
}
