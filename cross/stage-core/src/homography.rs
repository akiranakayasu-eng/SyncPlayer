use crate::model::P2;

/// Projective map from the unit square to a quad (TL, TR, BR, BL).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography {
    a: f64, b: f64, c: f64, d: f64, e: f64, f: f64, g: f64, h: f64,
}

impl Homography {
    pub fn new(q: &[P2; 4]) -> Homography {
        let (x0, y0, x1, y1, x2, y2, x3, y3) = (q[0].x, q[0].y, q[1].x, q[1].y, q[2].x, q[2].y, q[3].x, q[3].y);
        let (dx1, dx2, dx3) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
        let (dy1, dy2, dy3) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
        let den = dx1 * dy2 - dx2 * dy1;
        if (dx3.abs() < 1e-12 && dy3.abs() < 1e-12) || den.abs() < 1e-12 {
            Homography { a: x1 - x0, b: x3 - x0, c: x0, d: y1 - y0, e: y3 - y0, f: y0, g: 0.0, h: 0.0 }
        } else {
            let g = (dx3 * dy2 - dx2 * dy3) / den;
            let h = (dx1 * dy3 - dx3 * dy1) / den;
            Homography {
                a: x1 - x0 + g * x1, b: x3 - x0 + h * x3, c: x0,
                d: y1 - y0 + g * y1, e: y3 - y0 + h * y3, f: y0, g, h,
            }
        }
    }

    pub fn map(&self, u: f64, v: f64) -> P2 {
        let w = self.g * u + self.h * v + 1.0;
        P2 { x: (self.a * u + self.b * v + self.c) / w, y: (self.d * u + self.e * v + self.f) / w }
    }

    /// Inverse. `None` when the quad is degenerate (zero area / collinear).
    pub fn unmap(&self, x: f64, y: f64) -> Option<P2> {
        let (a11, a12, b1) = (self.a - self.g * x, self.b - self.h * x, x - self.c);
        let (a21, a22, b2) = (self.d - self.g * y, self.e - self.h * y, y - self.f);
        let det = a11 * a22 - a12 * a21;
        if det.abs() <= 1e-12 || !det.is_finite() {
            return None;
        }
        Some(P2 { x: (b1 * a22 - a12 * b2) / det, y: (a11 * b2 - a21 * b1) / det })
    }
}
