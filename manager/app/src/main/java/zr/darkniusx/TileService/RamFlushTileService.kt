/*
 * Copyright (C) 2026 Raffxzr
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

package zr.darkniusx.TileService

import android.app.AlertDialog
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import android.view.ContextThemeWrapper
import android.widget.Toast
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import zr.darkniusx.data.DarkniusToolsRepository
import zr.darkniusx.ui.util.RootUtils
import java.util.concurrent.atomic.AtomicBoolean

class RamFlushTileService : TileService() {

    private val serviceScope = CoroutineScope(Dispatchers.IO + SupervisorJob())
    private val isFlushing = AtomicBoolean(false)

    override fun onStartListening() {
        super.onStartListening()
        if (!isFlushing.get()) {
            updateTileState()
        }
    }

    override fun onTileAdded() {
        super.onTileAdded()
        updateTileState()
    }

    override fun onDestroy() {
        super.onDestroy()
        serviceScope.cancel()
    }

    override fun onClick() {
        super.onClick()
        val tile = qsTile ?: return
        if (tile.state == Tile.STATE_UNAVAILABLE || isFlushing.get()) return

        serviceScope.launch {
            val isRooted = RootUtils.isRootGranted()
            withContext(Dispatchers.Main) {
                if (!isRooted) {
                    tile.state = Tile.STATE_UNAVAILABLE
                    updateSubtitle(tile, getString(R.string.status_not_supported))
                    tile.updateTile()
                    return@withContext
                }
                showFlushModeDialog()
            }
        }
    }

    private fun showFlushModeDialog() {
        val themedContext = ContextThemeWrapper(this, android.R.style.Theme_DeviceDefault_DayNight)
        val options = arrayOf(
            "${getString(R.string.flush_mode_safe)} (${getString(R.string.qs_ram_flush_safe_hint)})",
            "${getString(R.string.flush_mode_aggressive)} (${getString(R.string.qs_ram_flush_aggressive_hint)})"
        )
        val dialog = AlertDialog.Builder(themedContext, android.R.style.Theme_DeviceDefault_Dialog_Alert)
            .setTitle(R.string.tools_tile_flush)
            .setItems(options) { _, which ->
                val mode = if (which == 1) "aggressive" else "safe"
                runFlush(mode)
            }
            .setNegativeButton(android.R.string.cancel, null)
            .create()
        showDialog(dialog)
    }

    private fun runFlush(mode: String) {
        if (!isFlushing.compareAndSet(false, true)) return
        val modeLabel = getString(
            if (mode == "aggressive") R.string.flush_mode_aggressive else R.string.flush_mode_safe
        )
        val tile = qsTile
        if (tile != null) {
            tile.state = Tile.STATE_ACTIVE
            updateSubtitle(tile, getString(R.string.flush_running, modeLabel))
            tile.updateTile()
        }

        serviceScope.launch {
            val result = DarkniusToolsRepository.flushRun(mode)
            withContext(Dispatchers.Main) {
                result.fold(
                    onSuccess = { res ->
                        val toastMsg = getString(
                            R.string.flush_done_snackbar,
                            res.reclaimedMb,
                            res.killedProcesses,
                            res.forceStoppedPackages.size
                        )
                        Toast.makeText(applicationContext, toastMsg, Toast.LENGTH_SHORT).show()
                        qsTile?.let { t ->
                            t.state = Tile.STATE_ACTIVE
                            updateSubtitle(t, getString(R.string.qs_ram_flush_freed_mb, res.reclaimedMb))
                            t.updateTile()
                        }
                    },
                    onFailure = { err ->
                        Toast.makeText(
                            applicationContext,
                            err.message ?: getString(R.string.tools_status_unknown),
                            Toast.LENGTH_SHORT
                        ).show()
                        qsTile?.let { t ->
                            t.state = Tile.STATE_INACTIVE
                            updateSubtitle(t, getString(R.string.tools_status_unknown))
                            t.updateTile()
                        }
                    }
                )
            }

            delay(3_000L)
            isFlushing.set(false)
            updateTileState()
        }
    }

    private fun updateTileState() {
        val tile = qsTile ?: return
        serviceScope.launch {
            val isRooted = RootUtils.isRootGranted()
            if (!isRooted) {
                withContext(Dispatchers.Main) {
                    tile.state = Tile.STATE_UNAVAILABLE
                    updateSubtitle(tile, getString(R.string.status_not_supported))
                    tile.updateTile()
                }
                return@launch
            }

            val status = DarkniusToolsRepository.flushStatus().getOrNull()
            withContext(Dispatchers.Main) {
                if (isFlushing.get()) return@withContext
                tile.state = Tile.STATE_INACTIVE
                val subtitle = if (status != null) {
                    getString(R.string.qs_ram_flush_free_mb, status.memAvailableMb)
                } else {
                    getString(R.string.qs_ram_flush_ready)
                }
                updateSubtitle(tile, subtitle)
                tile.updateTile()
            }
        }
    }

    private fun updateSubtitle(tile: Tile, text: String) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            tile.subtitle = text
        }
    }
}
