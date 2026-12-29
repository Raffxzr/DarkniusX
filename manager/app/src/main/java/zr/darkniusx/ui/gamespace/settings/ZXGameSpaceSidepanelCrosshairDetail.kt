/*
 * Copyright (C) 2026-2027 Zexshia
 * Modified by Raffxzr for DarkniusX
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

package zr.darkniusx.ui.gamespace.settings

import android.content.SharedPreferences
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import zr.darkniusx.R
import zr.darkniusx.ui.component.RegisterGamepadActions
import zr.darkniusx.ui.gamespace.SettingsSwitchCard
import zr.darkniusx.ui.gamespace.playGameSpaceToggleSfx
import zr.darkniusx.ui.sidepanel.RogCrosshairColorAndOutlineSection
import zr.darkniusx.ui.sidepanel.RogCrosshairCustomLayersSection
import zr.darkniusx.ui.sidepanel.RogCrosshairGeometrySliders
import zr.darkniusx.ui.sidepanel.RogCrosshairPositionPad
import zr.darkniusx.ui.sidepanel.RogCrosshairPreset
import zr.darkniusx.ui.sidepanel.RogCrosshairPresetGrid
import zr.darkniusx.ui.sidepanel.RogCrosshairPreviewStage
import zr.darkniusx.ui.sidepanel.SidePanelCrosshairState
import zr.darkniusx.ui.sidepanel.ZXSidePanelConfigStore

@Composable
internal fun GameSpaceSidepanelCrosshairDetail(
    prefs: SharedPreferences,
    packageName: String,
    onBackClick: () -> Unit
) {
    val context = LocalContext.current
    val scheme = MaterialTheme.colorScheme
    val appLabel = remember(packageName) { ZXSidePanelConfigStore.resolveAppLabel(context, packageName) }
    var ch by remember(packageName) {
        mutableStateOf(ZXSidePanelConfigStore.loadPerAppCrosshairConfig(prefs, packageName))
    }

    fun updateCh(transform: (SidePanelCrosshairState) -> SidePanelCrosshairState) {
        val next = transform(ch)
        ch = next
        ZXSidePanelConfigStore.savePerAppCrosshairConfig(prefs, packageName, next)
    }

    val animatedContentAlpha by animateFloatAsState(
        targetValue = if (ch.enabled) 1f else 0.48f,
        animationSpec = tween(durationMillis = 260),
        label = "GameSpaceCrosshairContentAlpha"
    )
    val detailScroll = rememberScrollState()

    fun toggleLayer(key: String) {
        updateCh { cur ->
            when (key) {
                "showDot" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showDot = !cur.showDot, enabled = true)
                "showCross" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showCross = !cur.showCross, enabled = true)
                "showCircle" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showCircle = !cur.showCircle, enabled = true)
                "showAngle" -> cur.copy(style = RogCrosshairPreset.CUSTOM.id, showAngle = !cur.showAngle, enabled = true)
                else -> cur
            }
        }
    }

    BackHandler {
        onBackClick()
    }

    RegisterGamepadActions(
        columnScrollState = detailScroll,
        onBack = { onBackClick(); true }
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(detailScroll)
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        SidepanelSubTabHeader(
            title = appLabel,
            subtitle = stringResource(R.string.crosshair_title),
            onBackClick = onBackClick
        )

        RogCrosshairPreviewStage(
            crosshair = ch,
            compact = false
        )

        SettingsSwitchCard(
            icon = Icons.Rounded.MyLocation,
            title = stringResource(R.string.crosshair_enable_title),
            summary = stringResource(R.string.crosshair_enable_desc, appLabel),
            checked = ch.enabled,
            onCheckedChange = { v -> updateCh { it.copy(enabled = v) } }
        )

        Surface(
            shape = RoundedCornerShape(24.dp),
            color = scheme.surfaceContainerHigh,
            modifier = Modifier
                .fillMaxWidth()
                .alpha(animatedContentAlpha)
        ) {
            Column(modifier = Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                Text(
                    text = stringResource(R.string.crosshair_presets_title),
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                    color = scheme.onSurface
                )
                RogCrosshairPresetGrid(
                    crosshair = ch,
                    enabled = ch.enabled,
                    compact = false,
                    onSelectPreset = { preset ->
                        playGameSpaceToggleSfx(context, true)
                        updateCh { it.copy(style = preset.id, enabled = true) }
                    }
                )
                RogCrosshairCustomLayersSection(
                    crosshair = ch,
                    enabled = ch.enabled,
                    compact = false,
                    onToggleLayer = { key ->
                        playGameSpaceToggleSfx(context, true)
                        toggleLayer(key)
                    }
                )
            }
        }

        Surface(
            shape = RoundedCornerShape(24.dp),
            color = scheme.surfaceContainerHigh,
            modifier = Modifier
                .fillMaxWidth()
                .alpha(animatedContentAlpha)
        ) {
            Column(modifier = Modifier.padding(18.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(
                    text = stringResource(R.string.crosshair_reticle_color),
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.Bold),
                    color = scheme.onSurface
                )
                RogCrosshairColorAndOutlineSection(
                    crosshair = ch,
                    enabled = ch.enabled,
                    compact = false,
                    onSelectColor = { hex ->
                        playGameSpaceToggleSfx(context, true)
                        updateCh { it.copy(colorHex = hex, enabled = true) }
                    },
                    onToggleOutline = {
                        val next = !ch.outline
                        playGameSpaceToggleSfx(context, next)
                        updateCh { it.copy(outline = next) }
                    }
                )
            }
        }

        Surface(
            shape = RoundedCornerShape(24.dp),
            color = scheme.surfaceContainerHigh,
            modifier = Modifier
                .fillMaxWidth()
                .alpha(animatedContentAlpha)
        ) {
            Column(modifier = Modifier.padding(18.dp)) {
                RogCrosshairPositionPad(
                    crosshair = ch,
                    enabled = ch.enabled,
                    compact = false,
                    onNudge = { dx, dy ->
                        updateCh {
                            it.copy(
                                offsetX = (it.offsetX + dx).coerceIn(-120, 120),
                                offsetY = (it.offsetY + dy).coerceIn(-120, 120)
                            )
                        }
                    },
                    onResetOffset = { updateCh { it.copy(offsetX = 0, offsetY = 0) } }
                )
            }
        }

        Surface(
            shape = RoundedCornerShape(24.dp),
            color = scheme.surfaceContainerHigh,
            modifier = Modifier
                .fillMaxWidth()
                .alpha(animatedContentAlpha)
        ) {
            Column(modifier = Modifier.padding(18.dp)) {
                RogCrosshairGeometrySliders(
                    crosshair = ch,
                    enabled = ch.enabled,
                    compact = false,
                    onSizeChange = { v -> updateCh { it.copy(size = v.coerceIn(12f, 64f)) } },
                    onThicknessChange = { v -> updateCh { it.copy(thickness = v.coerceIn(1f, 6f)) } },
                    onGapChange = { v -> updateCh { it.copy(gap = v.coerceIn(0f, 24f)) } },
                    onOpacityChange = { v -> updateCh { it.copy(opacity = v.coerceIn(25, 100)) } },
                    onResetGeometry = {
                        updateCh { it.copy(size = 28f, thickness = 2.5f, gap = 6f, opacity = 95) }
                    }
                )
            }
        }
    }
}
