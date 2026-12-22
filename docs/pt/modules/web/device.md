---
title: Dispositivo e Recursos do Navegador
description: Leia tela, bateria, localização e hardware, peça permissões e use tela cheia, compartilhamento e notificações no tyrus:web.
---

# Dispositivo e Recursos do Navegador

Estas funções descrevem o dispositivo e o navegador e acessam recursos que exigem uma permissão ou um gesto do usuário.

## Funções

| Função | Assinatura | Descrição |
|--------|------------|-----------|
| `getUserAgent` | `() => string` | Retorna a identificação do user agent do navegador. |
| `getLanguage` | `() => string` | Retorna o idioma preferencial configurado no navegador. |
| `getPreferredLanguages` | `() => string[]` | Retorna lista de idiomas preferidos do usuario em ordem de prioridade. |
| `getScreenInfo` | `() => ScreenInfo` | Retorna dimensões físicas da tela e profundidade de cor. |
| `getScreenOrientation` | `() => string` | Retorna o tipo de orientacao da tela (por exemplo landscape-primary). |
| `lockScreenOrientation` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloqueia a orientação da tela ou retorna um erro estruturado para API sem suporte, contexto inseguro, orientação inválida ou contexto de navegação não elegível. |
| `unlockScreenOrientation` | `() => void` | Libera bloqueios de orientacao da tela. |
| `createScreenOrientationLock` | `(orientation: string) => Promise<Result<boolean, WebError>>` | Bloqueia a orientação da tela para retrato ou paisagem ou retorna um erro estruturado do navegador. |
| `unlockScreenOrientationLock` | `() => void` | Desbloqueia orientacao da tela retornando o controle para a rotacao automatica do sistema. |
| `getDevicePixelRatio` | `() => f64` | Retorna multiplicador de resolucao de proporcao de pixel do dispositivo. |
| `getDisplayRefreshRate` | `() => Promise<i32>` | Mede a taxa de atualização do monitor em Hertz por amostragem de quadros e retorna `60` quando o navegador não fornece `requestAnimationFrame`. |
| `isHdrSupported` | `() => boolean` | Verifica se o display atual suporta conteudo de alta faixa dinamica (HDR). |
| `isFoldableDevice` | `() => boolean` | Detecta dispositivos de tela dupla e dobraveis usando media queries CSS screen-spanning. |
| `isTouchDevice` | `() => boolean` | Detecta se o dispositivo suporta interacoes de toque em tela. |
| `isTouchScreenDevice` | `() => boolean` | Detecta se o dispositivo possui hardware de entrada por toque via navigator.maxTouchPoints. |
| `getHardwareConcurrency` | `() => i32` | Retorna o numero de nucleos logicos do processador disponiveis no navegador. |
| `getDeviceCpuCores` | `() => i32` | Retorna a contagem de processadores lógicos de `navigator.hardwareConcurrency` ou `0` quando o valor não está disponível. |
| `getDeviceMemory` | `() => f64` | Retorna a quantidade aproximada de memoria RAM em gigabytes. |
| `getMemoryUsageInfo` | `() => string` | Retorna metricas de heap JS (usado, total e limite de heap) em string JSON. |
| `getBattery` | `() => Promise<Result<BatteryInfo, WebError>>` | Retorna o status da bateria ou um erro estruturado de suporte/leitura. |
| `getBatteryStatus` | `() => Promise<Result<string, WebError>>` | Retorna o status da bateria em JSON ou um erro estruturado de suporte ou leitura. |
| `isLowPowerMode` | `() => boolean` | Usa a preferência de movimento reduzido como indicação; não detecta bateria nem modo de energia do sistema operacional. |
| `getCurrentPosition` | `() => Promise<Result<GeoPosition, WebError>>` | Obtém a posição geográfica atual ou retorna um erro estruturado do navegador. |
| `watchPosition` | `(callback: (pos: GeoPosition) => void) => i32` | Monitora continuamente a posicao geografica do dispositivo. |
| `clearWatch` | `(watchId: i32) => void` | Cancela o monitoramento de posicao geografica. |
| `isGeolocationSupported` | `() => boolean` | Verifica se os sensores de posicionamento geografico do dispositivo estao disponiveis. |
| `calculateGeoDistance` | `(lat1: f64, lon1: f64, lat2: f64, lon2: f64) => f64` | Calcula distancia geodesica entre duas coordenadas em metros pela formula de Haversine. |
| `getDeviceHeading` | `() => f64` | Retorna o rumo magnético mais recente da bússola em graus de 0.0 a 360.0. Quando chamado sob um owner ativo, compartilha um listener de orientação e o remove quando o último owner é descartado; fora de um owner, retorna a leitura atual sem assinar o evento. |
| `deviceOrientation` | `(callback: (alpha: f64, beta: f64, gamma: f64) => void) => () => void` | Monitora orientacao do dispositivo com descarte automatico. |
| `deviceMotion` | `(callback: (accelX: f64, accelY: f64, accelZ: f64) => void) => () => void` | Monitora telemetria de aceleracao do dispositivo. |
| `vibrate` | `(durationMs: i32) => boolean` | Aciona vibração no dispositivo se o hardware for suportado. |
| `vibrateDevicePattern` | `(patternCsv: string) => boolean` | Dispara padrao complexo de pulsos de vibracao em dispositivos moveis compativeis. |
| `requestFullscreen` | `() => Promise<Result<void, WebError>>` | Solicita o modo de tela cheia e informa API indisponível, contexto inseguro, cancelamento ou falha do navegador. |
| `exitFullscreen` | `() => Promise<Result<void, WebError>>` | Encerra o modo de tela cheia e informa API indisponível ou falhas do navegador. |
| `isFullscreen` | `() => boolean` | Retorna true se o documento estiver atualmente em modo tela cheia. |
| `requestPointerLock` | `(selector: string) => Promise<Result<boolean, WebError>>` | Solicita o bloqueio de captura do ponteiro; API sem suporte, seletor inválido, elemento ausente ou falta de ativação do usuário retornam erros estruturados. |
| `exitPointerLock` | `() => void` | Libera bloqueio de captura de ponteiro ativo. |
| `isPointerLocked` | `() => boolean` | Verifica se o bloqueio de ponteiro esta ativo em algum elemento. |
| `createPointerLock` | `(selector: string, onMove: (dx: f64, dy: f64) => void) => () => void` | Aprisiona cursor do mouse dentro de elemento para movimentacao 3D e manipulacao de canvas. |
| `isPointerLockActive` | `() => boolean` | Verifica se o travamento de ponteiro do mouse esta atualmente ativo em algum elemento. |
| `getGamepadCount` | `() => i32` | Retorna contagem de gamepads fisicos atualmente conectados. |
| `createGamepad` | `(gamepadIndex?: i32) => () => string` | Consulta posicoes de eixos e botoes de gamepad conectado como string JSON. |
| `requestWakeLock` | `() => Promise<Result<boolean, WebError>>` | Solicita uma trava de tela e informa falhas de suporte, contexto inseguro, permissão ou cancelamento. |
| `releaseWakeLock` | `() => Promise<Result<void, WebError>>` | Libera uma trava de tela ativa e informa falhas na liberação. |
| `keepScreenAwake` | `(enable: boolean) => Promise<Result<boolean, WebError>>` | Solicita ou libera o Screen Wake Lock; API indisponível, contexto inseguro e falhas de solicitação ou liberação retornam erros estruturados. |
| `isScreenWakeLockSupported` | `() => boolean` | Verifica se a API Screen Wake Lock e suportada pelo sistema operacional e navegador. |
| `queryPermission` | `(name: string) => Promise<Result<string, WebError>>` | Consulta uma permissão do navegador e diferencia o estado da permissão de APIs indisponíveis e falhas na consulta. |
| `requestNotificationPermission` | `() => Promise<Result<string, WebError>>` | Solicita autorização ao usuário para exibir notificações do sistema e informa falhas do navegador com códigos estáveis. |
| `showNotification` | `(title: string, body: string) => void` | Exibe uma notificação nativa do sistema operacional. |
| `createSystemNotification` | `(title: string, body?: string, iconUrl?: string) => Promise<Result<boolean, WebError>>` | Exibe uma notificação; permissão negada, API indisponível, título inválido e falhas do navegador retornam erros estruturados. |
| `isNotificationsSupported` | `() => boolean` | Verifica se notificacoes push desktop e mobile sao suportadas. |
| `setAppBadge` | `(count: i32) => Promise<Result<void, WebError>>` | Define o indicador do ícone do aplicativo ou retorna erros estruturados de suporte, segurança e navegador. |
| `clearAppBadge` | `() => Promise<Result<void, WebError>>` | Limpa o indicador do ícone do aplicativo ou retorna erros estruturados de suporte, segurança e navegador. |
| `share` | `(title: string, text: string, url: string) => Promise<Result<void, WebError>>` | Abre o compartilhamento nativo e retorna erros estruturados de suporte, contexto inseguro, cancelamento, permissão ou navegador. |
| `canShare` | `() => boolean` | Retorna true se o dispositivo suportar compartilhamento nativo. |
| `createWebShareTarget` | `(title: string, text?: string, url?: string) => Promise<Result<boolean, WebError>>` | Abre o compartilhamento nativo; API indisponível, cancelamento do usuário e falhas do navegador retornam erros estruturados. |
| `isWebShareSupported` | `() => boolean` | Verifica se a Web Share API nativa esta disponivel no ambiente de execucao. |
| `registerServiceWorker` | `(scriptUrl: string) => Promise<Result<void, WebError>>` | Registra um Service Worker ou retorna um erro estruturado do navegador; o funcionamento offline depende da implementação do worker. |
| `unregisterServiceWorker` | `() => Promise<Result<boolean, WebError>>` | Remove o registro do Service Worker e informa falhas de consulta ou remoção. |
| `isServiceWorkerSupported` | `() => boolean` | Verifica se Service Workers em segundo plano e recursos PWA estao disponiveis. |
| `isWebGlSupported` | `() => boolean` | Verifica se o ambiente do navegador suporta renderizacao WebGL por hardware. |
| `isWebGpuSupported` | `() => boolean` | Verifica se o mecanismo do navegador suporta graficos WebGPU de ultima geracao. |
| `isWasmSupported` | `() => boolean` | Verifica se a execucao de WebAssembly e suportada nativamente pelo runtime. |
| `isWebAudioSupported` | `() => boolean` | Verifica se o contexto da Web Audio API e suportado. |
| `isPictureInPictureSupported` | `() => boolean` | Verifica se o modo Picture-in-Picture de video e suportado pelo navegador. |
| `isPictureInPictureActive` | `() => boolean` | Verifica se algum elemento de video esta em modo Picture-in-Picture. |
| `createEyeDropperPicker` | `() => Promise<Result<string, WebError>>` | Abre a ferramenta EyeDropper do navegador e retorna uma cor ou um erro estruturado de suporte, contexto, cancelamento ou operação. |
| `isEyeDropperAvailable` | `() => boolean` | Verifica se a API EyeDropper de captura de cor na tela e suportada nativamente. |

