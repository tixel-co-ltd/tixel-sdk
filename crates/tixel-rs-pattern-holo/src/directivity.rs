use tixel_rs_core::geometry::{UnitVector3, Vector3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Directivity {
    #[default]
    Sphere,
}

impl Directivity {
    #[must_use]
    pub(crate) fn value_at(self, _tr_dir: UnitVector3<f32>, _diff: &Vector3<f32>) -> f32 {
        match self {
            Directivity::Sphere => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sphere_is_unit() {
        for theta in [0.0_f32, 0.3, 1.0, 2.5] {
            let diff = Vector3::new(theta.sin(), 0.0, theta.cos());
            assert_eq!(1.0, Directivity::Sphere.value_at(Vector3::z_axis(), &diff));
        }
    }
}
