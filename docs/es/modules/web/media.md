---
title: Medios, Audio y Voz
description: Reproduzca sonidos, sintetice y reconozca voz, capture la cámara y la pantalla y transforme imágenes en tyrus:web.
---

# Medios, Audio y Voz

Estas funciones producen y capturan sonido e imagen. La captura de la cámara, el micrófono y la pantalla requiere los permisos listados en [Requisitos de las API del Navegador](./device.md#requisitos-de-las-api-del-navegador).

## Funciones

| Función | Firma | Descripción |
|---------|-------|-------------|
| `speak` | `(text: string) => void` | Sintetiza voz a partir de texto utilizando la Web Speech Synthesis API. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Sintetiza voz hablada a partir de texto mediante la API Web Speech SpeechSynthesis. |
| `cancelSpeech` | `() => void` | Cancela cualquier reproducción de síntesis de voz en curso. |
| `getSpeechVoices` | `() => string[]` | Lista nombres de perfiles de voz soportados por la sintesis vocal del navegador. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controla reconocimiento de voz Web Speech API con comandos start, stop y abort; desconecta el handler de resultados e ignora resultados después de descartar su owner. |
| `beep` | `(freq: f64, durationMs: f64) => void` | Sintetiza un tono de audio utilizando la Web Audio API. |
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Sintetiza un tono de audio mediante el analizador Web Audio compartido y la salida de audio. |
| `playAudio` | `(url: string) => Promise<Result<void, WebError>>` | Reproduce un recurso de audio directamente desde una URL mediante la API de Audio HTML; la falta de soporte, el autoplay denegado, las URL no válidas y los fallos de reproducción devuelven errores estructurados. `stopAllAudio` y el descarte del owner detienen la reproducción iniciada por esta función. |
| `stopAllAudio` | `() => void` | Pausa los elementos de audio de la página y detiene los osciladores sintetizados y los recursos de audio iniciados por `tyrus:web`. |
| `createSound` | `(freq: f64, durationMs: f64, waveType?: string) => void` | Sintetiza tono de oscilador de audio personalizado con frecuencia y onda configurables. |
| `createAudioOscillator` | `(freq: f64, waveType?: string) => (newFreq: f64) => void` | Genera onda de audio sintetizada continua con control de frecuencia en tiempo real. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configura panner de audio 3D espacializado posicionando fuentes sonoras en espacio virtual. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Devuelve las primeras 16 bandas de frecuencia del analizador Web Audio como JSON; lee un medidor de micrófono activo o, en su defecto, el analizador de audio sintetizado compartido. El tamaño solicitado se normaliza a una potencia de dos admitida entre 32 y 2048; los estados no válidos o sin analizador devuelven `[]`. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Conecta analizador Web Audio con canvas HTML renderizando barras de frecuencia en tiempo real. |
| `getAudioInputVolume` | `(streamSelector?: string) => f64` | Devuelve la última muestra RMS del medidor de entrada activo correspondiente, entre 0.0 y 1.0; devuelve cero antes de la primera muestra o si no hay un medidor correspondiente. |
| `createAudioInputMeter` | `(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void) => () => void` | Solicita acceso al micrófono, informa muestras RMS normalizadas y devuelve una función de limpieza que detiene las pistas, el ciclo de animación y AudioContext; informa nombres de errores del navegador, incluido `NotSupportedError`, y debe llamarse por un gesto del usuario en un contexto seguro. |
| `stopAudioInputMeter` | `(meterId: string) => void` | Detiene y libera el medidor de micrófono activo con este identificador; es seguro llamarla cuando no hay un medidor correspondiente activo. |
| `getUserMedia` | `(video: boolean, audio: boolean) => Promise<Result<boolean, WebError>>` | Solicita permiso para cámara y micrófono, detiene todas las pistas obtenidas y devuelve errores estructurados de compatibilidad, seguridad, permiso, cancelación y solicitud. |
| `getDisplayMedia` | `() => Promise<Result<boolean, WebError>>` | Solicita una superficie de pantalla, detiene todas las pistas obtenidas y devuelve errores estructurados de compatibilidad, seguridad, permiso, cancelación y solicitud. |
| `takePhoto` | `(videoSelector: string) => string` | Captura instantanea de fotograma de elemento de video webcam a PNG data URL. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Escanea continuamente códigos QR y de barras desde la transmisión de video con BarcodeDetector; ignora resultados recibidos después de la limpieza. |
| `canvasToDataUrl` | `(selector: string, mimeType?: string) => string` | Exporta contenido del lienzo canvas como data URL base64. |
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>` | Graba animación de canvas HTML5 en un flujo de video, devuelve una URL blob de descarga e informa errores de configuración, estado, grabación y codificación. El owner detiene las pistas activas al descartarse. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<Result<string, WebError>>` | Redimensiona la imagen en el cliente mediante canvas HTML5 preservando la proporción o devuelve un error estructurado de decodificación, dimensiones, canvas o transformación. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<Result<string, WebError>>` | Recorta una región rectangular de la imagen en el cliente y genera una PNG data URL o devuelve un error estructurado de decodificación, límites, canvas o transformación. |
| `extractDominantColor` | `(dataUrl: string) => Promise<Result<string, WebError>>` | Muestrea pixeles de data URL de imagen y extrae codigo hex del color RGB dominante. |

## Resultados estructurados de operaciones del navegador

Los helpers de IndexedDB usan `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_OPEN_FAILED` y `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`; una ausencia de caché sigue resolviéndose correctamente como una cadena vacía, y los errores de apertura o transacción no se presentan como datos vacíos ni como una escritura correcta. La captura de cámara y micrófono usa `ERR_WEB_MEDIA_UNSUPPORTED`, `ERR_WEB_MEDIA_SECURE_CONTEXT`, `ERR_WEB_MEDIA_PERMISSION_DENIED`, `ERR_WEB_MEDIA_ABORTED` y `ERR_WEB_MEDIA_REQUEST_FAILED`; la captura de pantalla usa los códigos correspondientes con el prefijo `ERR_WEB_DISPLAY_CAPTURE_`. Ambas requieren un contexto seguro y activación del usuario; la captura de pantalla también requiere una nueva elección del usuario en cada solicitud.

`resizeImage`, `cropImage` y `extractDominantColor` devuelven `Promise<Result<string, WebError>>`; los errores al decodificar la imagen o usar canvas ya no devuelven el origen como si la transformación hubiera tenido éxito. Usan `ERR_WEB_IMAGE_CANVAS_UNSUPPORTED`, `ERR_WEB_IMAGE_DECODE_FAILED`, `ERR_WEB_IMAGE_DIMENSIONS_INVALID`, `ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS`, `ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE`, `ERR_WEB_IMAGE_CANVAS_FAILED` y `ERR_WEB_IMAGE_TRANSFORM_FAILED`, `ERR_WEB_IMAGE_ENCODE_FAILED`, `ERR_WEB_IMAGE_INVALID_SOURCE` y `ERR_WEB_IMAGE_READ_FAILED`. Las dimensiones de transformación se limitan a 16.384 píxeles por lado y 64 megapíxeles para limitar el uso de memoria del navegador. Las coordenadas del recorte deben permanecer dentro de la imagen decodificada.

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

`createCanvasRecorder` devuelve `Ok("recording")` al iniciar, `Ok(blobUrl)` al detener y `Ok("")` cuando se llama a `stop` sin una grabación activa. Las llamadas concurrentes a `stop` durante la finalización comparten el mismo resultado y la misma URL blob; se rechaza un nuevo inicio hasta que termine la finalización. Los errores de configuración, inicio duplicado, acción no válida, grabación, codificación, MIME no compatible y descarte del owner devuelven `Err(WebError)` con códigos estables: `ERR_WEB_CANVAS_RECORDER_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR`, `ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND`, `ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE`, `ERR_WEB_CANVAS_RECORDER_INVALID_ACTION`, `ERR_WEB_CANVAS_RECORDER_START_FAILED`, `ERR_WEB_CANVAS_RECORDER_STOP_FAILED`, `ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED` y `ERR_WEB_CANVAS_RECORDER_DISPOSED`. Al descartar el owner que creó el recorder se detienen la grabación y sus pistas; revoca una URL blob devuelta con `revokeBlobUrl` cuando ya no la necesites.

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