Os utilitários de metadados retornam valores das APIs disponíveis no navegador. Quando uma API não existe, dimensões de tela, memória, núcleos de CPU e métricas de rede desconhecidos usam zero; tipo de rede usa `unknown`; user agent e idioma usam string vazia; e a lista de idiomas usa lista vazia. Conectividade, visibilidade e foco do documento retornam `false`. `isLowPowerMode` atualmente usa a preferência de movimento reduzido como indicação e não detecta bateria nem o modo de energia do sistema operacional. `isWasmSupported` consulta o suporte a WebAssembly do runtime JavaScript.

## Resultados estruturados de operações do navegador

`getCurrentPosition`, `getBattery`, `requestWakeLock`, `releaseWakeLock`, `registerServiceWorker` e `unregisterServiceWorker` são resolvidas com `Ok(value)` em caso de sucesso e `Err(WebError)` em caso de falha; falhas recuperáveis não rejeitam essas Promises. `WebError.code` é estável para a lógica do programa: geolocalização usa `ERR_WEB_GEOLOCATION_UNSUPPORTED`, `ERR_WEB_GEOLOCATION_SECURE_CONTEXT`, `ERR_WEB_GEOLOCATION_PERMISSION_DENIED`, `ERR_WEB_GEOLOCATION_TIMEOUT` e `ERR_WEB_GEOLOCATION_FAILED`; bateria usa `ERR_WEB_BATTERY_UNSUPPORTED` e `ERR_WEB_BATTERY_READ_FAILED`; Wake Lock usa `ERR_WEB_WAKE_LOCK_UNSUPPORTED`, `ERR_WEB_WAKE_LOCK_SECURE_CONTEXT`, `ERR_WEB_WAKE_LOCK_REQUEST_FAILED`, `ERR_WEB_WAKE_LOCK_ABORTED` e `ERR_WEB_WAKE_LOCK_RELEASE_FAILED`; Service Worker usa `ERR_WEB_SERVICE_WORKER_UNSUPPORTED`, `ERR_WEB_SERVICE_WORKER_SECURE_CONTEXT`, `ERR_WEB_SERVICE_WORKER_REGISTER_FAILED` e `ERR_WEB_SERVICE_WORKER_UNREGISTER_FAILED`. O helper JSON legado `getBatteryStatus` também retorna `Result<string, WebError>`; sua string JSON de sucesso usa os mesmos códigos de erro da bateria. Tela cheia usa `ERR_WEB_FULLSCREEN_UNSUPPORTED`, `ERR_WEB_FULLSCREEN_SECURE_CONTEXT`, `ERR_WEB_FULLSCREEN_ABORTED`, `ERR_WEB_FULLSCREEN_REQUEST_FAILED` e `ERR_WEB_FULLSCREEN_EXIT_FAILED`. Compartilhamento usa `ERR_WEB_SHARE_UNSUPPORTED`, `ERR_WEB_SHARE_SECURE_CONTEXT`, `ERR_WEB_SHARE_ABORTED`, `ERR_WEB_SHARE_PERMISSION_DENIED` e `ERR_WEB_SHARE_FAILED`; indicadores de aplicativo usam `ERR_WEB_BADGE_UNSUPPORTED`, `ERR_WEB_BADGE_SECURE_CONTEXT`, `ERR_WEB_BADGE_SET_FAILED` e `ERR_WEB_BADGE_CLEAR_FAILED`. Cache Storage usa `ERR_WEB_CACHE_UNSUPPORTED`, `ERR_WEB_CACHE_SECURE_CONTEXT`, `ERR_WEB_CACHE_PUT_FAILED`, `ERR_WEB_CACHE_MATCH_FAILED` e `ERR_WEB_CACHE_DELETE_FAILED`. EyeDropper usa `ERR_WEB_EYEDROPPER_UNSUPPORTED`, `ERR_WEB_EYEDROPPER_SECURE_CONTEXT`, `ERR_WEB_EYEDROPPER_ABORTED` e `ERR_WEB_EYEDROPPER_FAILED`; a captura de tela usa `ERR_WEB_SCREENSHOT_UNSUPPORTED`, `ERR_WEB_SCREENSHOT_INVALID_SELECTOR`, `ERR_WEB_SCREENSHOT_TARGET_NOT_FOUND`, `ERR_WEB_SCREENSHOT_CANVAS_UNAVAILABLE`, `ERR_WEB_SCREENSHOT_DIMENSIONS_INVALID` e `ERR_WEB_SCREENSHOT_RENDER_FAILED`.

