// SPDX-License-Identifier: GPL-2.0-or-later
package org.obsandroid.kmp

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.coroutines.launch

/** Platform-specific Base64 JPEG decoder for live PC OBS Studio preview screenshots. */
expect fun decodeJpegBase64ToImageBitmap(base64: String): ImageBitmap?

/**
 * Compact Connect / Disconnect dialog for OBS Studio PC (obs-websocket v5).
 * Once connected, PC scenes, sources, audio mixer, Studio Mode, filters (common + PC plugins),
 * and settings appear directly inside Compose OBS Studio's own native UI.
 */
@Composable
fun PcRemoteStudioDialog(
    bridge: ObsStudioBridge,
    state: ObsStudioState,
    onConnectedChanged: (Boolean) -> Unit,
    onDismiss: () -> Unit,
    onToast: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var host by remember { mutableStateOf(state.pcRemoteHost) }
    var portText by remember { mutableStateOf(state.pcRemotePort.takeIf { it > 0 }?.toString() ?: "4455") }
    var password by remember { mutableStateOf("") }
    var obscurePassword by remember { mutableStateOf(true) }
    var recent by remember { mutableStateOf<List<String>>(emptyList()) }
    var busy by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf("") }

    LaunchedEffect(Unit) {
        val cfg = bridge.pcRemoteGetSavedConfig()
        if (cfg.host.isNotEmpty()) host = cfg.host
        portText = (if (cfg.port > 0) cfg.port else 4455).toString()
        password = cfg.password
        recent = cfg.recent
    }

    fun doConnect() {
        val h = host.trim()
        val p = portText.trim().toIntOrNull() ?: 4455
        if (h.isEmpty()) {
            errorMsg = "Ingresá la IP de tu PC (ej. 192.168.1.50)."
            return
        }
        scope.launch {
            busy = true
            errorMsg = ""
            val res = bridge.pcRemoteConnect(h, p, password)
            busy = false
            if (res.connected) {
                onToast("Conectado a OBS Studio de PC (${res.host}:${res.port})")
                onConnectedChanged(true)
                onDismiss()
            } else {
                errorMsg = res.error.ifEmpty { "No se pudo conectar al OBS Studio del PC." }
            }
        }
    }

    fun doDisconnect() {
        scope.launch {
            busy = true
            bridge.pcRemoteDisconnect()
            busy = false
            onToast("Desconectado de OBS PC · Volviste al celular")
            onConnectedChanged(false)
            onDismiss()
        }
    }

    Dialog(
        onDismissRequest = { if (!busy) onDismiss() },
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.92f)
                .widthIn(max = 520.dp),
            shape = RoundedCornerShape(16.dp),
            color = ObsColors.Surface,
            border = androidx.compose.foundation.BorderStroke(1.dp, ObsColors.SurfaceBorder),
        ) {
            Column(
                modifier = Modifier
                    .padding(16.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(
                        Icons.Default.DesktopWindows,
                        contentDescription = null,
                        tint = if (state.pcRemoteMode) ObsColors.OkGreen else ObsColors.Accent,
                        modifier = Modifier.size(20.dp),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        if (state.pcRemoteMode) "Conectado a OBS de PC" else "Conectar a OBS Studio de PC",
                        color = ObsColors.TextPrimary,
                        fontWeight = FontWeight.Bold,
                        fontSize = 15.5.sp,
                        modifier = Modifier.weight(1f),
                    )
                    IconButton(onClick = { if (!busy) onDismiss() }, modifier = Modifier.size(30.dp)) {
                        Icon(Icons.Default.Close, contentDescription = "Cerrar", tint = ObsColors.TextSecondary)
                    }
                }

                Text(
                    if (state.pcRemoteMode) {
                        "Las escenas, fuentes, mezclador de audio, modo estudio, filtros y ajustes de tu OBS de PC (${state.pcRemoteHost}:${state.pcRemotePort}${if (state.pcObsVersion.isNotEmpty()) " · OBS ${state.pcObsVersion}" else ""}) están integrados en esta interfaz."
                    } else {
                        "Al conectarte, las escenas, fuentes, mezclador de audio, modo estudio, filtros (comunes y de PC) y ajustes de tu OBS de PC aparecerán directamente dentro de OBS Studio en tu celular."
                    },
                    color = ObsColors.TextSecondary,
                    fontSize = 12.sp,
                )

                if (!state.pcRemoteMode) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(ObsColors.BgCanvas)
                            .border(1.dp, ObsColors.SurfaceBorder, RoundedCornerShape(8.dp))
                            .padding(10.dp),
                    ) {
                        Text(
                            "En tu PC: OBS Studio → Herramientas → Ajustes del servidor WebSocket → Habilitar servidor WebSocket (puerto 4455).",
                            color = ObsColors.TextSecondary,
                            fontSize = 11.5.sp,
                        )
                    }
                }

                if (recent.isNotEmpty()) {
                    Row(
                        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        recent.forEach { entry ->
                            AssistChip(
                                onClick = {
                                    if (!busy) {
                                        val idx = entry.lastIndexOf(':')
                                        if (idx > 0) {
                                            host = entry.substring(0, idx)
                                            portText = entry.substring(idx + 1)
                                        } else {
                                            host = entry
                                        }
                                    }
                                },
                                label = { Text(entry, fontSize = 11.sp) },
                            )
                        }
                    }
                }

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                    OutlinedTextField(
                        value = host,
                        onValueChange = { host = it },
                        enabled = !busy,
                        label = { Text("IP o host del PC") },
                        placeholder = { Text("192.168.1.50") },
                        singleLine = true,
                        modifier = Modifier.weight(2.4f),
                    )
                    OutlinedTextField(
                        value = portText,
                        onValueChange = { portText = it },
                        enabled = !busy,
                        label = { Text("Puerto") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                }

                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it },
                    enabled = !busy,
                    label = { Text("Contraseña WebSocket (opcional)") },
                    singleLine = true,
                    visualTransformation = if (obscurePassword) PasswordVisualTransformation() else VisualTransformation.None,
                    trailingIcon = {
                        IconButton(onClick = { obscurePassword = !obscurePassword }) {
                            Icon(
                                if (obscurePassword) Icons.Default.Visibility else Icons.Default.VisibilityOff,
                                contentDescription = "Mostrar/ocultar",
                                tint = ObsColors.TextSecondary,
                            )
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                )

                if (errorMsg.isNotEmpty()) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(8.dp))
                            .background(ObsColors.LiveRed.copy(alpha = 0.16f))
                            .border(1.dp, ObsColors.LiveRed, RoundedCornerShape(8.dp))
                            .padding(8.dp),
                    ) {
                        Text(errorMsg, color = ObsColors.TextPrimary, fontSize = 11.5.sp)
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (state.pcRemoteMode) {
                        OutlinedButton(
                            onClick = ::doDisconnect,
                            enabled = !busy,
                            colors = ButtonDefaults.outlinedButtonColors(contentColor = ObsColors.LiveRed),
                        ) {
                            Icon(Icons.Default.LinkOff, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("Desconectar", fontSize = 12.sp)
                        }
                    }
                    TextButton(onClick = onDismiss, enabled = !busy) {
                        Text("Cerrar")
                    }
                    Button(
                        onClick = ::doConnect,
                        enabled = !busy,
                        colors = ButtonDefaults.buttonColors(containerColor = ObsColors.Accent),
                    ) {
                        if (busy) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(14.dp),
                                strokeWidth = 2.dp,
                                color = Color.White,
                            )
                            Spacer(Modifier.width(6.dp))
                        }
                        Text(if (state.pcRemoteMode) "Reconectar" else "Conectar", fontSize = 12.5.sp)
                    }
                }
            }
        }
    }
}
