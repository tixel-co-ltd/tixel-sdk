use glam::{EulerRot, Quat, Vec3};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tixel_rs::geometry::{Geometry, Point3, Tixel, UnitQuaternion};
use tixel_rs::nalgebra::Quaternion;

pub(crate) const MAX_UNITS: usize = u8::MAX as usize;
const ROTATION_NORM_TOLERANCE: f32 = 1e-3;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub(crate) struct DevicePose {
    pub origin: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Debug, Error, PartialEq)]
pub(crate) enum GeometryError {
    #[error("the number of Units must be 1..={MAX_UNITS}, but {0} were given")]
    UnitCountOutOfRange(usize),
    #[error("Unit {unit} has a non-finite origin or rotation")]
    NonFinite { unit: usize },
    #[error("the rotation of Unit {unit} must be a unit quaternion, but its norm is {norm}")]
    RotationNotUnit { unit: usize, norm: f32 },
}

pub(crate) fn geometry_from_poses(poses: &[DevicePose]) -> Result<Geometry, GeometryError> {
    if !(1..=MAX_UNITS).contains(&poses.len()) {
        return Err(GeometryError::UnitCountOutOfRange(poses.len()));
    }
    poses
        .iter()
        .enumerate()
        .map(|(unit, pose)| {
            let [w, x, y, z] = pose.rotation;
            if pose
                .origin
                .iter()
                .chain(&pose.rotation)
                .any(|v| !v.is_finite())
            {
                return Err(GeometryError::NonFinite { unit });
            }
            let rotation = Quaternion::new(w, x, y, z);
            let norm = rotation.norm();
            if (norm - 1.0).abs() > ROTATION_NORM_TOLERANCE {
                return Err(GeometryError::RotationNotUnit { unit, norm });
            }
            Ok(Tixel::new(
                Point3::from(pose.origin),
                UnitQuaternion::from_quaternion(rotation),
            ))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Geometry::new)
}

pub(crate) fn device_poses(geometry: &Geometry) -> Vec<DevicePose> {
    geometry
        .iter()
        .map(|dev| {
            let origin = dev.position(0);
            let rotation = dev.rotation();
            DevicePose {
                origin: [origin.x, origin.y, origin.z],
                rotation: [rotation.w, rotation.i, rotation.j, rotation.k],
            }
        })
        .collect()
}

pub(crate) fn transducer_buffers(geometry: &Geometry) -> (Vec<[f32; 4]>, Vec<[f32; 4]>) {
    geometry
        .iter()
        .flat_map(|dev| {
            let dir = dev.axial_direction();
            dev.positions()
                .iter()
                .map(move |pos| ([pos.x, pos.y, pos.z, 0.0], [dir.x, dir.y, dir.z, 0.0]))
        })
        .unzip()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DeviceDraft {
    pub origin: [f32; 3],
    pub euler_zyz_deg: [f32; 3],
}

impl DeviceDraft {
    pub(crate) fn from_pose(pose: &DevicePose) -> Self {
        fn quat_of(pose: &DevicePose) -> Quat {
            let [w, x, y, z] = pose.rotation;
            Quat::from_xyzw(x, y, z, w).normalize()
        }

        let (a, b, c) = quat_of(pose).to_euler(EulerRot::ZYZ);
        Self {
            origin: pose.origin,
            euler_zyz_deg: [a.to_degrees(), b.to_degrees(), c.to_degrees()],
        }
    }

    fn rotation(self) -> Quat {
        let [a, b, c] = self.euler_zyz_deg.map(f32::to_radians);
        Quat::from_euler(EulerRot::ZYZ, a, b, c)
    }

    pub(crate) fn to_pose(self) -> DevicePose {
        let q = self.rotation();
        DevicePose {
            origin: self.origin,
            rotation: [q.w, q.x, q.y, q.z],
        }
    }

    pub(crate) fn next_to(self) -> Self {
        let offset = self.rotation() * Vec3::new(Tixel::DEVICE_WIDTH, 0.0, 0.0);
        Self {
            origin: (Vec3::from_array(self.origin) + offset).to_array(),
            euler_zyz_deg: self.euler_zyz_deg,
        }
    }
}

pub(crate) fn to_poses(drafts: &[DeviceDraft]) -> Vec<DevicePose> {
    drafts.iter().copied().map(DeviceDraft::to_pose).collect()
}

pub(crate) fn to_file(drafts: &[DeviceDraft]) -> Result<String, String> {
    serde_json::to_string_pretty(&to_poses(drafts)).map_err(|e| e.to_string())
}

pub(crate) fn from_file(text: &str) -> Result<(Vec<DeviceDraft>, Geometry), String> {
    let poses: Vec<DevicePose> =
        serde_json::from_str(text).map_err(|e| format!("not a geometry file: {e}"))?;
    let geometry = geometry_from_poses(&poses).map_err(|e| e.to_string())?;
    Ok((poses.iter().map(DeviceDraft::from_pose).collect(), geometry))
}

#[cfg(test)]
mod tests {
    use super::*;

    use approx::assert_relative_eq;

    #[test]
    fn transducer_buffers_flatten_every_unit() {
        let geometry = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(Point3::new(0.0, 200.0, 0.0), UnitQuaternion::identity()),
        ]);
        let (positions, directions) = transducer_buffers(&geometry);
        assert_eq!(positions.len(), 2 * Tixel::NUM_TRANSDUCERS);
        assert_eq!(directions.len(), 2 * Tixel::NUM_TRANSDUCERS);
        let second = geometry.iter().nth(1).unwrap().position(0);
        assert_relative_eq!(
            positions[Tixel::NUM_TRANSDUCERS][..],
            [second.x, second.y, second.z, 0.0][..]
        );
        assert_relative_eq!(directions[0][..], [0.0, 0.0, 1.0, 0.0][..]);
    }

    #[test]
    fn device_poses_round_trip_through_the_geometry() {
        let geometry = Geometry::new(vec![
            Tixel::default(),
            Tixel::new(
                Point3::new(210.0, -10.5, 300.0),
                UnitQuaternion::from_euler_angles(0.3, -0.7, 1.1),
            ),
        ]);
        let poses = device_poses(&geometry);
        assert_eq!(poses[0].origin, [0.0; 3]);
        assert_eq!(poses[0].rotation, [1.0, 0.0, 0.0, 0.0]);
        let restored = geometry_from_poses(&poses).unwrap();
        assert_eq!(restored.num_devices(), 2);
        for (expected, actual) in geometry.iter().zip(restored.iter()) {
            assert_relative_eq!(expected.position(0), actual.position(0), epsilon = 1e-4);
            assert_relative_eq!(
                expected.rotation().angle_to(&actual.rotation()),
                0.0,
                epsilon = 1e-4
            );
        }
    }

    #[test]
    fn an_invalid_pose_is_refused() {
        let pose = DevicePose {
            origin: [0.0; 3],
            rotation: [2.0, 0.0, 0.0, 0.0],
        };
        assert!(matches!(
            geometry_from_poses(&[pose]),
            Err(GeometryError::RotationNotUnit { unit: 0, .. })
        ));
        assert_eq!(
            geometry_from_poses(&[]).unwrap_err(),
            GeometryError::UnitCountOutOfRange(0)
        );
        let identity = DevicePose {
            origin: [0.0; 3],
            rotation: [1.0, 0.0, 0.0, 0.0],
        };
        assert_eq!(
            geometry_from_poses(&vec![identity; MAX_UNITS + 1]).unwrap_err(),
            GeometryError::UnitCountOutOfRange(MAX_UNITS + 1)
        );
        assert_eq!(
            geometry_from_poses(&[
                identity,
                DevicePose {
                    origin: [f32::INFINITY, 0.0, 0.0],
                    ..identity
                }
            ])
            .unwrap_err(),
            GeometryError::NonFinite { unit: 1 }
        );
        assert_eq!(
            geometry_from_poses(&vec![identity; MAX_UNITS])
                .unwrap()
                .num_devices(),
            MAX_UNITS
        );
    }

    #[test]
    fn a_hand_written_file_loads() {
        let text = r#"[
  {
    "origin": [0.0, 0.0, 0.0],
    "rotation": [1.0, 0.0, 0.0, 0.0]
  },
  {
    "origin": [210.0, -10.5, 300.25],
    "rotation": [0.70710677, 0.0, 0.70710677, 0.0]
  }
]"#;
        let (drafts, geometry) = from_file(text).unwrap();
        assert_eq!(geometry.num_devices(), 2);
        assert_eq!(drafts[1].origin, [210.0, -10.5, 300.25]);
        assert_relative_eq!(drafts[1].euler_zyz_deg[1], 90.0, epsilon = 1e-3);
    }

    #[test]
    fn a_saved_file_loads_back() {
        let drafts = vec![
            DeviceDraft {
                origin: [0.0; 3],
                euler_zyz_deg: [0.0; 3],
            },
            DeviceDraft {
                origin: [10.0, 20.0, 30.0],
                euler_zyz_deg: [30.0, 45.0, 60.0],
            },
        ];
        let (loaded, _) = from_file(&to_file(&drafts).unwrap()).unwrap();
        for (expected, actual) in drafts.iter().zip(&loaded) {
            assert_eq!(expected.origin, actual.origin);
            assert_relative_eq!(
                expected.euler_zyz_deg[..],
                actual.euler_zyz_deg[..],
                epsilon = 1e-3
            );
        }
    }

    #[test]
    fn an_invalid_file_is_refused() {
        assert!(from_file("{}").is_err());
        assert!(from_file("[]").is_err());
        assert!(from_file(r#"[{"origin":[0,0,0],"rotation":[2,0,0,0]}]"#).is_err());
    }
}
