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

import com.topjohnwu.superuser.Shell
import com.topjohnwu.superuser.io.SuFile
import org.json.JSONObject
import zr.darkniusx.ui.viewmodel.CpuClusterFreqInfo
import zr.darkniusx.ui.viewmodel.FreqPreviewRow
import zr.darkniusx.ui.viewmodel.GpuFreqTableInfo
import kotlin.math.abs

object FreqInfoParser {
    val OFFSET_LABELS: List<String> = listOf("Disabled", "90%", "80%", "70%", "60%", "50%", "40%")

    fun offsetStringToIndex(saved: String?): Int = when (saved?.trim()?.replace("%", "")) {
        "90" -> 1
        "80" -> 2
        "70" -> 3
        "60" -> 4
        "50" -> 5
        "40" -> 6
        else -> 0
    }

    fun indexToOffsetString(index: Int): String = when (index.coerceIn(0, OFFSET_LABELS.lastIndex)) {
        1 -> "90"
        2 -> "80"
        3 -> "70"
        4 -> "60"
        5 -> "50"
        6 -> "40"
        else -> "Disabled"
    }

    fun offsetIndexToPercent(index: Int): Int = when (index) {
        1 -> 90
        2 -> 80
        3 -> 70
        4 -> 60
        5 -> 50
        6 -> 40
        else -> 100
    }

    fun snapFreqPercentMhz(freqsKhz: List<Long>, maxKhz: Long, percent: Int): Pair<Int, Int> {
        val effectiveMax = if (maxKhz > 0L) maxKhz else freqsKhz.maxOrNull() ?: 0L
        val maxMhz = ((effectiveMax + 500L) / 1000L).toInt()
        if (effectiveMax <= 0L) return 0 to 0
        if (percent >= 100) return maxMhz to maxMhz

        val targetKhz = (effectiveMax * percent.toLong()) / 100L
        val snappedKhz = if (freqsKhz.isNotEmpty()) {
            freqsKhz.minWithOrNull(
                compareBy<Long>({ abs(it - targetKhz) }, { if (it > targetKhz) 1 else 0 })
            ) ?: targetKhz
        } else {
            targetKhz
        }
        val targetMhz = ((snappedKhz + 500L) / 1000L).toInt()
        return targetMhz to maxMhz
    }

    fun buildCpuFreqPreviews(
        clusters: List<CpuClusterFreqInfo>,
        sliderIndex: Int
    ): List<FreqPreviewRow> {
        val pct = offsetIndexToPercent(sliderIndex)
        val limited = pct < 100
        return clusters.map { cluster ->
            val (targetMhz, maxMhz) = snapFreqPercentMhz(cluster.freqsKhz, cluster.maxKhz, pct)
            FreqPreviewRow(
                label = "${cluster.label} (${cluster.cores}c)",
                targetMhz = targetMhz,
                maxMhz = maxMhz,
                isLimited = limited
            )
        }
    }

    fun buildGpuFreqPreviews(
        gpu: GpuFreqTableInfo?,
        sliderIndex: Int
    ): List<FreqPreviewRow> {
        if (gpu == null) return emptyList()
        val pct = offsetIndexToPercent(sliderIndex)
        val limited = pct < 100
        val (targetMhz, maxMhz) = snapFreqPercentMhz(gpu.freqsKhz, gpu.maxKhz, pct)
        val label = when (gpu.backend) {
            "kgsl" -> "Adreno GPU"
            "mali-devfreq", "tensor-mali" -> "Mali GPU"
            "mtk-gpufreqv2", "mtk-gpufreq" -> "MediaTek GPU"
            "exynos" -> "Exynos GPU"
            else -> "GPU"
        }
        return listOf(
            FreqPreviewRow(
                label = label,
                targetMhz = targetMhz,
                maxMhz = maxMhz,
                isLimited = limited
            )
        )
    }

