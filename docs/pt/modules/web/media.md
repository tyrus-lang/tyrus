---
title: Mídia, Áudio e Fala
description: Toque sons, fale e reconheça fala, capture câmera e tela e transforme imagens no tyrus:web.
---

# Mídia, Áudio e Fala

Estas funções produzem e capturam som e imagem. A captura de câmera, microfone e tela exige as permissões listadas em [Requisitos das APIs do Navegador](./device.md#requisitos-das-apis-do-navegador).

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `speak` | `(text: string) => void` | Sintetiza voz a partir de texto via Web Speech Synthesis API. |
| `speakText` | `(text: string, lang?: string, pitch?: f64, rate?: f64) => void` | Sintetiza voz falada a partir de texto usando a API Web Speech SpeechSynthesis. |
| `cancelSpeech` | `() => void` | Cancela qualquer reprodução de síntese de fala em andamento. |
| `getSpeechVoices` | `() => string[]` | Lista nomes de perfis de voz suportados pela sintese vocal do navegador. |
| `createSpeechRecognizer` | `(lang: string, onResult: (text: string, isFinal: boolean) => void) => (cmd: string) => void` | Controla reconhecimento de voz Web Speech API com comandos start, stop e abort; remove o handler de resultado e ignora resultados após o descarte do owner. |
| `beep` | `(freq: f64, durationMs: f64) => void` | Sintetiza um sinal sonoro usando a Web Audio API. |
| `playTone` | `(freq: f64, durationMs: f64, typeName?: string) => void` | Sintetiza um tom de áudio pelo analisador Web Audio compartilhado e pela saída de áudio. |
| `playAudio` | `(url: string) => Promise<Result<void, WebError>>` | Reproduz um recurso de áudio diretamente de uma URL via API de Áudio HTML; suporte ausente, autoplay negado, URLs inválidas e falhas de reprodução retornam erros estruturados. `stopAllAudio` e o descarte do owner encerram a reprodução iniciada por essa função. |
| `stopAllAudio` | `() => void` | Pausa os elementos de áudio da página e encerra os osciladores sintetizados e os recursos de áudio iniciados por `tyrus:web`. |
| `createSound` | `(freq: f64, durationMs: f64, waveType?: string) => void` | Sintetiza tom de oscilador de audio personalizado com frequencia e onda configuraveis. |
| `createAudioOscillator` | `(freq: f64, waveType?: string) => (newFreq: f64) => void` | Gera onda de audio sintetizada continua com controle de frequencia em tempo real. |
| `createSpatialAudio` | `(audioSelector: string, x: f64, y: f64, z: f64) => (newX: f64, newY: f64, newZ: f64) => void` | Configura panner de audio 3D espacializado posicionando fontes sonoras no espaco virtual. |
| `getAudioFrequencyData` | `(fftSize?: i32) => string` | Retorna as primeiras 16 faixas de frequência do analisador Web Audio como JSON; lê um medidor de microfone ativo ou, caso contrário, o analisador de áudio sintetizado compartilhado. O tamanho solicitado é normalizado para uma potência de dois suportada entre 32 e 2048; estados inválidos ou sem analisador retornam `[]`. |
| `createAudioVisualizer` | `(audioSelector: string, canvasSelector: string, mode?: string) => () => void` | Conecta analisador Web Audio a canvas HTML renderizando barras de frequencia em tempo real. |
| `getAudioInputVolume` | `(streamSelector?: string) => f64` | Retorna a última amostra RMS do medidor de entrada ativo correspondente, entre 0.0 e 1.0; retorna zero antes da primeira amostra ou sem medidor correspondente. |
| `createAudioInputMeter` | `(meterId: string, onVolume: (volume: f64) => void, onError?: (errorName: string) => void) => () => void` | Solicita acesso ao microfone, informa amostras RMS normalizadas e retorna um descarte que encerra as faixas, o loop de animação e o AudioContext; informa nomes de erros do navegador, incluindo `NotSupportedError`, e deve ser chamado por um gesto do usuário em contexto seguro. |
| `stopAudioInputMeter` | `(meterId: string) => void` | Encerra e libera o medidor de microfone ativo com esse identificador; é seguro chamar quando não há medidor correspondente ativo. |
| `getUserMedia` | `(video: boolean, audio: boolean) => Promise<Result<boolean, WebError>>` | Solicita permissão para câmera e microfone, encerra todas as tracks obtidas e retorna erros estruturados de suporte, segurança, permissão, cancelamento e solicitação. |
| `getDisplayMedia` | `() => Promise<Result<boolean, WebError>>` | Solicita uma superfície de tela ao usuário, encerra todas as tracks obtidas e retorna erros estruturados de suporte, segurança, permissão, cancelamento e solicitação. |
| `takePhoto` | `(videoSelector: string) => string` | Captura instantanea de quadro de elemento de video de webcam para PNG data URL. |
| `createBarcodeScanner` | `(videoSelector: string, onDetected: (code: string) => void) => () => void` | Escaneia continuamente códigos QR e de barras do stream de vídeo via BarcodeDetector API; ignora resultados de detecção recebidos após o descarte. |
| `canvasToDataUrl` | `(selector: string, mimeType?: string) => string` | Exporta conteudo de elemento canvas como data URL base64. |
| `createCanvasRecorder` | `(canvasSelector: string, mimeType?: string) => (action: string) => Promise<Result<string, WebError>>` | Grava animação de canvas HTML5 em fluxo de vídeo, retorna uma URL blob de download e informa falhas de configuração, estado, gravação e codificação. O owner encerra as tracks ativas ao ser descartado. |
| `resizeImage` | `(dataUrl: string, maxW: i32, maxH: i32, quality?: f64) => Promise<Result<string, WebError>>` | Redimensiona a imagem no cliente via canvas HTML5 preservando a proporção ou retorna erro estruturado de decodificação, dimensões, canvas ou transformação. |
| `cropImage` | `(dataUrl: string, x: i32, y: i32, w: i32, h: i32) => Promise<Result<string, WebError>>` | Recorta uma região retangular da imagem no cliente e gera uma PNG data URL ou retorna erro estruturado de decodificação, limites, canvas ou transformação. |
| `extractDominantColor` | `(dataUrl: string) => Promise<Result<string, WebError>>` | Amostra dados de pixels de data URL de imagem e extrai codigo hex da cor RGB dominante. |

## Resultados estruturados de operações do navegador

Os helpers IndexedDB usam `ERR_WEB_INDEXEDDB_UNSUPPORTED`, `ERR_WEB_INDEXEDDB_OPEN_FAILED` e `ERR_WEB_INDEXEDDB_TRANSACTION_FAILED`; cache miss ainda resulta com sucesso em uma string vazia, e falhas de abertura/transação não se passam por dado vazio ou gravação bem-sucedida. A captura de câmera e microfone usa `ERR_WEB_MEDIA_UNSUPPORTED`, `ERR_WEB_MEDIA_SECURE_CONTEXT`, `ERR_WEB_MEDIA_PERMISSION_DENIED`, `ERR_WEB_MEDIA_ABORTED` e `ERR_WEB_MEDIA_REQUEST_FAILED`; a captura de tela usa os códigos correspondentes com prefixo `ERR_WEB_DISPLAY_CAPTURE_`. Ambas exigem contexto seguro e ativação do usuário; a captura de tela também exige uma nova escolha do usuário em cada solicitação.

`resizeImage`, `cropImage` e `extractDominantColor` retornam `Promise<Result<string, WebError>>`; falhas ao decodificar a imagem ou usar o canvas não retornam mais a origem como se a transformação tivesse sido bem-sucedida. Elas usam `ERR_WEB_IMAGE_CANVAS_UNSUPPORTED`, `ERR_WEB_IMAGE_DECODE_FAILED`, `ERR_WEB_IMAGE_DIMENSIONS_INVALID`, `ERR_WEB_IMAGE_CROP_OUT_OF_BOUNDS`, `ERR_WEB_IMAGE_CANVAS_CONTEXT_UNAVAILABLE`, `ERR_WEB_IMAGE_CANVAS_FAILED`, `ERR_WEB_IMAGE_TRANSFORM_FAILED`, `ERR_WEB_IMAGE_ENCODE_FAILED`, `ERR_WEB_IMAGE_INVALID_SOURCE` e `ERR_WEB_IMAGE_READ_FAILED`. As dimensões da transformação são limitadas a 16.384 pixels por lado e 64 megapixels para limitar o uso de memória do navegador. As coordenadas do recorte devem permanecer dentro da imagem decodificada.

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

`createCanvasRecorder` retorna `Ok("recording")` ao iniciar, `Ok(blobUrl)` ao parar e `Ok("")` quando `stop` é chamado sem gravação ativa. Chamadas concorrentes a `stop` durante a finalização compartilham o mesmo resultado e a mesma URL blob; um novo início é rejeitado até a finalização terminar. Falhas de configuração, início duplicado, ação inválida, gravação, codificação, MIME não suportado e descarte do owner retornam `Err(WebError)` com códigos estáveis: `ERR_WEB_CANVAS_RECORDER_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_INVALID_SELECTOR`, `ERR_WEB_CANVAS_RECORDER_ELEMENT_NOT_FOUND`, `ERR_WEB_CANVAS_RECORDER_MIME_UNSUPPORTED`, `ERR_WEB_CANVAS_RECORDER_ALREADY_ACTIVE`, `ERR_WEB_CANVAS_RECORDER_INVALID_ACTION`, `ERR_WEB_CANVAS_RECORDER_START_FAILED`, `ERR_WEB_CANVAS_RECORDER_STOP_FAILED`, `ERR_WEB_CANVAS_RECORDER_ENCODE_FAILED` e `ERR_WEB_CANVAS_RECORDER_DISPOSED`. O descarte do owner que criou o recorder interrompe a gravação e suas tracks; revogue uma URL blob retornada com `revokeBlobUrl` quando ela deixar de ser necessária.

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
