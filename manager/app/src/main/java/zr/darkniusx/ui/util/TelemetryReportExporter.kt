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

package zr.darkniusx.ui.util

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.compose.material3.ColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.core.content.FileProvider
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import zr.darkniusx.R
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.roundToInt

data class SavedTelemetryReport(
    val uri: Uri,
    val fileName: String
)

private data class ReportRow(
    val label: String,
    val value: String,
    val valueColor: Int? = null
)

private data class ReportSection(
    val title: String,
    val rows: List<ReportRow>
)

private data class ReportSeries(
    val name: String,
    val values: List<Float?>,
    val color: Int,
    val dashed: Boolean = false
)

object TelemetryReportExporter {
    private const val WIDTH = 1080
    private const val PAD = 48f
    private const val CARD_PAD = 34f
    private const val CARD_RADIUS = 36f
    private const val SECTION_GAP = 28f
    private const val ROW_HEIGHT = 60f

    private val GPU_TEMP_COLOR = Color(0xFFFF9800).toArgb()
    private val PMIC_TEMP_COLOR = Color(0xFF26A69A).toArgb()
    private val SKIN_TEMP_COLOR = Color(0xFFEC407A).toArgb()

    suspend fun saveReportToGallery(
        context: Context,
        session: TelemetrySessionSummary,
        csv: TelemetryCsvDetail?,
        colorScheme: ColorScheme
    ): Result<SavedTelemetryReport> = withContext(Dispatchers.IO) {
        runCatching {
            val bitmap = renderReportBitmap(context, session, csv, colorScheme)
            try {
                val fileName = buildFileName(session)
                val uri = writeBitmapToGallery(context, bitmap, fileName)
                SavedTelemetryReport(uri = uri, fileName = fileName)
            } finally {
                bitmap.recycle()
            }
        }
    }

