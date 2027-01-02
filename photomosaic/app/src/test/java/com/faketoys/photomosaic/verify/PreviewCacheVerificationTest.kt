package com.faketoys.photomosaic.verify

import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.ImageBitmapConfig
import androidx.compose.ui.graphics.colorspace.ColorSpace
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import com.faketoys.photomosaic.contract.L3_MAX_BYTES
import com.faketoys.photomosaic.contract.L3_MAX_ENTRIES
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.engine.CacheBudget
import com.faketoys.photomosaic.media.ByteLruCache
import com.faketoys.photomosaic.media.DefaultPreviewTileProvider
import com.faketoys.photomosaic.media.TileDecoder
import com.faketoys.photomosaic.media.TileLimits
import java.io.File
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Independent t9 verification of AC-P01 (L2 cache budget, trim-to-budget, 1000-tile bounded residency) and
 * AC-P02 (L3 LRU caps). Pure JVM: the Compose ImageBitmap is replaced by a pixel-less fake; no Android runtime
 * is exercised, so this is not a device memory measurement.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class PreviewCacheVerificationTest {

    @get:Rule
    val temp = TemporaryFolder()

    // ------------------------------------------------------------------------------------------------ AC-P01

    @Test
    fun p01_cacheBudgetFormula_matchesContractValuesAndHardCap() {
        val mem256 = 256L * 1024 * 1024
        val official = CacheBudget.officialBytes(1080, 2400, mem256, 1.0)
        assertEquals("min(2*1080*2400*4, 0.20*256MiB)", 20_736_000L, official)
        assertEquals(19.775390625, official / 1048576.0, 1e-9)
        val budget = CacheBudget.l2BudgetBytes(1080, 2400, mem256, 1.0)
        assertEquals("min(official*0.75, 32MiB)", 15_552_000L, budget)
        assertEquals(14.83154296875, budget / 1048576.0, 1e-9)

        // Multiplier 0.5 (RUNNING_LOW) halves the official budget and therefore the L2 budget.
        val halfOfficial = CacheBudget.officialBytes(1080, 2400, mem256, 0.5)
        assertEquals((official * 0.5).toLong(), halfOfficial)
        assertEquals((halfOfficial * 0.75).toLong(), CacheBudget.l2BudgetBytes(1080, 2400, mem256, 0.5))
        assertEquals(7_776_000L, CacheBudget.l2BudgetBytes(1080, 2400, mem256, 0.5))

        // Memory-fraction branch: 1440x3200 screen => 36,864,000 bytes; 0.20*128MiB = 26,843,545 bytes wins.
        val mem128 = 128L * 1024 * 1024
        val officialSmallMem = CacheBudget.officialBytes(1440, 3200, mem128, 1.0)
        assertEquals((0.20 * mem128).toLong(), officialSmallMem)
        assertEquals(26_843_545L, officialSmallMem)
        assertEquals((officialSmallMem * 0.75).toLong(), CacheBudget.l2BudgetBytes(1440, 3200, mem128, 1.0))
        assertEquals(20_132_658L, CacheBudget.l2BudgetBytes(1440, 3200, mem128, 1.0))

        // 32 MiB hard cap for very large screens/heaps.
        assertEquals(32L * 1024 * 1024, CacheBudget.l2BudgetBytes(20_000, 20_000, 1024L * 1024 * 1024, 1.0))

        // TileLimits used by DefaultPreviewTileProvider delegates to the same formula.
        val limits = TileLimits(windowWidthPx = 1080, windowHeightPx = 2400, memoryClassBytes = mem256)
        assertEquals(budget, limits.budgetBytes(1.0))
        assertEquals(7_776_000L, limits.budgetBytes(0.5))
        // Degenerate inputs never produce a negative budget; the provider floors usable capacity at 1 byte.
        assertEquals(1L, TileLimits(0, 0, mem256).budgetBytes(1.0))
        assertEquals(1L, TileLimits(1080, 2400, 0L).budgetBytes(1.0))
    }

    @Test
    fun p02_byteLruCache_evictsByBytesEntriesLruOrderAndHonoursLimits() {
        val evicted = ArrayList<String>()
        val cache = ByteLruCache<String, String>(
            maxBytes = 100,
            maxEntries = 3,
            sizeOf = { _, v -> v.length.toLong() },
            onEvict = { k, _ -> evicted += k },
        )
        assertEquals(0L, cache.currentBytes)
        assertEquals(0, cache.size)
        assertTrue(cache.put("a", "a".repeat(40)))
        assertTrue(cache.put("b", "b".repeat(40)))
        assertTrue(cache.put("c", "c".repeat(20)))
        assertEquals(3, cache.size)
        assertEquals(100L, cache.currentBytes)
        assertEquals(listOf("a", "b", "c"), cache.keysInAccessOrder())

        // Accessing "a" makes it most-recently-used; inserting 40 more bytes must evict "b" (oldest), not "a".
        assertNotNull(cache.get("a"))
        assertTrue(cache.put("d", "d".repeat(40)))
        assertEquals(listOf("b"), evicted)
        assertEquals(3, cache.size)
        assertEquals(100L, cache.currentBytes)
        assertEquals(listOf("c", "a", "d"), cache.keysInAccessOrder())
        assertNull(cache.get("b"))
        assertTrue(cache.currentBytes <= cache.maxBytes)

        // Oversized single entry is refused and leaves the cache untouched.
        assertFalse(cache.put("huge", "x".repeat(101)))
        assertEquals(100L, cache.currentBytes)
        assertEquals(listOf("c", "a", "d"), cache.keysInAccessOrder())
        assertEquals(listOf("b"), evicted)

        // Replacing an existing key accounts the old value out and invokes onEvict for it.
        assertTrue(cache.put("a", "A".repeat(10)))
        assertEquals(listOf("b", "a"), evicted)
        assertEquals(3, cache.size)
        // d was LRU before a-put? order after get("a") was c,a,d -> put("a") removes and re-adds at MRU: c,d,a -> bytes 20+40+10=70
        assertEquals(70L, cache.currentBytes)
        assertEquals(listOf("c", "d", "a"), cache.keysInAccessOrder())

        // Entry-count cap: with a huge byte budget, maxEntries still bounds residency.
        val byCount = ByteLruCache<Int, String>(maxBytes = 1000, maxEntries = 3, sizeOf = { _, _ -> 10L })
        for (i in 0 until 10) assertTrue(byCount.put(i, "v$i"))
        assertEquals(3, byCount.size)
        assertEquals(30L, byCount.currentBytes)
        assertEquals(listOf(7, 8, 9), byCount.keysInAccessOrder())

        // remove() returns the value, updates bytes and runs onEvict.
        val removedEvict = ArrayList<Int>()
        val removable = ByteLruCache<Int, String>(maxBytes = 1000, maxEntries = 10, sizeOf = { _, v -> v.length.toLong() }, onEvict = { k, _ -> removedEvict += k })
        assertTrue(removable.put(1, "abc"))
        assertTrue(removable.put(2, "defg"))
        assertEquals("abc", removable.remove(1))
        assertNull(removable.remove(1))
        assertEquals(listOf(1), removedEvict)
        assertEquals(4L, removable.currentBytes)
        assertEquals(1, removable.size)

        // setCapacityBytes and trimTo evict LRU entries until the accounted bytes fit again.
        val trimmable = ByteLruCache<Int, Int>(maxBytes = 1000, maxEntries = 100, sizeOf = { _, v -> v.toLong() })
        for (i in 1..10) assertTrue(trimmable.put(i, 100))
        assertEquals(1000L, trimmable.currentBytes)
        trimmable.setCapacityBytes(450)
        assertEquals("whole entries only: 400 of 450", 400L, trimmable.currentBytes)
        assertEquals(listOf(7, 8, 9, 10), trimmable.keysInAccessOrder())
        trimmable.trimTo(250)
        assertEquals("whole entries only: 200 <= 250", 200L, trimmable.currentBytes)
        assertEquals(listOf(9, 10), trimmable.keysInAccessOrder())
        assertTrue(trimmable.currentBytes <= 450L)
        trimmable.trimTo(0)
        assertEquals(0L, trimmable.currentBytes)
        assertEquals(0, trimmable.size)

        // clear() drops everything and recycles through onEvict.
        assertTrue(cache.put("e", "e".repeat(5)))
        assertEquals(listOf("d", "a", "e"), cache.keysInAccessOrder())
        assertEquals(55L, cache.currentBytes)
        val before = evicted.size
        assertEquals(3, before)
        cache.clear()
        assertEquals(0L, cache.currentBytes)
        assertEquals(0, cache.size)
        assertEquals(before + 3, evicted.size)
        assertEquals(listOf("b", "a", "c", "d", "a", "e"), evicted)
        assertTrue(cache.put("f", "f".repeat(100)))
        assertEquals(100L, cache.currentBytes)
    }

    @Test
    fun p02_l3ExportLimits_areCappedAt12MiBAnd16Entries() {
        assertEquals("L3 byte cap", 12L * 1024 * 1024, L3_MAX_BYTES)
        assertEquals("L3 entry cap", 16, L3_MAX_ENTRIES)
        // The export renderer builds its cache from exactly these constants with size = width*height*4.
        val l3 = ByteLruCache<Pair<Int, Int>, Pair<Int, Int>>(
            maxBytes = L3_MAX_BYTES,
            maxEntries = L3_MAX_ENTRIES,
            sizeOf = { _, v -> v.first.toLong() * v.second.toLong() * 4L },
        )
        // 1000 typical small tiles (128x128x4 = 64 KiB) are bounded by the 16-entry cap.
        for (i in 0 until 1000) {
            val stored = l3.put(i to 0, 128 to 128)
            assertTrue(stored)
        }
        assertEquals(16, l3.size)
        assertEquals(16L * 64 * 1024, l3.currentBytes)
        assertTrue(l3.currentBytes <= L3_MAX_BYTES)
        // Byte cap: 1024x1024x4 = 4 MiB each, only 3 fit into 12 MiB.
        val big = ByteLruCache<Int, Pair<Int, Int>>(
            maxBytes = L3_MAX_BYTES,
            maxEntries = L3_MAX_ENTRIES,
            sizeOf = { _, v -> v.first.toLong() * v.second.toLong() * 4L },
        )
        for (i in 0 until 10) assertTrue(big.put(i, 1024 to 1024))
        assertEquals(3, big.size)
        assertEquals(12L * 1024 * 1024, big.currentBytes)
        assertEquals(listOf(7, 8, 9), big.keysInAccessOrder())
        // A single tile larger than the whole L3 budget is refused (the renderer then uses it transiently).
        assertFalse(big.put(99, 4096 to 4096))
        assertEquals(3, big.size)
        assertEquals(12L * 1024 * 1024, big.currentBytes)
    }

    // ------------------------------------------------------------------------------------------------ AC-P01 provider

    @Test
    fun p01_previewTileProvider_1000RequestsStayWithinBudgetAndTrimToHalfThenClear() = runTest {
        val root = temp.newFolder("tiles")
        val store = FakeStore(root)
        val decodeCalls = AtomicInteger(0)
        val decodedBuckets = ArrayList<Int>()
        val decoder = object : TileDecoder {
            override fun decode(file: File, bucket: Int): ImageBitmap {
                decodeCalls.incrementAndGet()
                decodedBuckets += bucket
                return FakeImageBitmap(512, 512)
            }
        }
        val limits = TileLimits(windowWidthPx = 1080, windowHeightPx = 2400, memoryClassBytes = 256L * 1024 * 1024)
        val provider = DefaultPreviewTileProvider(
            workingCopies = store,
            appScope = this,
            decoder = decoder,
            limits = limits,
            loadDispatcher = UnconfinedTestDispatcher(testScheduler),
        )
        val budget = 15_552_000L // 512x512x4 = 1,048,576 bytes => at most 14 tiles fit
        assertEquals(budget, provider.currentBudgetBytes())
        val versionBefore = provider.version.value

        // 1000 distinct tiles requested at the largest bucket: never more than the budget allows stay resident.
        for (i in 0 until 1000) {
            val image = provider.get("p", "id$i", 380)
            assertNull("first request is asynchronous", image)
        }
        assertEquals("one decode scheduled per distinct request", 1000, decodeCalls.get())
        assertEquals("bucket 384 for requiredPx 380", setOf(384), decodedBuckets.toSet())
        val maxResident = (budget / (512L * 512L * 4L)).toInt()
        assertEquals(14, maxResident)
        assertTrue("resident entries ${provider.cachedEntryCount()} <= $maxResident", provider.cachedEntryCount() <= maxResident)
        assertTrue("resident bytes ${provider.cachedBytes()} <= $budget", provider.cachedBytes() <= budget)
        assertEquals(14, provider.cachedEntryCount())
        assertEquals((14L * 512 * 512 * 4), provider.cachedBytes())
        assertTrue("version advanced on stores", provider.version.value > versionBefore)

        // Exact-bucket hit returns the cached tile without a new decode.
        val callsBeforeHit = decodeCalls.get()
        val hit = provider.get("p", "id999", 380)
        assertNotNull(hit)
        assertEquals(512, hit!!.width)
        assertEquals(512, hit.height)
        assertEquals("cache hit must not decode again", callsBeforeHit, decodeCalls.get())

        // Lower-bucket fallback: id0's 384 tile was evicted; decoding its 96 bucket gives an immediate fallback later.
        assertNull(provider.get("p", "id0", 80)) // bucket 96, schedules decode
        val callsBeforeFallback = decodeCalls.get()
        val fallback = provider.get("p", "id0", 380) // exact 384 missing -> returns cached 96 tile now
        assertNotNull("lower-bucket tile is returned immediately as an upscaled fallback", fallback)
        assertTrue("requesting 384 also schedules the exact bucket", decodeCalls.get() == callsBeforeFallback + 1)
        val exactAfter = provider.get("p", "id0", 380)
        assertNotNull(exactAfter)
        // The fallback tile was the cached lower bucket; the exact bucket has now been decoded as a distinct image.
        assertNotSame("exact bucket replaces the lower-bucket fallback once cached", fallback, exactAfter)
        assertSame("subsequent requests use the exact bucket", exactAfter, provider.get("p", "id0", 380))
        assertTrue(provider.cachedBytes() <= provider.currentBudgetBytes())

        // onTrimMemory(RUNNING_LOW=10): budget halves and the cache is immediately shrunk to the new budget.
        provider.trim(10)
        assertEquals(7_776_000L, provider.currentBudgetBytes())
        assertTrue("entries ${provider.cachedEntryCount()} after trim", provider.cachedEntryCount() <= 7)
        assertTrue("bytes ${provider.cachedBytes()} after trim", provider.cachedBytes() <= 7_776_000L)
        assertEquals(7, provider.cachedEntryCount())
        // RUNNING_CRITICAL=15 keeps the halved budget bounded.
        provider.trim(15)
        assertTrue(provider.cachedBytes() <= 7_776_000L)
        assertTrue(provider.cachedEntryCount() <= 7)
        // Low-severity trim (5) does not grow the budget or the resident bytes.
        val bytesBefore = provider.cachedBytes()
        provider.trim(5)
        assertEquals(bytesBefore, provider.cachedBytes())
        // UI_HIDDEN=20 clears everything and restores the full budget for the next foreground session.
        val versionBeforeClear = provider.version.value
        provider.trim(20)
        assertEquals(0, provider.cachedEntryCount())
        assertEquals(0L, provider.cachedBytes())
        assertEquals(budget, provider.currentBudgetBytes())
        assertTrue(provider.version.value > versionBeforeClear)
    }

    @Test
    fun p01_previewTileProvider_negativeCacheAvoidsUnboundedRetryAndClearResets() = runTest {
        val root = temp.newFolder("bad-tiles")
        val store = FakeStore(root)
        var attempts = 0
        val decoder = object : TileDecoder {
            override fun decode(file: File, bucket: Int): ImageBitmap {
                attempts++
                throw IllegalStateException("corrupt working copy")
            }
        }
        val limits = TileLimits(1080, 2400, 256L * 1024 * 1024)
        val provider = DefaultPreviewTileProvider(store, this, decoder, limits, UnconfinedTestDispatcher(testScheduler))
        for (round in 0 until 5) {
            assertNull(provider.get("p", "missing", 380))
        }
        assertEquals("failed key is negatively cached and not retried", 1, attempts)
        assertEquals(0, provider.cachedEntryCount())
        assertEquals(0L, provider.cachedBytes())
        provider.clear()
        assertNull(provider.get("p", "missing", 380))
        assertEquals("clear() resets the negative cache", 2, attempts)
        assertEquals(15_552_000L, provider.currentBudgetBytes())
    }

    // ------------------------------------------------------------------------------------------------ fakes

    private class FakeImageBitmap(override val width: Int, override val height: Int) : ImageBitmap {
        override val config: ImageBitmapConfig get() = ImageBitmapConfig.Argb8888
        override val hasAlpha: Boolean get() = true
        override val colorSpace: ColorSpace get() = ColorSpaces.Srgb
        override fun prepareToDraw() = Unit
        override fun readPixels(buffer: IntArray, startX: Int, startY: Int, width: Int, height: Int, bufferOffset: Int, stride: Int) {
            throw UnsupportedOperationException("JVM-only fake")
        }
    }

    private class FakeStore(private val root: File) : WorkingCopyStore {
        private val created = HashSet<String>()
        override fun projectDir(projectId: String): File {
            val dir = File(root, projectId)
            dir.mkdirs()
            return dir
        }

        override fun fileFor(projectId: String, photoId: String): File {
            val dir = projectDir(projectId)
            val file = File(dir, "$photoId.jpg")
            if (created.add(file.path)) {
                file.writeBytes(byteArrayOf(1, 2, 3))
            }
            return file
        }

        override suspend fun deletePhoto(projectId: String, photoId: String) {
            fileFor(projectId, photoId).delete()
        }

        override suspend fun deleteProject(projectId: String) {
            projectDir(projectId).deleteRecursively()
        }
    }
}