    fun loadFreqInfo(): Pair<List<CpuClusterFreqInfo>, GpuFreqTableInfo?> {
        val parsed = runCatching {
            val res = Shell.cmd("/data/adb/modules/DarkniusX/system/bin/darkniusx-service --freq-info").exec()
            val jsonLine = res.out.asReversed()
                .map { it.trim() }
                .firstOrNull { it.startsWith("{") && it.endsWith("}") }
            if (res.isSuccess && jsonLine != null) {
                parseFreqInfoJson(jsonLine)
            } else {
                null
            }
        }.getOrNull()

        if (parsed != null && (parsed.first.isNotEmpty() || parsed.second != null)) {
            return parsed
        }

        // Fallback for older daemon binaries before reboot: read CPU policies directly.
        val fallbackCpu = mutableListOf<CpuClusterFreqInfo>()
        runCatching {
            SuFile("/sys/devices/system/cpu/cpufreq").listFiles()
                ?.filter { it.name.startsWith("policy") }
                ?.forEach { dir ->
                    val maxKhz = RootUtils.readRootFile("${dir.absolutePath}/cpuinfo_max_freq")?.trim()?.toLongOrNull() ?: 0L
                    val minKhz = RootUtils.readRootFile("${dir.absolutePath}/cpuinfo_min_freq")?.trim()?.toLongOrNull() ?: 0L
                    if (maxKhz > 0L) {
                        val freqs = RootUtils.readRootFile("${dir.absolutePath}/scaling_available_frequencies")
                            ?.trim()
                            ?.split("\\s+".toRegex())
                            ?.mapNotNull { it.toLongOrNull() }
                            ?.distinct()
                            ?.sorted()
                            ?: listOfNotNull(minKhz.takeIf { it > 0L }, maxKhz)
                        val cores = RootUtils.readRootFile("${dir.absolutePath}/related_cpus")
                            ?.trim()
                            ?.split("\\s+".toRegex())
                            ?.count { it.isNotEmpty() }
                            ?.coerceAtLeast(1) ?: 1
                        fallbackCpu.add(
                            CpuClusterFreqInfo(
                                policy = dir.name,
                                label = dir.name,
                                cores = cores,
                                minKhz = minKhz,
                                maxKhz = maxKhz,
                                freqsKhz = freqs
                            )
                        )
                    }
                }
        }
        val sorted = fallbackCpu.sortedWith(compareBy({ it.maxKhz }, { it.policy }))
        val labeled = sorted.mapIndexed { idx, c ->
            val label = when (sorted.size) {
                1 -> "CPU"
                2 -> if (idx == 0) "LITTLE" else "BIG"
                3 -> when (idx) {
                    0 -> "LITTLE"
                    1 -> "Mid"
                    else -> "Prime"
                }
                else -> when (idx) {
                    0 -> "LITTLE"
                    sorted.lastIndex -> "Prime"
                    else -> "Mid $idx"
                }
            }
            c.copy(label = label)
        }
        return labeled to null
    }

    fun parseFreqInfoJson(raw: String): Pair<List<CpuClusterFreqInfo>, GpuFreqTableInfo?> {
        val root = JSONObject(raw)
        val cpuList = mutableListOf<CpuClusterFreqInfo>()
        val cpuArr = root.optJSONArray("cpu")
        if (cpuArr != null) {
            for (i in 0 until cpuArr.length()) {
                val obj = cpuArr.optJSONObject(i) ?: continue
                val freqsArr = obj.optJSONArray("freqs_khz")
                val freqs = mutableListOf<Long>()
                if (freqsArr != null) {
                    for (j in 0 until freqsArr.length()) {
                        val v = freqsArr.optLong(j, 0L)
                        if (v > 0L) freqs.add(v)
                    }
                }
                val maxKhz = obj.optLong("max_khz", freqs.maxOrNull() ?: 0L)
                if (maxKhz > 0L) {
                    cpuList.add(
                        CpuClusterFreqInfo(
                            policy = obj.optString("policy", "policy$i"),
                            label = obj.optString("label", "CPU"),
                            cores = obj.optInt("cores", 1).coerceAtLeast(1),
                            minKhz = obj.optLong("min_khz", freqs.minOrNull() ?: 0L),
                            maxKhz = maxKhz,
                            freqsKhz = freqs.sorted()
                        )
                    )
                }
            }
        }

        var gpuInfo: GpuFreqTableInfo? = null
        val gpuObj = root.optJSONObject("gpu")
        if (gpuObj != null) {
            val freqsArr = gpuObj.optJSONArray("freqs_khz")
            val freqs = mutableListOf<Long>()
            if (freqsArr != null) {
                for (j in 0 until freqsArr.length()) {
                    val v = freqsArr.optLong(j, 0L)
                    if (v > 0L) freqs.add(v)
                }
            }
            val maxKhz = gpuObj.optLong("max_khz", freqs.maxOrNull() ?: 0L)
            if (maxKhz > 0L) {
                gpuInfo = GpuFreqTableInfo(
                    backend = gpuObj.optString("backend", "gpu"),
                    minKhz = gpuObj.optLong("min_khz", freqs.minOrNull() ?: 0L),
                    maxKhz = maxKhz,
                    freqsKhz = freqs.sorted()
                )
            }
        }
        return cpuList to gpuInfo
    }
}
