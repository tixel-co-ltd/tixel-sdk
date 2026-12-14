use pyo3::exceptions::{PyIndexError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyCapsule, PyIterator, PyList};
use tixel_python_capsule::error::invalid_argument;
use tixel_rs_core::{
    Device as CoreDevice, Geometry as CoreGeometry, Point3, Quaternion, Tixel as CoreTixel,
    UnitQuaternion, UnitVector3, Vector3,
};

use crate::units::{Angle, Length};

const ROTATION_NORM_TOLERANCE: f32 = 1e-3;

fn np_vec3(py: Python<'_>, x: f32, y: f32, z: f32) -> PyResult<Bound<'_, PyAny>> {
    tixel_python_capsule::numpy::f32_vector(py, [x, y, z])
}

#[pyclass(name = "EulerAngles", module = "tixel_core", from_py_object)]
#[derive(Clone)]
pub struct EulerAngles(UnitQuaternion<f32>);

impl EulerAngles {
    fn from_axes(
        a1: UnitVector3<f32>,
        first: Angle,
        a2: UnitVector3<f32>,
        second: Angle,
        a3: UnitVector3<f32>,
        third: Angle,
    ) -> Self {
        Self(
            UnitQuaternion::from_axis_angle(&a1, first.0.rad())
                * UnitQuaternion::from_axis_angle(&a2, second.0.rad())
                * UnitQuaternion::from_axis_angle(&a3, third.0.rad()),
        )
    }
}

macro_rules! euler_orders {
    ($(($name:literal, $method:ident, $a1:ident, $a2:ident, $a3:ident)),* $(,)?) => {
        #[pymethods]
        impl EulerAngles {
            $(
                #[staticmethod]
                #[pyo3(name = $name)]
                fn $method(first: Angle, second: Angle, third: Angle) -> Self {
                    Self::from_axes(
                        Vector3::$a1(),
                        first,
                        Vector3::$a2(),
                        second,
                        Vector3::$a3(),
                        third,
                    )
                }
            )*
        }
    };
}

euler_orders!(
    ("XYZ", xyz, x_axis, y_axis, z_axis),
    ("XZY", xzy, x_axis, z_axis, y_axis),
    ("YXZ", yxz, y_axis, x_axis, z_axis),
    ("YZX", yzx, y_axis, z_axis, x_axis),
    ("ZXY", zxy, z_axis, x_axis, y_axis),
    ("ZYX", zyx, z_axis, y_axis, x_axis),
    ("XYX", xyx, x_axis, y_axis, x_axis),
    ("XZX", xzx, x_axis, z_axis, x_axis),
    ("YXY", yxy, y_axis, x_axis, y_axis),
    ("YZY", yzy, y_axis, z_axis, y_axis),
    ("ZXZ", zxz, z_axis, x_axis, z_axis),
    ("ZYZ", zyz, z_axis, y_axis, z_axis),
);

fn coerce_origin(origin: &Bound<'_, PyAny>) -> PyResult<Point3<f32>> {
    let [x, y, z] = origin.extract::<[f32; 3]>()?;
    Ok(Point3::new(x, y, z))
}

fn coerce_rotation(rotation: &Bound<'_, PyAny>) -> PyResult<UnitQuaternion<f32>> {
    fn scipy_rotation_to_quat(obj: &Bound<'_, PyAny>) -> PyResult<Option<[f32; 4]>> {
        let py = obj.py();
        let modules = py.import("sys")?.getattr("modules")?;
        let Some(m) = modules
            .call_method1("get", ("scipy.spatial.transform",))?
            .extract::<Option<Bound<'_, PyAny>>>()?
        else {
            return Ok(None);
        };
        let rot_cls = m.getattr("Rotation")?;
        if !obj.is_instance(&rot_cls)? {
            return Ok(None);
        }
        let [qx, qy, qz, qw]: [f32; 4] = obj.call_method0("as_quat")?.extract()?;
        Ok(Some([qw, qx, qy, qz]))
    }

    if rotation.is_none() {
        return Err(PyTypeError::new_err(
            "rotation must be a scalar-first quaternion [w, x, y, z], an EulerAngles, or a scipy.spatial.transform.Rotation, not None",
        ));
    }
    if let Ok(euler) = rotation.extract::<EulerAngles>() {
        return Ok(euler.0);
    }
    let quat = if let Some(q) = scipy_rotation_to_quat(rotation)? {
        q
    } else if let Ok(q) = rotation.extract::<[f32; 4]>() {
        q
    } else {
        return Err(PyTypeError::new_err(
            "rotation must be a scalar-first quaternion [w, x, y, z], an EulerAngles, or a scipy.spatial.transform.Rotation",
        ));
    };
    let [w, qx, qy, qz] = quat;
    let quat = Quaternion::new(w, qx, qy, qz);
    let norm = quat.norm();
    if norm.is_nan() || (norm - 1.0).abs() > ROTATION_NORM_TOLERANCE {
        return Err(invalid_argument(format!(
            "`rotation` must be a unit quaternion [w, x, y, z], but its norm is {norm}"
        )));
    }
    Ok(UnitQuaternion::from_quaternion(quat))
}

#[pyclass(name = "Tixel", module = "tixel_core", eq, frozen, from_py_object)]
#[derive(Clone, PartialEq)]
pub struct Tixel {
    origin: Point3<f32>,
    rotation: UnitQuaternion<f32>,
}

#[pymethods]
impl Tixel {
    #[new]
    #[pyo3(signature = (origin = CoreTixel::default().origin, rotation = CoreTixel::default().rotation))]
    fn new(
        #[pyo3(from_py_with = coerce_origin)] origin: Point3<f32>,
        #[pyo3(from_py_with = coerce_rotation)] rotation: UnitQuaternion<f32>,
    ) -> Self {
        Self { origin, rotation }
    }

    #[classattr]
    const NUM_TRANSDUCERS: usize = CoreTixel::NUM_TRANSDUCERS;

    #[classattr]
    const GRID_X: usize = CoreTixel::GRID_X;

    #[classattr]
    const GRID_Y: usize = CoreTixel::GRID_Y;

    #[classattr]
    const PITCH_MM: f32 = CoreTixel::PITCH_MM;

    #[classattr]
    const DEVICE_WIDTH: f32 = CoreTixel::DEVICE_WIDTH;

    #[classattr]
    const DEVICE_HEIGHT: f32 = CoreTixel::DEVICE_HEIGHT;

    #[getter]
    fn origin<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        np_vec3(py, self.origin.x, self.origin.y, self.origin.z)
    }

    #[getter]
    fn rotation<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let q = &self.rotation;
        tixel_python_capsule::numpy::f32_vector(py, [q.w, q.i, q.j, q.k])
    }

    fn __repr__(&self) -> String {
        format!(
            "Tixel(origin=[{}, {}, {}], rotation=[{}, {}, {}, {}])",
            self.origin.x,
            self.origin.y,
            self.origin.z,
            self.rotation.w,
            self.rotation.i,
            self.rotation.j,
            self.rotation.k
        )
    }
}

