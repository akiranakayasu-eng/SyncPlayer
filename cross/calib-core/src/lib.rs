//! calib-core: pure math for aligning a projector with a camera.
//! No camera, screen, files or clock. Capturing and showing patterns belong to the app.
mod blend;
mod graycode;
mod homography;
mod mesh;

pub use graycode::{decode, Axis, Decoded, Frame, GrayCode, Thresholds};
pub use blend::{fit_blend, Blend, BlendFit};
pub use mesh::{fit_mesh, MeshFit};
pub use homography::{apply, fit_homography, fit_homography_ransac, Homography};
