/*
 * Copyright (C) 2026-2027 Zexshia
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

package zr.darkniusx.ui.component

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarData
import androidx.compose.material3.SnackbarDefaults
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Shared snackbar host: standard bar with [portraitBottomPadding] in portrait, compact pill in landscape.
 * In landscape, clears the start cutout, end nav bar, and optionally the pager dock ([landscapeDockClearance]).
 */
@Composable
fun ZenithSnackbarHost(
    hostState: SnackbarHostState,
    modifier: Modifier = Modifier,
    portraitBottomPadding: Dp = 0.dp,
    landscapeDockClearance: Boolean = false
) {
    if (!isLandscapeNav()) {
        SnackbarHost(
            hostState = hostState,
            modifier = modifier.padding(bottom = portraitBottomPadding)
        )
        return
    }

    val navigationBarEnd = WindowInsets.navigationBars.asPaddingValues()
        .calculateRightPadding(LocalLayoutDirection.current)
    val dockClearance = if (landscapeDockClearance) navBarEndClearance() else 0.dp

    SnackbarHost(
        hostState = hostState,
        modifier = modifier.padding(
            start = 16.dp + safeAreaStartInset(),
            end = 16.dp + navigationBarEnd + dockClearance,
            bottom = 16.dp
        ),
        snackbar = { data -> CompactSnackbar(data) }
    )
}

/** Content-sized snackbar for landscape, avoiding the stock bar's full width and 14dp vertical padding. */
@Composable
private fun CompactSnackbar(data: SnackbarData) {
    val visuals = data.visuals
    Surface(
        shape = SnackbarDefaults.shape,
        color = SnackbarDefaults.color,
        contentColor = SnackbarDefaults.contentColor,
        shadowElevation = 6.dp
    ) {
        Row(
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(
                text = visuals.message,
                style = MaterialTheme.typography.bodyMedium,
                maxLines = 3,
                overflow = TextOverflow.Ellipsis
            )
            visuals.actionLabel?.let { label ->
                TextButton(onClick = { data.performAction() }) {
                    Text(
                        text = label,
                        color = SnackbarDefaults.actionColor
                    )
                }
            }
        }
    }
}
