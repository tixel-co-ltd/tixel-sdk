use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use tixel_rs::commands::{
    EnableSync, Heartbeat, ReadConfig, ReadDeviceInfo, ReadFirmwareVersion, ReadSyncStatus,
    RestorePhaseCorrection, SetConfig, StorePhaseCorrection, Synchronize,
};
use tixel_rs::instruction::SyncStatus;
use tixel_rs::{
    Controller, DeviceInfo, Error, FirmwareConfig, FirmwareVersion, Frames, Geometry,
    TransportOption,
};

#[derive(Clone)]
pub enum Payload {
    Frames(Arc<Frames>),
    Request(Request),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Device(DeviceRequest),
    Synchronize,
    StorePhaseCorrection,
    EnableSync(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceRequest {
    ReadFirmwareVersion,
    ReadDeviceInfo,
    Heartbeat,
    ReadSyncStatus,
    ReadConfig,
    SetConfig(FirmwareConfig),
    RestorePhaseCorrection,
}

#[derive(Clone)]
pub enum DevicePayload {
    Frames(Arc<Frames>),
    Request(DeviceRequest),
}

#[derive(Clone)]
pub enum Target {
    All(Payload),
    Device(usize, DevicePayload),
}

impl Target {
    #[must_use]
    pub fn new(device: Option<usize>, payload: Payload) -> Option<Self> {
        let Some(device) = device else {
            return Some(Self::All(payload));
        };
        match payload {
            Payload::Frames(frames) => Some(Self::Device(device, DevicePayload::Frames(frames))),
            Payload::Request(Request::Device(request)) => {
                Some(Self::Device(device, DevicePayload::Request(request)))
            }
            Payload::Request(
                Request::Synchronize | Request::StorePhaseCorrection | Request::EnableSync(_),
            ) => None,
        }
    }
}

pub enum Reply {
    Done,
    FirmwareVersion(Vec<FirmwareVersion>),
    DeviceInfo(Vec<DeviceInfo>),
    Heartbeat(Vec<Result<(), Error>>),
    SyncStatus(Vec<SyncStatus>),
    Config(Vec<FirmwareConfig>),
}

pub type Pending<'c> = Pin<Box<dyn Future<Output = Result<Reply, Error>> + Send + 'c>>;

macro_rules! submit_to_all {
    ($controller:expr, $request:expr) => {{
        let reply = $controller.submit($request).await?;
        let pending: Pending<'_> = Box::pin(async move { reply.await.map(|()| Reply::Done) });
        Ok(pending)
    }};
}

macro_rules! submit_to {
    ($controller:expr, $device:expr, $request:expr, $all:expr, $one:expr) => {{
        let pending: Pending<'_> = match $device {
            None => {
                let reply = $controller.submit($request).await?;
                Box::pin(async move { reply.await.map($all) })
            }
            Some(device) => {
                let reply = $controller.device(device).submit($request).await?;
                Box::pin(async move { reply.await.map($one) })
            }
        };
        Ok(pending)
    }};
}

#[derive(Clone)]
pub struct Client {
    controller: Arc<Controller>,
}

impl Client {
    pub async fn open(geometry: &Geometry, option: &TransportOption) -> Result<Self, Error> {
        Ok(Self {
            controller: Arc::new(Controller::open(geometry, option).await?),
        })
    }

    #[must_use]
    pub fn controller(&self) -> &Controller {
        &self.controller
    }

    #[must_use]
    pub fn num_devices(&self) -> usize {
        self.controller.num_devices()
    }

    #[must_use]
    pub fn geometry(&self) -> &Geometry {
        self.controller.geometry()
    }

    pub async fn send(&self, target: &Target) -> Result<Reply, Error> {
        self.submit(target).await?.await
    }

    pub async fn submit<'c>(&'c self, target: &'c Target) -> Result<Pending<'c>, Error> {
        let controller = &*self.controller;
        let done = |()| Reply::Done;
        match target {
            Target::All(Payload::Frames(frames)) => {
                submit_to!(controller, None, &**frames, done, done)
            }
            Target::All(Payload::Request(Request::Device(request))) => {
                submit_device_request(controller, None, *request).await
            }
            Target::All(Payload::Request(Request::Synchronize)) => {
                submit_to_all!(controller, Synchronize)
            }
            Target::All(Payload::Request(Request::StorePhaseCorrection)) => {
                submit_to_all!(controller, StorePhaseCorrection)
            }
            Target::All(Payload::Request(Request::EnableSync(enabled))) => {
                submit_to_all!(controller, EnableSync { enabled: *enabled })
            }
            Target::Device(device, _) if *device >= self.num_devices() => {
                Err(Error::InvalidDeviceIndex(*device))
            }
            Target::Device(device, DevicePayload::Frames(frames)) => {
                submit_to!(controller, Some(*device), &**frames, done, done)
            }
            Target::Device(device, DevicePayload::Request(request)) => {
                submit_device_request(controller, Some(*device), *request).await
            }
        }
    }
}

async fn submit_device_request(
    controller: &Controller,
    device: Option<usize>,
    request: DeviceRequest,
) -> Result<Pending<'_>, Error> {
    let done = |()| Reply::Done;
    match request {
        DeviceRequest::ReadFirmwareVersion => submit_to!(
            controller,
            device,
            ReadFirmwareVersion,
            Reply::FirmwareVersion,
            |reply| Reply::FirmwareVersion(vec![reply])
        ),
        DeviceRequest::ReadDeviceInfo => submit_to!(
            controller,
            device,
            ReadDeviceInfo,
            Reply::DeviceInfo,
            |reply| Reply::DeviceInfo(vec![reply])
        ),
        DeviceRequest::Heartbeat => {
            submit_to!(controller, device, Heartbeat, Reply::Heartbeat, |reply| {
                Reply::Heartbeat(vec![reply])
            })
        }
        DeviceRequest::ReadSyncStatus => submit_to!(
            controller,
            device,
            ReadSyncStatus,
            Reply::SyncStatus,
            |reply| Reply::SyncStatus(vec![reply])
        ),
        DeviceRequest::ReadConfig => {
            submit_to!(controller, device, ReadConfig, Reply::Config, |reply| {
                Reply::Config(vec![reply])
            })
        }
        DeviceRequest::SetConfig(config) => {
            submit_to!(controller, device, SetConfig(config), done, done)
        }
        DeviceRequest::RestorePhaseCorrection => {
            submit_to!(controller, device, RestorePhaseCorrection, done, done)
        }
    }
}
