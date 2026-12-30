/*
 * Copyright (C) 2026 Raffxzr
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

@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.screens

import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.rounded.Clear
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import zr.darkniusx.R
import zr.darkniusx.data.AppsListResponse
import zr.darkniusx.data.CleanerStatus
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.data.DozeStatus
import zr.darkniusx.data.FlushStatus
import zr.darkniusx.data.FocusStatus
import zr.darkniusx.data.FstrimStatus
import zr.darkniusx.data.LodStatus
import zr.darkniusx.data.SpoofStatus
import zr.darkniusx.data.ThermalStatus
import zr.darkniusx.ui.component.appBarFade
import zr.darkniusx.ui.component.gamepadNotFocusable
import zr.darkniusx.ui.theme.azShape
import kotlin.math.roundToInt

fun formatThermalSummary(context: Context, status: ThermalStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val runtime = status.runtime
    if (runtime.safetyTripped) {
        val trippedTemp = runtime.safetyTrippedTempC ?: runtime.batteryTempC
        return if (trippedTemp != null) {
            context.getString(R.string.tools_status_thermal_safety_cutoff_temp, trippedTemp.roundToInt())
        } else {
            context.getString(R.string.tools_status_thermal_safety_cutoff)
        }
    }
    if (runtime.safetySensorUnavailable) {
        return context.getString(R.string.tools_status_thermal_sensor_blocked)
    }
    if (runtime.engaged) {
        val battTemp = runtime.batteryTempC
        return if (battTemp != null) {
            context.getString(R.string.tools_status_thermal_active_temp, battTemp.roundToInt())
        } else {
            context.getString(R.string.tools_status_thermal_active)
        }
    }
    return when (status.config.mode) {
        "auto" -> {
            val count = status.config.packages.size
            if (count > 0) {
                context.getString(R.string.tools_status_thermal_auto_apps, count)
            } else {
                context.getString(R.string.tools_status_thermal_auto_none)
            }
        }
        "static" -> context.getString(R.string.tools_status_thermal_static_idle)
        else -> context.getString(R.string.tools_status_thermal_off)
    }
}

fun formatSpoofSummary(context: Context, status: SpoofStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    if (!status.zygisk.detected) {
        return context.getString(R.string.tools_status_spoof_no_zygisk)
    }
    if (status.zygisk.rebootRequired) {
        return context.getString(R.string.tools_status_spoof_reboot)
    }
    val provider = DarkniusToolsRepository.formatZygiskProviderName(status.zygisk.provider)
    return if (status.activeCount > 0) {
        context.getString(R.string.tools_status_spoof_active, provider, status.activeCount)
    } else {
        context.getString(R.string.tools_status_spoof_active_none, provider)
    }
}

fun formatLodSummary(context: Context, status: LodStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    if (status.level <= 0) return context.getString(R.string.tools_status_off)
    if (!status.effectiveActive && status.scope == "selected") {
        return context.getString(R.string.tools_status_lod_pending, status.level)
    }
    val scopeLabel = if (status.scope == "global") {
        context.getString(R.string.lod_scope_global)
    } else {
        "${status.packages.size}"
    }
    return context.getString(R.string.tools_status_lod_active, status.level, scopeLabel)
}

fun formatFlushSummary(context: Context, status: FlushStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    return context.getString(R.string.tools_status_ram_short, status.memAvailableMb, status.memTotalMb)
}

fun formatFocusSummary(context: Context, status: FocusStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    if (status.runtime.engaged) {
        return context.getString(R.string.tools_status_focus_active, status.runtime.restrictedCount)
    }
    return when (status.config.mode) {
        "auto" -> context.getString(R.string.tools_status_focus_auto, status.config.whitelist.size)
        "manual" -> context.getString(R.string.tools_status_focus_active, status.runtime.restrictedCount)
        else -> context.getString(R.string.tools_status_focus_off)
    }
}

internal fun cleanerIntervalLabel(context: Context, minutes: Long): String {
    return when (minutes) {
        0L -> context.getString(R.string.cleaner_schedule_off)
        60L -> context.getString(R.string.cleaner_schedule_1h)
        180L -> context.getString(R.string.cleaner_schedule_3h)
        360L -> context.getString(R.string.cleaner_schedule_6h)
        720L -> context.getString(R.string.cleaner_schedule_12h)
        1440L -> context.getString(R.string.cleaner_schedule_24h)
        else -> context.getString(R.string.cleaner_schedule_custom, minutes)
    }
}

fun formatCleanerSummary(context: Context, status: CleanerStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val interval = cleanerIntervalLabel(context, status.intervalMinutes)
    val lastRun = status.lastRun
    return if (lastRun != null) {
        context.getString(
            R.string.tools_status_cleaner_with_run,
            interval,
            DarkniusToolsRepository.formatBytes(lastRun.bytesReclaimed)
        )
    } else {
        context.getString(R.string.tools_status_cleaner_summary, interval, status.excludedPackages.size)
    }
}

fun formatFstrimSummary(context: Context, status: FstrimStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val mounts = status.writableMounts.size
    val lastRun = status.lastRun
    return if (lastRun != null) {
        context.getString(
            R.string.tools_status_fstrim_with_run,
            mounts,
            DarkniusToolsRepository.formatBytes(lastRun.trimmedBytes)
        )
    } else {
        context.getString(R.string.tools_status_fstrim_mounts, mounts)
    }
}

fun formatDozeSummary(context: Context, status: DozeStatus?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val on = context.getString(R.string.tools_status_on)
    val off = context.getString(R.string.tools_status_off)
    return context.getString(
        R.string.tools_status_doze_summary,
        if (status.gmsDozeEnabled) on else off,
        if (status.deepSleepEnabled) on else off,
        status.patchedCount
    )
}

internal fun formatRootManagerName(raw: String): String {
    return when (raw.lowercase()) {
        "kernelsu" -> "KernelSU"
        "apatch" -> "APatch"
        "magisk" -> "Magisk"
        else -> raw
    }
}

fun formatAppsSummary(context: Context, status: AppsListResponse?): String {
    if (status == null) return context.getString(R.string.tools_status_unknown)
    val frozenCount = status.packages.count { it.frozen }
    val debloatedCount = status.packages.count { it.debloated }
    return context.getString(
        R.string.tools_status_apps_summary,
        formatRootManagerName(status.rootManager),
        frozenCount,
        debloatedCount
    )
}

@Composable
fun ToolSubTopAppBar(
    title: String,
    onBack: () -> Unit,
    scrollBehavior: TopAppBarScrollBehavior,
    actions: @Composable RowScope.() -> Unit = {}
) {
    val colorScheme = MaterialTheme.colorScheme
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .gamepadNotFocusable()
            .appBarFade(colorScheme.surface, scrollBehavior.state.overlappedFraction)
            .statusBarsPadding()
    ) {
        TopAppBar(
            title = {
                Text(
                    text = title,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            },
            navigationIcon = {
                IconButton(
                    onClick = onBack,
                    modifier = Modifier.focusProperties { canFocus = false }
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Filled.ArrowBack,
                        contentDescription = stringResource(R.string.cd_back)
                    )
                }
            },
            actions = actions,
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = Color.Transparent,
                scrolledContainerColor = Color.Transparent
            ),
            scrollBehavior = scrollBehavior,
            windowInsets = WindowInsets(0, 0, 0, 0)
        )
    }
}

@Composable
fun ToolSectionTitle(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(start = 12.dp, end = 12.dp, top = 16.dp, bottom = 8.dp)
    )
}

@Composable
fun ToolErrorCard(
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    title: String = stringResource(R.string.tools_error_title)
) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = azShape(24.dp),
        color = scheme.errorContainer,
        contentColor = scheme.onErrorContainer
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.ErrorOutline,
                    contentDescription = null,
                    modifier = Modifier.size(22.dp)
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold
                )
            }
            Text(
                text = message,
                style = MaterialTheme.typography.bodySmall
            )
            OutlinedButton(
                onClick = onRetry,
                modifier = Modifier.heightIn(min = 48.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.Refresh,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(stringResource(R.string.tools_retry))
            }
        }
    }
}

@Composable
fun ToolRebootBanner(
    onRebootClick: () -> Unit,
    modifier: Modifier = Modifier,
    title: String = stringResource(R.string.tools_reboot_banner_title),
    body: String = stringResource(R.string.tools_reboot_banner_body)
) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = azShape(24.dp),
        color = scheme.tertiaryContainer,
        contentColor = scheme.onTertiaryContainer
    ) {
        Column(
            modifier = Modifier.padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.RestartAlt,
                    contentDescription = null,
                    modifier = Modifier.size(22.dp)
                )
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Bold
                )
            }
            Text(
                text = body,
                style = MaterialTheme.typography.bodySmall
            )
            FilledTonalButton(
                onClick = onRebootClick,
                modifier = Modifier.heightIn(min = 48.dp),
                colors = ButtonDefaults.filledTonalButtonColors(
                    containerColor = scheme.tertiary,
                    contentColor = scheme.onTertiary
                )
            ) {
                Icon(
                    imageVector = Icons.Rounded.RestartAlt,
                    contentDescription = null,
                    modifier = Modifier.size(18.dp)
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(stringResource(R.string.tools_reboot_now))
            }
        }
    }
}

@Composable
fun ToolSearchField(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier
) {
    val scheme = MaterialTheme.colorScheme
    OutlinedTextField(
        value = query,
        onValueChange = onQueryChange,
        placeholder = { Text(placeholder) },
        singleLine = true,
        textStyle = LocalTextStyle.current.copy(textDirection = TextDirection.Ltr),
        leadingIcon = {
            Icon(
                imageVector = Icons.Rounded.Search,
                contentDescription = null,
                tint = scheme.onSurfaceVariant
            )
        },
        trailingIcon = {
            if (query.isNotEmpty()) {
                IconButton(onClick = { onQueryChange("") }) {
                    Icon(
                        imageVector = Icons.Rounded.Clear,
                        contentDescription = stringResource(R.string.cd_clear)
                    )
                }
            }
        },
        shape = azShape(18.dp),
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = scheme.surfaceContainerLow,
            unfocusedContainerColor = scheme.surfaceContainerLow,
            focusedBorderColor = scheme.primary,
            unfocusedBorderColor = scheme.outlineVariant
        ),
        modifier = modifier.fillMaxWidth()
    )
}

@Composable
fun ToolEmptyState(
    message: String,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
    modifier: Modifier = Modifier
) {
    Surface(
        modifier = modifier.fillMaxWidth(),
        shape = azShape(22.dp),
        color = MaterialTheme.colorScheme.surfaceContainerLow
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Text(
                text = message,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center
            )
            if (actionLabel != null && onAction != null) {
                TextButton(
                    onClick = onAction,
                    modifier = Modifier.heightIn(min = 48.dp)
                ) {
                    Text(actionLabel)
                }
            }
        }
    }
}

@Composable
fun ToolBadgePill(
    text: String,
    color: Color,
    modifier: Modifier = Modifier
) {
    Surface(
        color = color.copy(alpha = 0.14f),
        shape = azShape(12.dp),
        modifier = modifier
    ) {
        Text(
            text = text,
            color = color,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp)
        )
    }
}