## Requisitos das APIs do Navegador

Os recursos do navegador têm diferentes requisitos de segurança e permissão. Acione APIs que exigem ativação transitória diretamente em um evento do usuário e trate a negação ou a falta de suporte na aplicação.

| Recurso do navegador | Requisitos |
|----------------------|------------|
| [Geolocalização](https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API) | Contexto seguro e permissão do usuário; a API não exige ativação transitória do usuário. |
| [Câmera e microfone](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia) | Contexto seguro e permissão explícita do usuário; o navegador e a Permissions Policy podem negar o acesso. |
| [Captura de tela](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getDisplayMedia) | Contexto seguro, ativação transitória do usuário e uma nova escolha do usuário em cada solicitação de captura. |
| [Escrita na área de transferência](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/writeText) | Contexto seguro; navegadores podem exigir ativação transitória ou permissão para a área de transferência. |
| [Notificações](https://developer.mozilla.org/en-US/docs/Web/API/Notifications_API) | Contexto seguro e permissão do usuário; solicite a permissão em resposta a um gesto do usuário. |
| [Web Share](https://developer.mozilla.org/en-US/docs/Web/API/Web_Share_API) | Contexto seguro, ativação transitória do usuário e permissão na Permissions Policy `web-share`; o suporte varia conforme o navegador e o dispositivo. |
| [Tela cheia](https://developer.mozilla.org/en-US/docs/Web/API/Element/requestFullscreen) | Contexto seguro, ativação transitória do usuário e permissão na Permissions Policy `fullscreen`. |

`requestNotificationPermission` e `queryPermission` usam o mesmo contrato `Promise<Result<string, WebError>>`. Um estado de permissão resolvido, como `"denied"`, é um valor `Ok`; `Err` representa API indisponível, contexto inseguro, nome de permissão inválido, solicitação rejeitada ou consulta com falha. Solicite a permissão de notificação em resposta a um gesto do usuário. Os códigos são `ERR_WEB_NOTIFICATION_UNSUPPORTED`, `ERR_WEB_NOTIFICATION_SECURE_CONTEXT`, `ERR_WEB_NOTIFICATION_PERMISSION_DENIED`, `ERR_WEB_NOTIFICATION_REQUEST_FAILED`, `ERR_WEB_PERMISSION_QUERY_UNSUPPORTED`, `ERR_WEB_PERMISSION_SECURE_CONTEXT`, `ERR_WEB_PERMISSION_INVALID_NAME`, `ERR_WEB_PERMISSION_NAME_UNSUPPORTED` e `ERR_WEB_PERMISSION_QUERY_FAILED`.

O harness de integração no navegador foi executado no Google Chrome 157.0.8103.78 e valida atualizações do DOM por signals, chunks de rota, prefetch, retry e o inspetor de desenvolvimento. Ele não concede nem testa permissões de dispositivos, área de transferência, notificações, compartilhamento ou tela cheia; esses recursos e outras versões de navegador não estão cobertos por esse resultado. Consulte a documentação vinculada da plataforma e teste no navegador e dispositivo de destino antes de depender desses recursos.