#[pyfunction]
pub(crate) fn point(py: Python<'_>, x: Length, y: Length, z: Length) -> PyResult<Bound<'_, PyAny>> {
    let p = tixel_rs_core::point(x.0, y.0, z.0);
    np_vec3(py, p.x, p.y, p.z)
}

#[pyfunction]
pub(crate) fn offset(
    py: Python<'_>,
    x: Length,
    y: Length,
    z: Length,
) -> PyResult<Bound<'_, PyAny>> {
    let v = tixel_rs_core::offset(x.0, y.0, z.0);
    np_vec3(py, v.x, v.y, v.z)
}

fn pattern_module<'py>(py: Python<'py>, method: &str) -> PyResult<Bound<'py, PyModule>> {
    py.import("tixel_pattern").map_err(|e| {
        if e.is_instance_of::<pyo3::exceptions::PyModuleNotFoundError>(py) {
            let err = pyo3::exceptions::PyModuleNotFoundError::new_err(format!(
                "Geometry.{method}() needs the tixel-pattern package (pip install tixel-pattern)"
            ));
            err.set_cause(py, Some(e));
            err
        } else {
            e
        }
    })
}

#[pyclass(name = "Geometry", module = "tixel_core")]
pub struct Geometry(CoreGeometry);

#[pymethods]
impl Geometry {
    #[new]
    fn new(devices: Vec<Tixel>) -> Self {
        Self(CoreGeometry::new(
            devices
                .into_iter()
                .map(|d| CoreTixel::new(d.origin, d.rotation)),
        ))
    }

