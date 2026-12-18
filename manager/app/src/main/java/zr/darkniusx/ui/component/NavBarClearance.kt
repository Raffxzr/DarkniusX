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

import android.content.res.Configuration
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.calculateEndPadding
import androidx.compose.foundation.layout.calculateStartPadding
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.material3.MotionScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** True in landscape, where pages drop their top app bar and move its actions to the side dock. */
@Composable
fun isLandscapeNav(): Boolean =
    LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE

/**
 * End-edge clearance for the landscape dock, applied per page so the dock's blur can sample behind it.
 * Only animates on the visible pager page; off-screen pages snap to avoid re-measuring all four lists per frame.
 */
@Composable
fun navBarEndClearance(): Dp {
    val landscape = LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE
    if (!landscape) return 0.dp
    val endInset = WindowInsets.systemBars.union(WindowInsets.displayCutout)
        .asPaddingValues()
        .calculateEndPadding(LocalLayoutDirection.current)
    val target = (if (NavDockState.expanded) NAV_DOCK_WIDTH else NAV_DOCK_HANDLE_WIDTH) + endInset
    val isCurrent = LocalIsCurrentPagerPage.current
    val animated by animateDpAsState(
        targetValue = target,
        animationSpec = MotionScheme.expressive().defaultSpatialSpec(),
        label = "navEndClearance"
    )
    return (if (isCurrent) animated else target) + NAV_DOCK_PAGE_MARGIN
}

/** Gap between page content and the dock; narrower than outer margins because the dock has a hairline seam. */
private val NAV_DOCK_PAGE_MARGIN = 16.dp

/** Bottom clearance for the portrait nav bar (or a plain margin in landscape), plus [navBarInset]. */
@Composable
fun navBarBottomClearance(navBarInset: Dp): Dp =
    if (LocalConfiguration.current.orientation == Configuration.ORIENTATION_LANDSCAPE) {
        16.dp + navBarInset
    } else {
        110.dp + navBarInset
    }

/** Start-edge system/cutout clearance for landscape side cutouts, resolved by layout direction for RTL. */
@Composable
fun safeAreaStartInset(): Dp =
    WindowInsets.systemBars.union(WindowInsets.displayCutout)
        .asPaddingValues()
        .calculateStartPadding(LocalLayoutDirection.current)
