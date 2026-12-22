/*
 * Copyright (C) 2026-2027 Zexshia
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

package zr.darkniusx.ui.subscreens

import androidx.compose.ui.graphics.Shape
import zr.darkniusx.ui.theme.azShape
import zr.darkniusx.ui.theme.azShapeCorners


import zr.darkniusx.ui.navigation.safePopBackStack
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.view.WindowManager
import android.widget.Toast
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.rounded.LibraryBooks
import androidx.compose.material.icons.automirrored.rounded.List
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.outlined.*
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.*
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat
import androidx.navigation.NavController
import com.google.accompanist.drawablepainter.rememberDrawablePainter
import com.topjohnwu.superuser.Shell
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import zr.darkniusx.BuildConfig
import zr.darkniusx.R
import zr.darkniusx.ui.component.*
import zr.darkniusx.ui.component.GamepadStickScrollEffect


// Positional LazyColumn item indices for search jumps; rows are inline and carry no keys.
private val ABOUT_ROW_ITEMS: Map<String, Int> = mapOf(
    "about.collaborators" to 5,
    "about.libraries" to 2,
    "about.licenses" to 2,
    "about.source" to 2,)

@Composable
fun AboutScreen(navController: NavController) {
    val context = LocalContext.current
    val listState = rememberLazyListState()
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState())
    RegisterGamepadActions(
        enabled = true,
        onBack = {
            navController.safePopBackStack()
            true
        },
        scrollState = listState,
        onScrollDelta = { delta ->
            scrollBehavior.state.heightOffset =
                (scrollBehavior.state.heightOffset - delta)
                    .coerceIn(scrollBehavior.state.heightOffsetLimit, 0f)
        },
    )

    val jumpPulse = listState.searchJumpTarget(
        owns = { it.startsWith("about.") },
        indexOf = { id -> ABOUT_ROW_ITEMS[id] }
    )

    val coroutineScope = rememberCoroutineScope()

    val openLink = { url: String ->
        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url))
        context.startActivity(intent)
    }


    Scaffold(
        modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection),
        topBar = { 
            AboutTopAppBar(
                title = stringResource(R.string.section_about),
                onBack = { navController.safePopBackStack() },
                scrollBehavior = scrollBehavior
            ) 
        },
        contentColor = ScaffoldContentColor(),
        containerColor = ScaffoldContainerColor(MaterialTheme.colorScheme.surface)
    ) { innerPadding ->
        LazyColumn(
            state = listState,
            modifier = Modifier
                .fillMaxSize()
                .hazePageSource()
                .gamepadScreenEntry(scopeKey = "subscreen:about"),
            contentPadding = PaddingValues(
                top = innerPadding.calculateTopPadding(),
                start = 16.dp,
                end = 16.dp,
                bottom = 16.dp + WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
            )
        ) {

            item {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 32.dp),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Image(
                        painter = rememberDrawablePainter(
                            context.applicationInfo.loadIcon(context.packageManager)
                        ),
                        contentDescription = stringResource(R.string.app_name),
                        modifier = Modifier
                            .size(96.dp)
                            .clip(azShape(24.dp))
                            .background(MaterialTheme.colorScheme.surfaceVariant)
                    )

                    Spacer(modifier = Modifier.height(16.dp))

                    Text(
                        text = stringResource(id = R.string.app_name),
                        style = MaterialTheme.typography.headlineMedium,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.onSurface
                    )

                    Text(
                        text = stringResource(R.string.str_version_buildconfig_version_na, BuildConfig.VERSION_NAME),
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.primary
                    )

                    Spacer(modifier = Modifier.height(24.dp))

                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        FilledTonalButton(
                            onClick = { openLink("https://github.com/Raffxzr/DarkniusX/issues") },
                            modifier = Modifier.fillMaxWidth(),
                            colors = ButtonDefaults.filledTonalButtonColors(
                                containerColor = MaterialTheme.colorScheme.primaryContainer,
                                contentColor = MaterialTheme.colorScheme.onPrimaryContainer
                            )
                        ) {
                            Icon(
                                painter = painterResource(id = R.drawable.ic_github),
                                contentDescription = null,
                                modifier = Modifier.size(18.dp)
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(stringResource(R.string.str_support_group))
                        }

                        OutlinedButton(
                            onClick = { openLink("https://github.com/Raffxzr/DarkniusX/releases") },
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Icon(
                                painter = painterResource(id = R.drawable.ic_github),
                                contentDescription = null,
                                modifier = Modifier.size(18.dp)
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(stringResource(R.string.str_update_channel))
                        }
                    }
                }
            }


            item {
                AboutSectionTitle(stringResource(R.string.str_open_source))
            }
            item {
                ExpressiveList(
                    content = listOf(
                        {
                            JumpRow(activeId = jumpPulse, entryId = "about.licenses") {
                                ExpressiveListItem(
                                    onClick = { navController.navigate("licensescreen") },
                                    headlineContent = { Text(stringResource(R.string.str_licenses)) },
                                    supportingContent = { Text(stringResource(R.string.str_apache_license_2)) },
                                    leadingContent = { LeadingIcon(icon = Icons.Rounded.Gavel) },
                                    trailingContent = { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null) }
                                )
                            }
                        },
                        {
                            JumpRow(activeId = jumpPulse, entryId = "about.libraries") {
                                ExpressiveListItem(
                                    onClick = { navController.navigate("librariesscreen") },
                                    headlineContent = { Text(stringResource(R.string.str_libraries_used)) },
                                    supportingContent = { Text(stringResource(R.string.str_libraries_hint)) },
                                    leadingContent = { LeadingIcon(icon = Icons.AutoMirrored.Rounded.LibraryBooks) },
                                    trailingContent = { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null) }
                                )
                            }
                        },
                        {
                            JumpRow(activeId = jumpPulse, entryId = "about.source") {
                                ExpressiveListItem(
                                    onClick = { openLink("https://github.com/Raffxzr/DarkniusX") },
                                    headlineContent = { Text(stringResource(R.string.str_source_code)) },
                                    supportingContent = { Text(stringResource(R.string.str_view_the_source_code_on_github)) },
                                    leadingContent = { LeadingIcon(icon = Icons.Rounded.Code) },
                                    trailingContent = { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null) }
                                )
                            }
                        }
                    )
                )
            }

            item {
                AboutSectionTitle(stringResource(R.string.str_maintainer))
            }
            item {
                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                headlineContent = { Text(text = "Raffxzr", fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_creator_maintainer)) },
                                leadingContent = {
                                    Image(
                                        painter = painterResource(R.drawable.avatar_raffxzr),
                                        contentDescription = "Raffxzr",
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier.size(48.dp).clip(CircleShape)
                                    )
                                },
                                trailingContent = {
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        IconButton(onClick = { openLink("https://github.com/Raffxzr") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_github),
                                                contentDescription = stringResource(R.string.cd_github),
                                                modifier = Modifier.size(29.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                        IconButton(onClick = { openLink("https://t.me/Faranzz04") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_telegram),
                                                contentDescription = stringResource(R.string.cd_telegram),
                                                modifier = Modifier.size(26.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                    }
                                }
                            )
                        }
                    )
                )
            }


            item { 
                JumpRow(activeId = jumpPulse, entryId = "about.collaborators", highlightShape = azShape(14.dp)) {
                    AboutSectionTitle(stringResource(R.string.str_collaborators)) 
                }
            }
            item {
                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                headlineContent = { Text(text = stringResource(R.string.str_liliya), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_azenith_creator)) },
                                leadingContent = {
                                    Image(
                                        painter = painterResource(R.drawable.avatar_liliya),
                                        contentDescription = stringResource(R.string.str_liliya),
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier.size(48.dp).clip(CircleShape)
                                    )
                                },
                                trailingContent = {
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        IconButton(onClick = { openLink("https://github.com/Liliya2727") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_github),
                                                contentDescription = stringResource(R.string.cd_github),
                                                modifier = Modifier.size(29.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                        IconButton(onClick = { openLink("https://t.me/Zexshia") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_telegram),
                                                contentDescription = stringResource(R.string.cd_telegram),
                                                modifier = Modifier.size(26.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                    }
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                headlineContent = { Text(text = stringResource(R.string.str_rianixia), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_co_maintainer)) },
                                leadingContent = {
                                    Image(
                                        painter = painterResource(R.drawable.avatar_xia),
                                        contentDescription = stringResource(R.string.str_rianixia),
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier.size(48.dp).clip(CircleShape)
                                    )
                                },
                                trailingContent = {
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        IconButton(onClick = { openLink("https://github.com/ryanistr") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_github),
                                                contentDescription = stringResource(R.string.cd_github),
                                                modifier = Modifier.size(29.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                        IconButton(onClick = { openLink("https://t.me/rianixia") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_telegram),
                                                contentDescription = stringResource(R.string.cd_telegram),
                                                modifier = Modifier.size(26.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                    }
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                headlineContent = { Text(text = stringResource(R.string.str_kanaochar), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_co_maintainer)) },
                                leadingContent = {
                                    Image(
                                        painter = painterResource(R.drawable.avatar_kanao),
                                        contentDescription = stringResource(R.string.str_kanaochar),
                                        contentScale = ContentScale.Crop,
                                        modifier = Modifier.size(48.dp).clip(CircleShape)
                                    )
                                },
                                trailingContent = {
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        IconButton(onClick = { openLink("https://github.com/kanaodnd") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_github),
                                                contentDescription = stringResource(R.string.cd_github),
                                                modifier = Modifier.size(29.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                        IconButton(onClick = { openLink("https://t.me/kanaochar") }) {
                                            Icon(
                                                painter = painterResource(id = R.drawable.ic_telegram),
                                                contentDescription = stringResource(R.string.cd_telegram),
                                                modifier = Modifier.size(26.dp),
                                                tint = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                    }
                                }
                            )
                        }
                    )
                )
            }

            item {
                AboutSectionTitle(stringResource(R.string.str_upstream_credits))
            }
            item {
                ExpressiveList(
                    content = listOf(
                        {
                            ExpressiveListItem(
                                onClick = { openLink("https://github.com/Liliya2727/AZenith") },
                                headlineContent = { Text(text = stringResource(R.string.str_azenith_upstream), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_azenith_upstream_desc)) },
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Code) },
                                trailingContent = { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null) }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { openLink("https://t.me/WeAreRavenS") },
                                headlineContent = { Text(text = stringResource(R.string.str_credit_weare_ravens), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_credit_weare_ravens_desc)) },
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.Memory) },
                                trailingContent = {
                                    IconButton(onClick = { openLink("https://t.me/WeAreRavenS") }) {
                                        Icon(
                                            painter = painterResource(id = R.drawable.ic_telegram),
                                            contentDescription = stringResource(R.string.cd_telegram),
                                            modifier = Modifier.size(24.dp),
                                            tint = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { openLink("https://github.com/taamarin/cleaner") },
                                headlineContent = { Text(text = stringResource(R.string.str_credit_taamarin_cleaner), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_credit_taamarin_cleaner_desc)) },
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.CleaningServices) },
                                trailingContent = {
                                    IconButton(onClick = { openLink("https://github.com/taamarin/cleaner") }) {
                                        Icon(
                                            painter = painterResource(id = R.drawable.ic_github),
                                            contentDescription = stringResource(R.string.cd_github),
                                            modifier = Modifier.size(26.dp),
                                            tint = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { openLink("https://github.com/Skyghost090/Extreme-Gms-Doze") },
                                headlineContent = { Text(text = stringResource(R.string.str_credit_skyghost090), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_credit_skyghost090_desc)) },
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.BatterySaver) },
                                trailingContent = {
                                    IconButton(onClick = { openLink("https://github.com/Skyghost090/Extreme-Gms-Doze") }) {
                                        Icon(
                                            painter = painterResource(id = R.drawable.ic_github),
                                            contentDescription = stringResource(R.string.cd_github),
                                            modifier = Modifier.size(26.dp),
                                            tint = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { openLink("https://github.com/gloeyisk/universal-gms-doze") },
                                headlineContent = { Text(text = stringResource(R.string.str_credit_gloeyisk), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_credit_gloeyisk_desc)) },
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.BatterySaver) },
                                trailingContent = {
                                    IconButton(onClick = { openLink("https://github.com/gloeyisk/universal-gms-doze") }) {
                                        Icon(
                                            painter = painterResource(id = R.drawable.ic_github),
                                            contentDescription = stringResource(R.string.cd_github),
                                            modifier = Modifier.size(26.dp),
                                            tint = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            )
                        },
                        {
                            ExpressiveListItem(
                                onClick = { openLink("https://github.com/fuckyoustan/Licking-Thermal") },
                                headlineContent = { Text(text = stringResource(R.string.str_credit_fuckyoustan), fontWeight = FontWeight.SemiBold) },
                                supportingContent = { Text(stringResource(R.string.str_credit_fuckyoustan_desc)) },
                                leadingContent = { LeadingIcon(icon = Icons.Rounded.LocalFireDepartment) },
                                trailingContent = {
                                    IconButton(onClick = { openLink("https://github.com/fuckyoustan/Licking-Thermal") }) {
                                        Icon(
                                            painter = painterResource(id = R.drawable.ic_github),
                                            contentDescription = stringResource(R.string.cd_github),
                                            modifier = Modifier.size(26.dp),
                                            tint = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            )
                        }
                    )
                )
            }

        }
    }
}

@Composable
fun AboutSectionTitle(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.primary,
        modifier = Modifier.padding(
            start = 12.dp,
            end = 12.dp,
            top = 16.dp,
            bottom = 8.dp
        )
    )
}

@Composable
fun AboutTopAppBar(
    title: String,
    onBack: () -> Unit,
    scrollBehavior: TopAppBarScrollBehavior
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
                    fontWeight = FontWeight.Bold
                )
            },
            navigationIcon = {
                IconButton(
                    onClick = onBack,
                    modifier = Modifier.focusProperties { canFocus = false }
                ) {
                    Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.cd_back))
                }
            },       
            colors = TopAppBarDefaults.topAppBarColors(
                containerColor = Color.Transparent,
                scrolledContainerColor = Color.Transparent
            ),
            scrollBehavior = scrollBehavior,
            windowInsets = WindowInsets(0, 0, 0, 0)
        )
    }
}
 