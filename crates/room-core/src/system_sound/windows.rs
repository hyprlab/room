//! Through Windows: WASAPI's process loopback (Windows 10 build 20348 and
//! Windows 11), which records everything the computer plays except one
//! program and what it started, here Room itself, so the meeting's own
//! sound stays out. Asked for 48 kHz stereo, which Windows converts to.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use livekit::webrtc::audio_source::native::NativeAudioSource;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
    AUDIOCLIENT_ACTIVATION_PARAMS, AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient,
    IAudioClient, PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
    WAVE_FORMAT_PCM, WAVEFORMATEX,
};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{IUnknown, Interface, Ref, implement};

use super::{RATE, Samples};

/// Told when Windows has made the audio client.
#[implement(IActivateAudioInterfaceCompletionHandler, windows::Win32::System::Com::IAgileObject)]
struct Activated(mpsc::Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Activated_Impl {
    fn ActivateCompleted(&self, _: Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

// Agile: Windows may call it from any thread.
impl windows::Win32::System::Com::IAgileObject_Impl for Activated_Impl {}

fn not_ready(why: impl std::fmt::Display) -> String {
    log::warn!("system sound: {why}");
    "This computer's sound couldn't be shared: it needs Windows 11, or Windows 10 from build 20348.".into()
}

/// An audio client recording everything but this process and its children.
fn loopback_client() -> Result<IAudioClient, String> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: std::process::id(),
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let blob = BLOB { cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: (&raw mut params).cast() };
    // Not dropped: dropping clears it, which would free `params`, ours.
    let variant = std::mem::ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 { blob },
                ..Default::default()
            }),
        },
    });
    let (tx, rx) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = Activated(tx).into();
    let op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&*variant),
            &handler,
        )
    }
    .map_err(not_ready)?;
    rx.recv_timeout(Duration::from_secs(5)).map_err(not_ready)?;
    let (mut result, mut unknown): (windows::core::HRESULT, Option<IUnknown>) = (Default::default(), None);
    unsafe { op.GetActivateResult(&mut result, &mut unknown) }.map_err(not_ready)?;
    result.ok().map_err(not_ready)?;
    unknown.ok_or_else(|| not_ready("no client"))?.cast::<IAudioClient>().map_err(not_ready)
}

fn format() -> WAVEFORMATEX {
    WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    }
}

/// Records until `stop`, handing each piece to `take` (silence as zeros).
fn record(
    client: IAudioClient,
    event: HANDLE,
    stop: &AtomicBool,
    mut take: impl FnMut(&[i16]),
) -> windows::core::Result<()> {
    let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
        | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
        | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
        | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    unsafe {
        // A fifth of a second of room, in 100-nanosecond units.
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2_000_000, 0, &format(), None)?;
        client.SetEventHandle(event)?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        while !stop.load(Ordering::Relaxed) {
            if WaitForSingleObject(event, 100) != WAIT_OBJECT_0 {
                continue;
            }
            while capture.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut got) = (std::ptr::null_mut(), 0u32, 0u32);
                capture.GetBuffer(&mut data, &mut frames, &mut got, None, None)?;
                let n = frames as usize * 2;
                if got & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    take(&vec![0; n]);
                } else {
                    take(std::slice::from_raw_parts(data.cast::<i16>(), n));
                }
                capture.ReleaseBuffer(frames)?;
            }
        }
        client.Stop()?;
    }
    Ok(())
}

pub fn start(source: NativeAudioSource, stop: Arc<AtomicBool>) -> Result<(), String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("room-sound-loopback".into())
        .spawn(move || {
            let _com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let made = loopback_client().and_then(|c| {
                let event = unsafe { CreateEventW(None, false, false, None) }.map_err(not_ready)?;
                Ok((c, event))
            });
            let (client, event) = match made {
                Ok(made) => made,
                Err(err) => {
                    let _ = ready_tx.send(Err(err));
                    return;
                }
            };
            let _ = ready_tx.send(Ok(()));
            let mut out = Samples::new(source);
            if let Err(err) = record(client, event, &stop, |s| out.push(s)) {
                log::warn!("system sound: {err}");
            }
            unsafe {
                let _ = CloseHandle(event);
                CoUninitialize();
            }
        })
        .map_err(|e| e.to_string())?;
    ready_rx.recv_timeout(Duration::from_secs(8)).map_err(|_| not_ready("no answer"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run in a signed-in Windows session while something plays:
    /// `cargo test -p room-core system_sound -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a Windows session playing sound"]
    fn hears_what_the_computer_plays() {
        let _com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let client = loopback_client().expect("process loopback starts");
        let event = unsafe { CreateEventW(None, false, false, None) }.expect("an event");
        let stop = Arc::new(AtomicBool::new(false));
        let later = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(2));
            later.store(true, Ordering::Relaxed);
        });
        let (mut got, mut loudest) = (0usize, 0i32);
        record(client, event, &stop, |s| {
            got += s.len();
            loudest = loudest.max(s.iter().map(|x| (*x as i32).abs()).max().unwrap_or(0));
        })
        .expect("records");
        println!("samples {got}, loudest {loudest}");
        assert!(got > RATE as usize, "two seconds of stereo come in");
        assert!(loudest > 100, "what plays is heard");
    }
}