    suspend fun createShareUri(
        context: Context,
        session: TelemetrySessionSummary,
        csv: TelemetryCsvDetail?,
        colorScheme: ColorScheme
    ): Result<Uri> = withContext(Dispatchers.IO) {
        runCatching {
            val bitmap = renderReportBitmap(context, session, csv, colorScheme)
            try {
                val dir = File(context.cacheDir, "telemetry_reports").apply { mkdirs() }
                val outFile = File(dir, buildFileName(session))
                FileOutputStream(outFile).use { stream ->
                    if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream)) {
                        throw IllegalStateException("PNG compression failed")
                    }
                }
                FileProvider.getUriForFile(context, "${context.packageName}.provider", outFile)
            } finally {
                bitmap.recycle()
            }
        }
    }

    fun launchShareIntent(context: Context, uri: Uri) {
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "image/png"
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(
            intent,
            context.getString(R.string.fps_telemetry_share_chooser)
        ).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(chooser)
    }

    private fun buildFileName(session: TelemetrySessionSummary): String {
        val safePkg = session.pkg.replace(Regex("[^A-Za-z0-9._-]"), "_").take(48)
        val ts = if (session.startEpochSec > 0L) {
            SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(Date(session.startEpochSec * 1000L))
        } else {
            SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US).format(Date())
        }
        return "DarkniusX_FPS_${safePkg}_${ts}.png"
    }

    private fun writeBitmapToGallery(context: Context, bitmap: Bitmap, fileName: String): Uri {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/DarkniusX")
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                ?: throw IllegalStateException("Unable to create MediaStore entry")
            try {
                resolver.openOutputStream(uri)?.use { stream ->
                    if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream)) {
                        throw IllegalStateException("PNG compression failed")
                    }
                } ?: throw IllegalStateException("Unable to open MediaStore output stream")
                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                resolver.update(uri, values, null, null)
                return uri
            } catch (err: Throwable) {
                resolver.delete(uri, null, null)
                throw err
            }
        } else {
            @Suppress("DEPRECATION")
            val picturesDir = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES)
            val targetDir = File(picturesDir, "DarkniusX").apply { mkdirs() }
            val outFile = File(targetDir, fileName)
            FileOutputStream(outFile).use { stream ->
                if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream)) {
                    throw IllegalStateException("PNG compression failed")
                }
            }
            MediaScannerConnection.scanFile(context, arrayOf(outFile.absolutePath), arrayOf("image/png"), null)
            return FileProvider.getUriForFile(context, "${context.packageName}.provider", outFile)
        }
    }

    private fun loadAppIconBitmap(context: Context, pkg: String, sizePx: Int): Bitmap? {
        return runCatching {
            val drawable = context.packageManager.getApplicationIcon(pkg)
            val bmp = Bitmap.createBitmap(sizePx, sizePx, Bitmap.Config.ARGB_8888)
            val c = Canvas(bmp)
            drawable.setBounds(0, 0, sizePx, sizePx)
            drawable.draw(c)
            bmp
        }.getOrNull()
    }

    private fun computeSmoothness(
        session: TelemetrySessionSummary,
        samples: List<TelemetryCsvSample>?
    ): Int? {
        val avg = session.primaryFpsAvg?.takeIf { it > 0 }?.toFloat() ?: return null
        if (!samples.isNullOrEmpty()) {
            val active = samples.mapNotNull { it.fps }.filter { it > 0f }
            if (active.isNotEmpty()) {
                val threshold = avg * 0.90f
                val stable = active.count { it >= threshold }
                return ((stable * 100.0) / active.size).roundToInt().coerceIn(0, 100)
            }
        }
        val low = session.fpsLow1?.takeIf { it > 0.0 }
            ?: session.primaryFpsMin?.takeIf { it >= 0 }?.toDouble()
            ?: return null
        return ((low / avg.toDouble()) * 100.0).roundToInt().coerceIn(0, 100)
    }

    private fun renderReportBitmap(
        context: Context,
        session: TelemetrySessionSummary,
        csv: TelemetryCsvDetail?,
        colorScheme: ColorScheme
    ): Bitmap {
        val bgColor = colorScheme.surface.toArgb()
        val cardColor = colorScheme.surfaceContainerLow.toArgb()
        val cardHighColor = colorScheme.surfaceContainerHigh.toArgb()
        val primaryColor = colorScheme.primary.toArgb()
        val tertiaryColor = colorScheme.tertiary.toArgb()
        val onSurface = colorScheme.onSurface.toArgb()
        val onSurfaceVariant = colorScheme.onSurfaceVariant.toArgb()
        val outlineColor = colorScheme.outlineVariant.toArgb()

        val ratingColor = when (session.rating) {
            TelemetryRating.EXCELLENT -> Color(0xFF4CAF50).toArgb()
            TelemetryRating.GOOD -> primaryColor
            TelemetryRating.FAIR -> Color(0xFFFF9800).toArgb()
            TelemetryRating.BAD -> colorScheme.error.toArgb()
        }
        val ratingLabel = when (session.rating) {
            TelemetryRating.EXCELLENT -> context.getString(R.string.fps_telemetry_rating_excellent)
            TelemetryRating.GOOD -> context.getString(R.string.fps_telemetry_rating_good)
            TelemetryRating.FAIR -> context.getString(R.string.fps_telemetry_rating_fair)
            TelemetryRating.BAD -> context.getString(R.string.fps_telemetry_rating_bad)
        }

        val samples = csv?.samples.orEmpty()
        val smoothness = computeSmoothness(session, samples)

        val kpis = buildList {
            session.primaryFpsAvg?.let { add("Avg FPS" to "$it") }
            session.fpsLow1?.let { add("1% Low" to String.format(Locale.US, "%.1f", it)) }
                ?: session.primaryFpsMin?.let { add("Min FPS" to "$it") }
            when {
                smoothness != null -> add("Smoothness" to "$smoothness%")
                session.cpuTempMax != null -> add("CPU Peak" to String.format(Locale.US, "%.1f°C", session.cpuTempMax))
                session.batTempMax != null -> add("Bat Peak" to String.format(Locale.US, "%.1f°C", session.batTempMax))
                session.avgPowerMw != null -> add("Power" to String.format(Locale.US, "%.1fW", session.avgPowerMw / 1000.0))
            }
        }.take(3)

        val fpsSeries = buildList {
            if (samples.size >= 2) {
                val fpsVals = samples.map { it.fps }
                if (fpsVals.any { it != null }) {
                    add(ReportSeries("FPS", fpsVals, primaryColor, dashed = false))
                }
                val rrVals = samples.map { it.refreshHz }
                if (rrVals.any { it != null }) {
                    add(ReportSeries("Refresh Rate", rrVals, tertiaryColor, dashed = true))
                }
            }
        }

        val thermalSeries = buildList {
            if (samples.size >= 2) {
                val cpuVals = samples.map { it.cpuTemp }
                if (cpuVals.any { it != null }) {
                    add(ReportSeries("CPU", cpuVals, primaryColor))
                }
                val gpuVals = samples.map { it.gpuTemp }
                if (gpuVals.any { it != null }) {
                    add(ReportSeries("GPU", gpuVals, GPU_TEMP_COLOR))
                }
                val batVals = samples.map { it.batTemp }
                if (batVals.any { it != null }) {
                    add(ReportSeries("Battery", batVals, tertiaryColor))
                }
                val pmicVals = samples.map { it.pmicTemp }
                if (pmicVals.any { it != null }) {
                    add(ReportSeries("PMIC", pmicVals, PMIC_TEMP_COLOR))
                }
                val skinVals = samples.map { it.skinTemp }
                if (skinVals.any { it != null }) {
                    add(ReportSeries("Skin", skinVals, SKIN_TEMP_COLOR))
                }
            }
        }

        val sections = buildSections(context, session, csv)

        // Pre-calculate exact canvas height so nothing is clipped or padded excessively.
        val heroHeight = 168f + if (kpis.isNotEmpty()) 112f else 0f
        val chartCardHeight = 368f
        var totalHeight = PAD + heroHeight + SECTION_GAP
        if (fpsSeries.isNotEmpty()) totalHeight += chartCardHeight + SECTION_GAP
        if (thermalSeries.isNotEmpty()) totalHeight += chartCardHeight + SECTION_GAP
        for (sec in sections) {
            totalHeight += 52f + (sec.rows.size * ROW_HEIGHT) + 24f + SECTION_GAP
        }
        totalHeight += 56f + PAD // Footer

        val bmp = Bitmap.createBitmap(WIDTH, totalHeight.roundToInt().coerceAtLeast(600), Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bmp)
        canvas.drawColor(bgColor)

        val cardPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = cardColor }
        val cardHighPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = cardHighColor }
        val dividerPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = outlineColor
            alpha = 95
            strokeWidth = 2f
        }
        val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurface
            textSize = 40f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val subtitlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            textSize = 24f
        }
        val sectionTitlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = primaryColor
            textSize = 26f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val rowLabelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            textSize = 27f
        }
        val rowValuePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurface
            textSize = 27f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
            textAlign = Paint.Align.RIGHT
        }

        val cardLeft = PAD
        val cardRight = WIDTH - PAD
        var y = PAD

        // --- 1. Hero Card ---
        val heroRect = RectF(cardLeft, y, cardRight, y + heroHeight)
        canvas.drawRoundRect(heroRect, CARD_RADIUS, CARD_RADIUS, cardPaint)

        val iconSize = 104
        val iconBmp = loadAppIconBitmap(context, session.pkg, iconSize)
        val iconLeft = cardLeft + CARD_PAD
        val iconTop = y + 32f
        if (iconBmp != null) {
            val clipPath = Path().apply {
                addRoundRect(
                    RectF(iconLeft, iconTop, iconLeft + iconSize, iconTop + iconSize),
                    24f,
                    24f,
                    Path.Direction.CW
                )
            }
            canvas.save()
            canvas.clipPath(clipPath)
            canvas.drawBitmap(iconBmp, iconLeft, iconTop, null)
            canvas.restore()
            iconBmp.recycle()
        }

        val textLeft = iconLeft + iconSize + 26f
        val maxTextW = cardRight - CARD_PAD - textLeft
        canvas.drawText(ellipsize(session.appLabel, titlePaint, maxTextW), textLeft, iconTop + 40f, titlePaint)
        canvas.drawText(ellipsize(session.pkg, subtitlePaint, maxTextW), textLeft, iconTop + 72f, subtitlePaint)

        // Rating badge + timestamp
        val badgeTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = ratingColor
            textSize = 22f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val badgeW = badgeTextPaint.measureText(ratingLabel) + 32f
        val badgeTop = iconTop + 86f
        val badgeBgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = ratingColor
            alpha = 38
        }
        canvas.drawRoundRect(
            RectF(textLeft, badgeTop, textLeft + badgeW, badgeTop + 36f),
            18f,
            18f,
            badgeBgPaint
        )
        canvas.drawText(ratingLabel, textLeft + 16f, badgeTop + 26f, badgeTextPaint)

        val tsText = FpsTelemetryRepo.formatTimestamp(session.startEpochSec)
        val profileText = FpsTelemetryRepo.formatProfileLabel(session.profile)
        val metaLine = listOf(tsText, profileText).filter { it.isNotBlank() }.joinToString("  ·  ")
        if (metaLine.isNotBlank()) {
            canvas.drawText(
                ellipsize(metaLine, subtitlePaint, maxTextW - badgeW - 18f),
                textLeft + badgeW + 16f,
                badgeTop + 26f,
                subtitlePaint
            )
        }

        // KPI strip
        if (kpis.isNotEmpty()) {
            val stripTop = y + 168f
            val stripRect = RectF(cardLeft + 14f, stripTop, cardRight - 14f, y + heroHeight - 14f)
            canvas.drawRoundRect(stripRect, 26f, 26f, cardHighPaint)
            val colW = stripRect.width() / kpis.size
            val kpiValPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                textSize = 38f
                typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
                textAlign = Paint.Align.CENTER
            }
            val kpiLblPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                color = onSurfaceVariant
                textSize = 22f
                textAlign = Paint.Align.CENTER
            }
            kpis.forEachIndexed { idx, (label, value) ->
                val cx = stripRect.left + colW * idx + colW / 2f
                if (idx > 0) {
                    val divX = stripRect.left + colW * idx
                    canvas.drawLine(divX, stripRect.top + 22f, divX, stripRect.bottom - 22f, dividerPaint)
                }
                kpiValPaint.color = if (idx == 0) ratingColor else onSurface
                canvas.drawText(value, cx, stripRect.top + 50f, kpiValPaint)
                canvas.drawText(label, cx, stripRect.top + 80f, kpiLblPaint)
            }
        }
        y += heroHeight + SECTION_GAP

        // --- 2. FPS Timeline Chart ---
        if (fpsSeries.isNotEmpty()) {
            drawChartCard(
                canvas = canvas,
                left = cardLeft,
                top = y,
                right = cardRight,
                height = chartCardHeight,
                title = "FPS Timeline",
                unit = "FPS",
                zeroBased = true,
                samples = samples,
                seriesList = fpsSeries,
                cardPaint = cardPaint,
                onSurface = onSurface,
                onSurfaceVariant = onSurfaceVariant,
                outlineColor = outlineColor
            )
            y += chartCardHeight + SECTION_GAP
        }

        // --- 3. Thermal Timeline Chart ---
        if (thermalSeries.isNotEmpty()) {
            drawChartCard(
                canvas = canvas,
                left = cardLeft,
                top = y,
                right = cardRight,
                height = chartCardHeight,
                title = "Temperature Timeline",
                unit = "°C",
                zeroBased = false,
                samples = samples,
                seriesList = thermalSeries,
                cardPaint = cardPaint,
                onSurface = onSurface,
                onSurfaceVariant = onSurfaceVariant,
                outlineColor = outlineColor
            )
            y += chartCardHeight + SECTION_GAP
        }

        // --- 4. Metric Sections ---
        for (sec in sections) {
            canvas.drawText(sec.title, cardLeft + 14f, y + 32f, sectionTitlePaint)
            y += 52f
            val cardH = sec.rows.size * ROW_HEIGHT + 24f
            canvas.drawRoundRect(RectF(cardLeft, y, cardRight, y + cardH), CARD_RADIUS, CARD_RADIUS, cardPaint)

            var rowY = y + 12f
            sec.rows.forEachIndexed { idx, row ->
                if (idx > 0) {
                    canvas.drawLine(cardLeft + CARD_PAD, rowY, cardRight - CARD_PAD, rowY, dividerPaint)
                }
                val baseline = rowY + ROW_HEIGHT / 2f + 9f
                rowValuePaint.color = row.valueColor ?: onSurface
                val valW = rowValuePaint.measureText(row.value)
                val maxLabelW = (cardRight - cardLeft - CARD_PAD * 2 - valW - 24f).coerceAtLeast(120f)
                canvas.drawText(ellipsize(row.label, rowLabelPaint, maxLabelW), cardLeft + CARD_PAD, baseline, rowLabelPaint)
                canvas.drawText(row.value, cardRight - CARD_PAD, baseline, rowValuePaint)
                rowY += ROW_HEIGHT
            }
            y += cardH + SECTION_GAP
        }

        // --- 5. Footer ---
        val footerPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            alpha = 190
            textSize = 23f
            textAlign = Paint.Align.CENTER
        }
        canvas.drawText("DarkniusX FPS Telemetry Report", WIDTH / 2f, y + 28f, footerPaint)

        return bmp
    }

    private fun drawChartCard(
        canvas: Canvas,
        left: Float,
        top: Float,
        right: Float,
        height: Float,
        title: String,
        unit: String,
        zeroBased: Boolean,
        samples: List<TelemetryCsvSample>,
        seriesList: List<ReportSeries>,
        cardPaint: Paint,
        onSurface: Int,
        onSurfaceVariant: Int,
        outlineColor: Int
    ) {
        canvas.drawRoundRect(RectF(left, top, right, top + height), CARD_RADIUS, CARD_RADIUS, cardPaint)

        val valid = seriesList.flatMap { it.values.filterNotNull() }
        val rawMin = if (zeroBased) 0f else (valid.minOrNull() ?: 0f)
        val rawMax = max(valid.maxOrNull() ?: 1f, rawMin + 1f)
        val (minY, maxY, step) = niceRange(rawMin, rawMax, 4)
        val span = (maxY - minY).coerceAtLeast(0.01f)

        val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurface
            textSize = 28f
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val peakPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            textSize = 23f
            textAlign = Paint.Align.RIGHT
        }
        canvas.drawText(title, left + CARD_PAD, top + 48f, titlePaint)
        canvas.drawText(
            String.format(Locale.US, "Peak %.1f %s", valid.maxOrNull() ?: 0f, unit),
            right - CARD_PAD,
            top + 48f,
            peakPaint
        )

        val axisLabelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            textSize = 20f
            textAlign = Paint.Align.RIGHT
        }
        val gridPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = outlineColor
            alpha = 110
            strokeWidth = 1.6f
            pathEffect = DashPathEffect(floatArrayOf(10f, 10f), 0f)
        }
        val baselinePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = outlineColor
            alpha = 190
            strokeWidth = 2f
        }

        val plotLeft = left + CARD_PAD + 68f
        val plotRight = right - CARD_PAD
        val plotTop = top + 74f
        val plotBottom = top + height - 92f
        val plotW = (plotRight - plotLeft).coerceAtLeast(1f)
        val plotH = (plotBottom - plotTop).coerceAtLeast(1f)

        val tickCount = ((maxY - minY) / step).roundToInt().coerceIn(1, 8)
        for (i in 0..tickCount) {
            val tv = minY + i * step
            val yLine = plotBottom - (((tv - minY) / span).coerceIn(0f, 1f) * plotH)
            canvas.drawLine(plotLeft, yLine, plotRight, yLine, if (i == 0) baselinePaint else gridPaint)
            val tickStr = if (step >= 1f) String.format(Locale.US, "%.0f", tv) else String.format(Locale.US, "%.1f", tv)
            canvas.drawText(tickStr, plotLeft - 12f, yLine + 7f, axisLabelPaint)
        }

        seriesList.forEachIndexed { sIdx, series ->
            val path = Path()
            val fillPath = Path()
            var started = false
            var firstX = plotLeft
            var lastX = plotLeft
            val count = series.values.size
            for (i in 0 until count) {
                val v = series.values[i] ?: continue
                val x = plotLeft + if (count <= 1) plotW / 2f else (i.toFloat() / (count - 1)) * plotW
                val py = plotBottom - (((v - minY) / span).coerceIn(0f, 1f) * plotH)
                if (!started) {
                    path.moveTo(x, py)
                    if (sIdx == 0) {
                        fillPath.moveTo(x, plotBottom)
                        fillPath.lineTo(x, py)
                        firstX = x
                    }
                    started = true
                } else {
                    path.lineTo(x, py)
                    if (sIdx == 0) fillPath.lineTo(x, py)
                }
                lastX = x
            }
            if (started) {
                if (sIdx == 0) {
                    fillPath.lineTo(lastX, plotBottom)
                    fillPath.lineTo(firstX, plotBottom)
                    fillPath.close()
                    val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                        shader = LinearGradient(
                            0f,
                            plotTop,
                            0f,
                            plotBottom,
                            (series.color and 0x00FFFFFF) or 0x38000000,
                            (series.color and 0x00FFFFFF),
                            Shader.TileMode.CLAMP
                        )
                    }
                    canvas.drawPath(fillPath, fillPaint)
                }
                val linePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                    color = series.color
                    style = Paint.Style.STROKE
                    strokeWidth = if (sIdx == 0) 4.2f else 3.2f
                    strokeCap = Paint.Cap.ROUND
                    strokeJoin = Paint.Join.ROUND
                    if (series.dashed) {
                        pathEffect = DashPathEffect(floatArrayOf(14f, 10f), 0f)
                    }
                }
                canvas.drawPath(path, linePaint)
            }
        }

        // X-axis bounds
        val xLblLeft = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            textSize = 20f
        }
        val xLblRight = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurfaceVariant
            textSize = 20f
            textAlign = Paint.Align.RIGHT
        }
        if (samples.isNotEmpty()) {
            canvas.drawText(FpsTelemetryRepo.formatDuration(samples.first().t.toLong()), plotLeft, plotBottom + 28f, xLblLeft)
            canvas.drawText(FpsTelemetryRepo.formatDuration(samples.last().t.toLong()), plotRight, plotBottom + 28f, xLblRight)
        }

        // Legend row
        val legendPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = onSurface
            textSize = 21f
        }
        val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG)
        var lx = left + CARD_PAD
        val ly = top + height - 26f
        for (series in seriesList) {
            val avg = series.values.filterNotNull().takeIf { it.isNotEmpty() }?.average()
            val entryText = if (avg != null) {
                String.format(Locale.US, "%s %.1f%s", series.name, avg, unit)
            } else {
                series.name
            }
            val itemW = 22f + legendPaint.measureText(entryText) + 26f
            if (lx + itemW > right - CARD_PAD) break
            dotPaint.color = series.color
            canvas.drawCircle(lx + 7f, ly - 7f, 7f, dotPaint)
            canvas.drawText(entryText, lx + 20f, ly, legendPaint)
            lx += itemW
        }
    }

    private fun buildSections(
        context: Context,
        s: TelemetrySessionSummary,
        csv: TelemetryCsvDetail?
    ): List<ReportSection> = buildList {
        val sessionRows = buildList {
            val profile = FpsTelemetryRepo.formatProfileLabel(s.profile)
            if (profile.isNotEmpty()) add(ReportRow(context.getString(R.string.fps_telemetry_metric_profile_mode), profile))
            if (s.durationSec > 0L) add(ReportRow(context.getString(R.string.fps_telemetry_metric_duration), FpsTelemetryRepo.formatDuration(s.durationSec)))
            val recorded = FpsTelemetryRepo.formatTimestamp(s.startEpochSec)
            if (recorded.isNotEmpty()) add(ReportRow(context.getString(R.string.fps_telemetry_metric_recorded_at), recorded))
            val stopReason = FpsTelemetryRepo.formatStopReason(s.stopReason)
            if (stopReason.isNotEmpty()) add(ReportRow(context.getString(R.string.fps_telemetry_metric_stop_reason), stopReason))
        }
        if (sessionRows.isNotEmpty()) {
            add(ReportSection(context.getString(R.string.fps_telemetry_section_session), sessionRows))
        }

        val frameRows = buildList {
            val activeAvg = s.fpsActiveAvg?.takeIf { it > 0 } ?: s.fpsAvg?.takeIf { it > 0 }
            activeAvg?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_fps), "$it FPS")) }
            s.fpsLow1?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_low_1), String.format(Locale.US, "%.1f FPS", it))) }
            s.fpsLow01?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_low_01), String.format(Locale.US, "%.1f FPS", it))) }
            s.primaryFpsMin?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_active_min_fps), "$it FPS")) }
            csv?.avgFtMs?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_frametime), String.format(Locale.US, "%.1f ms", it))) }
            csv?.maxFtMs?.let {
                val txt = if (it >= 500.0) ">=500.0 ms" else String.format(Locale.US, "%.1f ms", it)
                add(ReportRow(context.getString(R.string.fps_telemetry_metric_worst_frametime), txt))
            }
            s.jankCount?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_jank_frames), "$it")) }
            csv?.avgRefreshHz?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_refresh_rate), "$it Hz")) }
        }
        if (frameRows.isNotEmpty()) {
            add(ReportSection(context.getString(R.string.fps_telemetry_section_framerate), frameRows))
        }

        val gpuMax = s.gpuTempMax ?: csv?.gpuTempMax
        val gpuAvg = s.gpuTempAvg ?: csv?.gpuTempAvg
        val pmicMax = s.pmicTempMax ?: csv?.pmicTempMax
        val skinMax = s.skinTempMax ?: csv?.skinTempMax

        val thermalRows = buildList {
            s.cpuTempMax?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_cpu_peak_temp), String.format(Locale.US, "%.1f °C", it))) }
            gpuMax?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_gpu_peak_temp), String.format(Locale.US, "%.1f °C", it))) }
            gpuAvg?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_gpu_avg_temp), String.format(Locale.US, "%.1f °C", it))) }
            pmicMax?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_pmic_peak_temp), String.format(Locale.US, "%.1f °C", it))) }
            skinMax?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_skin_peak_temp), String.format(Locale.US, "%.1f °C", it))) }
            if (s.batTempStart != null && s.batTempEnd != null) {
                add(ReportRow(context.getString(R.string.fps_telemetry_metric_battery_temp), String.format(Locale.US, "%.1f °C → %.1f °C", s.batTempStart, s.batTempEnd)))
            }
            s.batTempDelta?.let {
                val sign = if (it > 0) "+" else ""
                val deltaCol = when {
                    it > 0.0 -> Color(0xFFFF9800).toArgb()
                    it < 0.0 -> Color(0xFF4CAF50).toArgb()
                    else -> null
                }
                add(ReportRow(context.getString(R.string.fps_telemetry_metric_battery_temp_delta), String.format(Locale.US, "%s%.1f °C", sign, it), deltaCol))
            }
            s.avgPowerMw?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_power), String.format(Locale.US, "%.2f W", it / 1000.0))) }
            if (csv?.batLevelStart != null && csv.batLevelEnd != null) {
                add(ReportRow(context.getString(R.string.fps_telemetry_metric_battery_level), "${csv.batLevelStart}% → ${csv.batLevelEnd}%"))
            }
            csv?.avgCurrentMa?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_current), "$it mA")) }
            csv?.avgVoltageMv?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_voltage), String.format(Locale.US, "%.2f V", it / 1000.0))) }
        }
        if (thermalRows.isNotEmpty()) {
            add(ReportSection(context.getString(R.string.fps_telemetry_section_thermal_power), thermalRows))
        }

        val hwRows = buildList {
            csv?.avgCpuLoad?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_cpu_load), "$it%")) }
            csv?.avgGpuLoad?.let { add(ReportRow(context.getString(R.string.fps_telemetry_metric_avg_gpu_load), "$it%")) }
            if (csv?.avgGpuFreqMhz != null) {
                val peak = csv.peakGpuFreqMhz?.let { " (peak $it MHz)" } ?: ""
                add(ReportRow(context.getString(R.string.fps_telemetry_metric_gpu_freq), "${csv.avgGpuFreqMhz} MHz$peak"))
            }
            val clusters = listOfNotNull(
                csv?.avgCpuFreqLMhz?.let { "L: $it MHz" },
                csv?.avgCpuFreqMMhz?.let { "M: $it MHz" },
                csv?.avgCpuFreqBMhz?.let { "B: $it MHz" }
            )
            if (clusters.isNotEmpty()) {
                add(ReportRow("CPU Clusters", clusters.joinToString("  ·  ")))
            }
        }
        if (hwRows.isNotEmpty()) {
            add(ReportSection(context.getString(R.string.fps_telemetry_section_hardware), hwRows))
        }
    }

    private fun niceRange(rawMin: Float, rawMax: Float, ticks: Int): Triple<Float, Float, Float> {
        val safeMin = if (rawMax <= rawMin) (rawMin - 1f).coerceAtLeast(0f) else rawMin
        val safeMax = if (rawMax <= rawMin) rawMax + 1f else rawMax
        val rough = (safeMax - safeMin) / ticks.coerceAtLeast(1)
        val mag = 10.0.pow(floor(log10(rough.toDouble()))).toFloat()
        val frac = rough / mag
        val niceFrac = when {
            frac <= 1f -> 1f
            frac <= 2f -> 2f
            frac <= 2.5f -> 2.5f
            frac <= 5f -> 5f
            else -> 10f
        }
        val step = niceFrac * mag
        val nMin = floor(safeMin / step) * step
        var nMax = ceil(safeMax / step) * step
        if (nMax <= nMin) nMax = nMin + step * ticks
        return Triple(nMin, nMax, step)
    }

    private fun ellipsize(text: String, paint: Paint, maxWidth: Float): String {
        if (paint.measureText(text) <= maxWidth) return text
        var end = text.length
        while (end > 1 && paint.measureText(text.substring(0, end) + "…") > maxWidth) {
            end--
        }
        return text.substring(0, end) + "…"
    }
}
