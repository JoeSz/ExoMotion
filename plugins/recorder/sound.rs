//! Windows: the sound of the computer, or a microphone, through a pipe to ffmpeg (WASAPI). ffmpeg itself only knows microphones.
use std::io::Write;
use std::mem::ManuallyDrop;
use std::os::windows::io::FromRawHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, Ref, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, DEVICE_STATE_ACTIVE,
    PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
};
use windows::Win32::Storage::FileSystem::PIPE_ACCESS_OUTBOUND;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, BLOB, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows::Win32::System::Variant::VT_BLOB;

const RATE: u64 = 48_000;
/// Two channels, f32.
const FRAME: usize = 8;
/// When nothing is played, Windows gives nothing: what is missing for longer than this is filled with silence.
const GAP: u64 = RATE / 20;

#[derive(Clone, Debug, PartialEq)]
pub enum From {
    Computer,
    /// Only this process and those that it has started. (Windows 11, and 10 from its last versions on.)
    Program(u32),
    /// By the name that Windows gives it; `None`: the usual one.
    Microphone(Option<String>),
}

pub struct Stream {
    stop: Arc<AtomicBool>,
    pipe: String,
    thread: Option<JoinHandle<()>>,
}

fn com() {
    // SAFETY: once for each thread; being there already is no error that matters.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn devices() -> windows::core::Result<IMMDeviceEnumerator> {
    // SAFETY: after `com`.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// The microphones that are there: for Windows, and for people. In a thread of its own, as Slint has its own rules for COM.
pub fn microphones() -> Vec<(String, String)> {
    let look = || -> windows::core::Result<Vec<(String, String)>> {
        com();
        let mut found = Vec::new();
        // SAFETY: plain calls; the texts are copied and given back.
        unsafe {
            let all = devices()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
            for number in 0..all.GetCount()? {
                let device = all.Item(number)?;
                let id = device.GetId()?;
                let text = id.to_string().unwrap_or_default();
                CoTaskMemFree(Some(id.0 as *const _));
                let name =
                    device.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
                found.push((text, name));
            }
        }
        Ok(found)
    };
    std::thread::spawn(move || look().unwrap_or_default()).join().unwrap_or_default()
}

/// Windows calls it when the client for one program is ready.
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

fn client_of(process: u32) -> windows::core::Result<IAudioClient> {
    let mut wish = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let late = || windows::core::Error::new(HRESULT(0x8000_4005_u32 as i32), "no answer");
    // (Its memory is `wish` here: Windows must not give it back at the end.)
    let mut packed = ManuallyDrop::new(PROPVARIANT::default());
    let (send, ready) = channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Ready(send).into();
    // SAFETY: `wish` and `packed` live until Windows has answered or this returns; after a missing answer they are not used
    // any more, as the operation has read them when it was started.
    unsafe {
        let inside = &mut *packed.Anonymous.Anonymous;
        inside.vt = VT_BLOB;
        inside.Anonymous.blob = BLOB { cbSize: size_of_val(&wish) as u32, pBlobData: (&raw mut wish).cast() };
        let device = VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK;
        let operation = ActivateAudioInterfaceAsync(device, &IAudioClient::IID, Some(&*packed), &handler)?;
        ready.recv_timeout(Duration::from_secs(3)).map_err(|_| late())?;
        let (mut result, mut client) = (HRESULT(0), None);
        operation.GetActivateResult(&mut result, &mut client)?;
        result.ok()?;
        client.ok_or_else(late)?.cast()
    }
}

fn open(from: &From) -> windows::core::Result<(IAudioClient, IAudioCaptureClient)> {
    com();
    // SAFETY: plain calls; `format` lives until `Initialize` returns.
    unsafe {
        let of =
            |device: windows::core::Result<IMMDevice>| device?.Activate::<IAudioClient>(CLSCTX_ALL, None);
        let client = match from {
            From::Program(process) => client_of(*process)?,
            From::Computer => of(devices()?.GetDefaultAudioEndpoint(eRender, eConsole))?,
            From::Microphone(None) => of(devices()?.GetDefaultAudioEndpoint(eCapture, eConsole))?,
            From::Microphone(Some(id)) => {
                of(devices()?.GetDevice(PCWSTR(HSTRING::from(id.as_str()).as_ptr())))?
            }
        };
        // Windows turns whatever the device has into this.
        let format = WAVEFORMATEX {
            wFormatTag: 3, // f32
            nChannels: 2,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: RATE as u32 * FRAME as u32,
            nBlockAlign: FRAME as u16,
            wBitsPerSample: 32,
            cbSize: 0,
        };
        let microphone = matches!(from, From::Microphone(_));
        let loopback = if microphone { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        let flags = loopback | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        // (A buffer of 0.4 seconds, in 100 nanoseconds.)
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 4_000_000, 0, &format, None)?;
        let capture = client.GetService()?;
        client.Start()?;
        Ok((client, capture))
    }
}

/// Everything that has arrived is put behind `sound`.
fn take(capture: &IAudioCaptureClient, sound: &mut Vec<u8>) -> windows::core::Result<()> {
    // SAFETY: the memory of a packet is ours until `ReleaseBuffer`, and has as many frames as told.
    unsafe {
        while capture.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            let bytes = frames as usize * FRAME;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                sound.resize(sound.len() + bytes, 0);
            } else {
                sound.extend_from_slice(std::slice::from_raw_parts(data, bytes));
            }
            capture.ReleaseBuffer(frames)?;
        }
    }
    Ok(())
}

