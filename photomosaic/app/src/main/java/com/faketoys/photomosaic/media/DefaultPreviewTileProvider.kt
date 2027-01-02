package com.faketoys.photomosaic.media

import android.content.res.Resources
import androidx.compose.ui.graphics.ImageBitmap
import com.faketoys.photomosaic.contract.PreviewTileProvider
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.engine.CacheBudget
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import java.io.File
import java.util.concurrent.atomic.AtomicLong

internal data class TileKey(val projectId: String, val photoId: String, val bucket: Int)

internal data class TileEntry(val image: ImageBitmap, val bytes: Long)

/** Decodes a working copy fitted to [bucket] (long-edge limit). Throws on any failure. */
internal interface TileDecoder {
    fun decode(file: File, bucket: Int): ImageBitmap
}

/** Injected cache limits so the LRU behaviour is JVM-testable without Android resources. */
internal class TileLimits(
    val windowWidthPx: Int,
    val windowHeightPx: Int,
    val memoryClassBytes: Long,
    val maxEntries: Int = Int.MAX_VALUE,
) {
    fun budgetBytes(stateMultiplier: Double): Long {
        val budget = CacheBudget.l2BudgetBytes(windowWidthPx, windowHeightPx, memoryClassBytes, stateMultiplier)
        // Keep the cache usable on degenerate inputs (zero-size window / zero heap) while never exceeding the formula.
        return if (budget > 0L) budget else 1L
    }
}

/**
 * Lazy preview tile provider (engineering contract section 9).
 *
 * [get] is non-blocking: it returns an exact-bucket tile, or a lower-bucket tile upscaled by the caller while the
 * exact bucket loads, or null. Decoding runs on [Dispatchers.Default] limited to 2 parallel jobs. Results are kept
 * in a byte-accounted LRU capped by the L2 budget (0.75 x min(2*W*H*4, 0.20*memoryClass), hard cap 32 MiB).
 * Missing/corrupt files are negatively cached so drawing never retries them unboundedly. This cache is never used
 * for export decoding.
 */
class DefaultPreviewTileProvider internal constructor(
    private val workingCopies: WorkingCopyStore,
    private val appScope: CoroutineScope,
    private val decoder: TileDecoder,
    private val limits: TileLimits,
    private val loadDispatcher: CoroutineDispatcher,
) : PreviewTileProvider {

    constructor(workingCopies: WorkingCopyStore, appScope: CoroutineScope) : this(
        workingCopies,
        appScope,
        ImageDecoderWorkCopyDecoder(),
        defaultTileLimits(),
        Dispatchers.Default.limitedParallelism(2),
    )

    private val lock = Any()
    private val mutableVersion = MutableStateFlow(0)
    override val version: StateFlow<Int> = mutableVersion.asStateFlow()

    private val lru = ByteLruCache<TileKey, TileEntry>(
        maxBytes = limits.budgetBytes(1.0),
        maxEntries = limits.maxEntries,
        sizeOf = { _, entry -> entry.bytes },
    )
    private var stateMultiplier = 1.0
    private var epoch = 0L
    private val nextRequestId = AtomicLong(0L)
    private val inFlight = HashMap<TileKey, Long>()
    private val failedKeys = LinkedHashSet<TileKey>()
    private val jobs = HashSet<Job>()

    override fun get(projectId: String, photoId: String, requiredPx: Int): ImageBitmap? {
        val bucket = bucketFor(requiredPx)
        val exactKey = TileKey(projectId, photoId, bucket)
        lru.get(exactKey)?.let { return it.image }
        var fallback: ImageBitmap? = null
        for (lower in lowerBuckets(bucket)) {
            val hit = lru.get(TileKey(projectId, photoId, lower))
            if (hit != null) {
                fallback = hit.image
                break
            }
        }
        schedule(exactKey)
        return fallback
    }

    override fun trim(level: Int) {
        when {
            level >= 20 -> clear()
            level >= 10 -> synchronized(lock) {
                stateMultiplier = 0.5
                lru.setCapacityBytes(limits.budgetBytes(stateMultiplier))
            }
        }
    }

    override fun clear() {
        val toCancel: List<Job>
        synchronized(lock) {
            epoch++
            inFlight.clear()
            failedKeys.clear()
            toCancel = jobs.toList()
            jobs.clear()
            lru.clear()
            stateMultiplier = 1.0
            lru.setCapacityBytes(limits.budgetBytes(stateMultiplier))
            mutableVersion.value = mutableVersion.value + 1
        }
        for (job in toCancel) job.cancel()
    }

    /** Accounted bytes currently held by the LRU (includes hardware bitmaps at width*height*4). */
    internal fun cachedBytes(): Long = lru.currentBytes

    internal fun cachedEntryCount(): Int = lru.size

    internal fun currentBudgetBytes(): Long = synchronized(lock) { limits.budgetBytes(stateMultiplier) }

    private fun schedule(key: TileKey) {
        val requestId: Long
        val myEpoch: Long
        synchronized(lock) {
            if (key in failedKeys) return
            if (inFlight.containsKey(key)) return
            requestId = nextRequestId.incrementAndGet()
            myEpoch = epoch
            inFlight[key] = requestId
        }
        val job = appScope.launch(loadDispatcher) {
            val decoded: ImageBitmap? = try {
                val file = workingCopies.fileFor(key.projectId, key.photoId)
                if (file.isFile) decoder.decode(file, key.bucket) else null
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                null
            }
            synchronized(lock) {
                if (inFlight[key] == requestId) inFlight.remove(key)
                if (myEpoch != epoch || decoded == null) {
                    if (myEpoch == epoch && decoded == null) rememberFailure(key)
                    return@launch
                }
                val bytes = decoded.width.toLong() * decoded.height.toLong() * 4L
                val stored = lru.put(key, TileEntry(decoded, bytes))
                if (stored) {
                    mutableVersion.value = mutableVersion.value + 1
                } else {
                    // The tile alone exceeds the whole budget: never cache or retry it.
                    rememberFailure(key)
                }
            }
        }
        synchronized(lock) {
            if (myEpoch == epoch) {
                jobs.add(job)
            } else {
                job.cancel()
            }
        }
        job.invokeOnCompletion { synchronized(lock) { jobs.remove(job) } }
    }

    private fun rememberFailure(key: TileKey) {
        failedKeys.add(key)
        while (failedKeys.size > MAX_FAILED_KEYS) {
            val it = failedKeys.iterator()
            if (it.hasNext()) {
                it.next()
                it.remove()
            }
        }
    }

    private companion object {
        const val MAX_FAILED_KEYS = 512

        fun bucketFor(requiredPx: Int): Int = when {
            requiredPx <= 96 -> 96
            requiredPx <= 192 -> 192
            else -> 384
        }

        fun lowerBuckets(bucket: Int): IntArray = when (bucket) {
            384 -> intArrayOf(192, 96)
            192 -> intArrayOf(96)
            else -> IntArray(0)
        }

        fun defaultTileLimits(): TileLimits {
            var width = 1080
            var height = 2400
            try {
                val dm = Resources.getSystem().displayMetrics
                if (dm.widthPixels > 0 && dm.heightPixels > 0) {
                    width = dm.widthPixels
                    height = dm.heightPixels
                }
            } catch (_: Throwable) {
                // Keep conservative fallback dimensions when the system resources are unavailable.
            }
            val memory = Runtime.getRuntime().maxMemory()
            val memoryBytes = if (memory > 0L) memory else 256L * 1024L * 1024L
            return TileLimits(windowWidthPx = width, windowHeightPx = height, memoryClassBytes = memoryBytes)
        }
    }
}