    fn center<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let c = self.0.center();
        np_vec3(py, c.x, c.y, c.z)
    }

    fn num_devices(&self) -> usize {
        self.0.num_devices()
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn num_transducers(&self) -> usize {
        self.0.num_transducers()
    }

    fn phase_buffer<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pattern_module(py, "phase_buffer")?
            .getattr("PhaseBuffer")?
            .call_method1("_with_num_devices", (self.0.num_devices(),))
    }

    fn intensity_buffer<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        pattern_module(py, "intensity_buffer")?
            .getattr("IntensityBuffer")?
            .call_method1("_with_num_devices", (self.0.num_devices(),))
    }

    fn output_mask_buffer(&self) -> Vec<Vec<bool>> {
        self.0.output_mask_buffer()
    }

    fn __getitem__(&self, index: isize) -> PyResult<Device> {
        usize::try_from(index)
            .ok()
            .filter(|&index| index < self.0.num_devices())
            .map(|index| Device(self.0[index].clone()))
            .ok_or_else(|| PyIndexError::new_err("device index out of range"))
    }

    fn __len__(&self) -> usize {
        self.0.num_devices()
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyIterator>> {
        let devices = self.0.iter().cloned().map(Device).collect::<Vec<_>>();
        PyList::new(py, devices)?.try_iter()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<Self>().is_ok_and(|other| {
            let other = other.borrow();
            self.0.num_devices() == other.0.num_devices()
                && self.0.iter().zip(other.0.iter()).all(|(lhs, rhs)| {
                    lhs.idx() == rhs.idx()
                        && lhs.rotation() == rhs.rotation()
                        && lhs.positions() == rhs.positions()
                })
        })
    }

    fn __repr__(&self) -> String {
        format!(
            "Geometry(num_devices={}, num_transducers={})",
            self.0.num_devices(),
            self.0.num_transducers()
        )
    }

    fn _capsule<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyCapsule>> {
        tixel_python_capsule::geometry_into_capsule(py, self.0.clone())
    }

    #[staticmethod]
    fn _from_capsule(capsule: &Bound<'_, PyCapsule>) -> PyResult<Self> {
        Ok(Self(
            tixel_python_capsule::geometry_from_capsule(capsule)?.clone(),
        ))
    }
}

#[pyclass(name = "Device", module = "tixel_core")]
pub struct Device(CoreDevice);

#[pymethods]
impl Device {
    fn idx(&self) -> usize {
        self.0.idx()
    }

    fn num_transducers(&self) -> usize {
        self.0.num_transducers()
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<Self>().is_ok_and(|other| {
            let other = &other.borrow().0;
            self.0.idx() == other.idx()
                && self.0.rotation() == other.rotation()
                && self.0.positions() == other.positions()
        })
    }

    fn __repr__(&self) -> String {
        format!(
            "Device(idx={}, num_transducers={})",
            self.0.idx(),
            self.0.num_transducers()
        )
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn to_local<'py>(&self, py: Python<'py>, point: [f32; 3]) -> PyResult<Bound<'py, PyAny>> {
        let [x, y, z] = point;
        let p = self.0.to_local(Point3::new(x, y, z));
        np_vec3(py, p.x, p.y, p.z)
    }

    fn center<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let c = self.0.center();
        np_vec3(py, c.x, c.y, c.z)
    }

    fn positions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        tixel_python_capsule::numpy::f32_vec3_rows(
            py,
            self.0.positions().iter().map(|p| [p.x, p.y, p.z]),
        )
    }

    fn position<'py>(&self, py: Python<'py>, index: usize) -> PyResult<Bound<'py, PyAny>> {
        if index >= self.0.num_transducers() {
            return Err(PyIndexError::new_err("transducer index out of range"));
        }
        let p = self.0.position(index);
        np_vec3(py, p.x, p.y, p.z)
    }

    fn rotation<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let q = self.0.rotation();
        tixel_python_capsule::numpy::f32_vector(py, [q.w, q.i, q.j, q.k])
    }

    fn x_direction<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let d = self.0.x_direction().into_inner();
        np_vec3(py, d.x, d.y, d.z)
    }

    fn y_direction<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let d = self.0.y_direction().into_inner();
        np_vec3(py, d.x, d.y, d.z)
    }

    fn axial_direction<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let d = self.0.axial_direction().into_inner();
        np_vec3(py, d.x, d.y, d.z)
    }
}