/// The pipe is there when this returns; the sound flows once ffmpeg reads. `failed` hears when the device cannot be used:
/// then the track is silent, the recording goes on.
pub fn start(from: From, pipe: &str, failed: impl FnOnce(String) + Send + 'static) -> Result<Stream, String> {
    // SAFETY: a name that lives during the call.
    let handle = unsafe {
        let name = HSTRING::from(pipe);
        CreateNamedPipeW(
            PCWSTR(name.as_ptr()),
            PIPE_ACCESS_OUTBOUND,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            1 << 18,
            0,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (stopped, handle) = (stop.clone(), handle.0 as usize);
    let work = move || {
        let device = open(&from);
        let handle = HANDLE(handle as *mut _);
        // SAFETY: the pipe made above, which belongs to this thread from now on. (That somebody is there already is no error.)
        let mut output = unsafe {
            let _ = ConnectNamedPipe(handle, None);
            std::fs::File::from_raw_handle(handle.0)
        };
        let device = device.map_err(|err| failed(err.message())).ok();
        let mut sound = Vec::new();
        // What came before ffmpeg was ready belongs to no picture.
        if let Some((_, capture)) = &device {
            let _ = take(capture, &mut sound);
            sound.clear();
        }
        let (began, mut sent) = (Instant::now(), 0_u64);
        while !stopped.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(10));
            let mut new = Vec::new();
            if let Some((_, capture)) = &device {
                let _ = take(capture, &mut new);
            }
            let due = began.elapsed().as_micros() as u64 * RATE / 1_000_000;
            let missing = due.saturating_sub(sent + (new.len() / FRAME) as u64);
            sound.clear();
            if missing > GAP {
                sound.resize(missing as usize * FRAME, 0);
            }
            sound.extend_from_slice(&new);
            sent += (sound.len() / FRAME) as u64;
            // (An error: ffmpeg has ended.)
            if output.write_all(&sound).is_err() {
                break;
            }
        }
        if let Some((client, _)) = &device {
            // SAFETY: the client opened above.
            let _ = unsafe { client.Stop() };
        }
    };
    let thread =
        std::thread::Builder::new().name("sound".into()).spawn(work).map_err(|err| err.to_string())?;
    Ok(Stream { stop, pipe: pipe.into(), thread: Some(thread) })
}

impl Stream {
    pub fn ask_to_end(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Waits for the end of the track: not on the thread of the window.
    pub fn end(mut self) {
        self.ask_to_end();
        // It may still wait for somebody who reads: here is one.
        if self.thread.as_ref().is_some_and(|thread| !thread.is_finished()) {
            let _ = std::fs::File::open(&self.pipe);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
