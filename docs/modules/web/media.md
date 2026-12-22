---
title: Media, Audio and Speech
description: Play sounds, speak and recognize speech, capture the camera and the screen, and transform images in tyrus:web.
---

# Media, Audio and Speech

These functions produce and capture sound and images. Capture of the camera, the microphone and the screen needs the permissions listed in [Browser API Requirements](./device.md#browser-api-requirements).

## Functions

| Function | Signature | Description |
|----------|-----------|-------------|
| `speak` | `(text: string) => void` | Synthesizes speech from text using the Web Speech Synthesis API. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Synthesizes voice speech from text string using Web Speech SpeechSynthesis API. |
| `cancelSpeech` | `() => void` | Cancels any active speech synthesis utterances in progress. |
| `getSpeechVoices` | `() => string[]` | Enumerates voice synthesis profiles supported by the browser engine. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controls Web Speech API speech-to-text recognition with start, stop, and abort commands; detaches its result handler and ignores results after its owner is disposed. |
| `beep` | `(freq: f64, durationMs: f64) => void` | Synthesizes an audio tone using the Web Audio API. |
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Synthesizes an audio oscillator tone through a shared Web Audio analyser and the audio output. |
| `playAudio` | `(url: string) => Promise<Result<void, WebError>>` | Plays an audio resource directly from a URL via the HTML Audio API; unsupported playback, denied autoplay, invalid URLs, and playback failures return structured errors. `stopAllAudio` and owner disposal stop playback started by this helper. |
| `stopAllAudio` | `() => void` | Pauses page audio elements and stops synthesized oscillators and audio resources started by `tyrus:web`. |
| `createSound` | `(freq: f64, durationMs: f64, waveType?: string) => void` | Synthesizes custom audio oscillator tone with configurable frequency and waveform. |
| `createAudioOscillator` | `(freq: f64, waveType?: string) => (newFreq: f64) => void` | Generates continuous synthesized audio waveform with real-time frequency control. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configures 3D spatialized audio panner positioning sound sources in virtual space. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Returns the first 16 Web Audio analyser frequency bins as JSON; it reads an active microphone meter when present, otherwise the shared synthesized audio analyser. The requested size is normalized to a supported power of two from 32 through 2048; unavailable or invalid analyzer states return `[]`. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Connects Web Audio analyser node to HTML canvas rendering real-time frequency spectrum bars. |
| `getAudioInputVolume` | `(streamSelector?: string) => f64` | Returns the latest RMS sample for the matching active audio input meter, between 0.0 and 1.0; returns zero before a sample or when no matching meter exists. |
| `createAudioInputMeter` | `(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void) => () => void` | Requests microphone access, reports normalized RMS volume samples, and returns a disposer that stops the tracks, animation loop, and AudioContext; reports browser error names including `NotSupportedError`, and should be called from a user gesture in a secure context. |
| `stopAudioInputMeter` | `(meterId: string) => void` | Stops and releases the active microphone meter with this identifier; it is safe to call when no matching meter is active. |
| `getUserMedia` | `(video: boolean, audio: boolean) => Promise<Result<boolean, WebError>>` | Requests camera/microphone permission, stops every acquired track, and returns structured support, security, permission, cancellation, and request errors. |
| `getDisplayMedia` | `() => Promise<Result<boolean, WebError>>` | Prompts the user to select a display surface, stops every acquired track, and returns structured support, security, permission, cancellation, and request errors. |
| `takePhoto` | `(videoSelector: string) => string` | Captures an instantaneous snapshot from a webcam video element into a PNG data URL. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Continuously scans QR codes and barcodes from video stream using BarcodeDetector API; ignores detection results that arrive after disposal. |
| `canvasToDataUrl` | `(selector: string, mimeType?: string) => string` | Exports canvas element content as a base64 data URL. |
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>` | Records HTML5 canvas animation directly into a video stream, returns a download blob URL, and reports setup, state, recording, and encoding failures. The owner stops active tracks on disposal. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<Result<string, WebError>>` | Resizes an image on the client side using HTML5 canvas while preserving aspect ratio, or returns a structured decoding, dimension, canvas, or transform error. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<Result<string, WebError>>` | Crops a rectangular sub-region of an image client-side into a PNG data URL, or returns a structured decoding, bounds, canvas, or transform error. |
| `extractDominantColor` | `(dataUrl: string) => Promise<Result<string, WebError>>` | Samples pixel data from image data URL and extracts dominant RGB hex color code. |

## Structured Browser Operation Results

Camera and microphone capture uses `ERR_WEB_MEDIA_UNSUPPORTED`, `ERR_WEB_MEDIA_SECURE_CONTEXT`, `ERR_WEB_MEDIA_PERMISSION_DENIED`, `ERR_WEB_MEDIA_ABORTED`, and `ERR_WEB_MEDIA_REQUEST_FAILED`; display capture uses the corresponding `ERR_WEB_DISPLAY_CAPTURE_*` codes. Both capture APIs require a secure context and user activation; display capture additionally requires a fresh user choice for each request.

`resizeImage`, `cropImage`, and `extractDominantColor` return `Promise<Result<string, WebError>>`; image decoding and canvas failures no longer return the original source as if the transformation succeeded. They use `ERR_WEB_IMAGE_CANVAS_UNSUPPORTED`, `ERR_WEB_IMAGE_DECODE_FAILED`, `ERR_WEB_IMAGE_DIMENSIONS_INVALID`, `ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS`, `ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE`, `ERR_WEB_IMAGE_CANVAS_FAILED`, `ERR_WEB_IMAGE_TRANSFORM_FAILED`, `ERR_WEB_IMAGE_ENCODE_FAILED`, `ERR_WEB_IMAGE_INVALID_SOURCE`, and `ERR_WEB_IMAGE_READ_FAILED`. Transform dimensions are limited to 16,384 pixels per side and 64 megapixels to bound browser memory use. Crop coordinates must stay inside the decoded image.

```tyrus
import { cropImage, WebError } from "tyrus:web";

const cropAvatar = async (): Promise<void> => {
    const result = await cropImage("data:image/png;base64,...", 0, 0, 64, 64);
    match (result) {
        Ok(imageDataUrl) => { print(imageDataUrl); }
        Err(error) => { printError(error.code); }
    }
};
```

`createCanvasRecorder` returns `Ok("recording")` after start, `Ok(blobUrl)` after stop, and `Ok("")` when stop is called while inactive. Concurrent stop calls during finalization share the same result and blob URL; a new start is rejected until that finalization completes. Setup, duplicate start, invalid action, recording, encoding, unsupported MIME type, and owner disposal return `Err(WebError)` with stable codes: `ERR_WEB_CANVAS_RECORDER_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR`, `ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND`, `ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE`, `ERR_WEB_CANVAS_RECORDER_INVALID_ACTION`, `ERR_WEB_CANVAS_RECORDER_START_FAILED`, `ERR_WEB_CANVAS_RECORDER_STOP_FAILED`, `ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED`, and `ERR_WEB_CANVAS_RECORDER_DISPOSED`. Disposing the creating owner stops the recorder and its tracks; revoke a returned blob URL with `revokeBlobUrl` after it is no longer needed.

```tyrus
import { createCanvasRecorder, revokeBlobUrl, WebError } from "tyrus:web";

const recordCanvas = createCanvasRecorder("#preview", "video/webm");
const finishRecording = async (): Promise<void> => {
    const result = await recordCanvas("stop");
    match (result) {
        Ok(blobUrl) => { print(blobUrl); revokeBlobUrl(blobUrl); }
        Err(error) => { printError(error.code); }
    }
};
```
