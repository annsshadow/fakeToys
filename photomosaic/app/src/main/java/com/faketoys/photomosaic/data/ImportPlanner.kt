package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.FALLBACK_PICKER_BATCH_LIMIT
import com.faketoys.photomosaic.contract.MAX_PHOTOS
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import java.util.Locale
import java.util.UUID

internal data class PlannedPhoto(val record: PhotoRecord, val sourceUri: String)

internal data class RegistrationPlan(
    val accepted: List<PlannedPhoto>,
    val duplicateCount: Int,
    val overQuotaCount: Int,
)

/**
 * Pure import planning: batch limit (AC-F02), source-URI dedup and the 1000-photo quota (AC-H01/F03).
 * It never touches Android media APIs; callers supply the platform picker limit and MIME lookup.
 */
internal object ImportPlanner {
    const val PLATFORM_PICKER_API = 33

    fun nextBatchLimit(remaining: Int, platformMax: Int): Int {
        if (remaining <= 0) return 0
        return maxOf(1, minOf(remaining, platformMax))
    }

    /**
     * API 33+ asks MediaStore for the limit and falls back to 100 when the query is non-positive.
     * API < 33 returns the conservative fallback 100 without querying the newer API ([未核实] on device).
     */
    fun platformMaxBatch(apiLevel: Int, queryPlatformLimit: () -> Int): Int {
        if (apiLevel >= PLATFORM_PICKER_API) {
            val limit = queryPlatformLimit()
            if (limit > 0) return limit
        }
        return FALLBACK_PICKER_BATCH_LIMIT
    }

    /**
     * Registration phase: source order is preserved, accepted rows get consecutive orderIndex values,
     * duplicates never consume quota, and every input URI lands in exactly one of
     * accepted / duplicate / overQuota.
     */
    fun planRegistration(
        projectId: String,
        existingPhotos: List<PhotoRecord>,
        sourceUris: List<String>,
        maxPhotos: Int = MAX_PHOTOS,
        resolveMime: (String) -> String? = { null },
        hash: (String) -> String = ::sha256Hex,
        newId: () -> String = { UUID.randomUUID().toString() },
        now: () -> Long = { System.currentTimeMillis() },
    ): RegistrationPlan {
        val existingHashes = existingPhotos.mapNotNullTo(HashSet()) { it.sourceUriHash }
        val batchHashes = HashSet<String>()
        var remaining = (maxPhotos - existingPhotos.size).coerceAtLeast(0)
        var nextOrder = (existingPhotos.maxOfOrNull { it.orderIndex } ?: -1) + 1
        var duplicates = 0
        var overQuota = 0
        val accepted = ArrayList<PlannedPhoto>(minOf(sourceUris.size, remaining))

        for (uri in sourceUris) {
            val sourceHash = hash(uri)
            if (sourceHash in existingHashes || sourceHash in batchHashes) {
                duplicates++
                continue
            }
            if (remaining == 0) {
                overQuota++
                continue
            }
            val timestamp = now()
            val record = PhotoRecord(
                id = newId(),
                projectId = projectId,
                orderIndex = nextOrder++,
                state = PhotoState.IMPORTING,
                width = null,
                height = null,
                sourceMime = resolveMime(uri),
                sourceUriHash = sourceHash,
                failureReason = null,
                createdAtMillis = timestamp,
                updatedAtMillis = timestamp,
            )
            accepted += PlannedPhoto(record, uri)
            batchHashes += sourceHash
            remaining--
        }
        return RegistrationPlan(accepted, duplicates, overQuota)
    }
}

/** Explicit non-image MIME values are rejected before any decoder allocation. A null MIME is sniffed. */
internal fun isUnsupportedExplicitMime(mime: String?): Boolean {
    if (mime == null) return false
    val normalized = mime.lowercase(Locale.ROOT)
    if (!normalized.startsWith("image/")) return true
    return normalized == "image/svg+xml" || normalized.startsWith("image/svg+xml;")
}
