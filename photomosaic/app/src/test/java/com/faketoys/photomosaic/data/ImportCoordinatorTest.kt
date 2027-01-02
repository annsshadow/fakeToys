@file:OptIn(ExperimentalCoroutinesApi::class)

package com.faketoys.photomosaic.data

import com.faketoys.photomosaic.contract.ImportBatchResult
import com.faketoys.photomosaic.contract.ImportFailure
import com.faketoys.photomosaic.contract.ImportState
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.PixelSize
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.WorkingCopyStore
import java.io.File
import java.io.IOException
import java.util.ArrayDeque
import java.util.Collections
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Behavioural specs for DefaultImportCoordinator against in-memory/Room-shaped fakes. They pin the
 * contract counters, cleanup of rows/files on every failure path, cancellation semantics (finish
 * in-flight, cancel the rest), the two-worker ceiling, and recovery's bias against deleting data
 * when the database cannot be read.
 */
class ImportCoordinatorTest {
    @get:Rule
    val temp = TemporaryFolder()

    @Test
    fun initialState_batchLimit_andEmptyStartAreHarmless() = runTest {
        val env = Env(temp, batchLimit = 250)
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertEquals(ImportState.Idle, coordinator.state.value)
            assertEquals(0, coordinator.nextBatchLimit(0))
            assertEquals(0, coordinator.nextBatchLimit(-7))
            assertEquals(10, coordinator.nextBatchLimit(10))
            assertEquals(250, coordinator.nextBatchLimit(300))
            coordinator.cancelImport()
            coordinator.clearTerminalState()
            assertFalse(coordinator.startImport("p1", emptyList()))
            assertTrue(coordinator.state.value is ImportState.Idle)
            assertTrue(env.store.snapshot().isEmpty())
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun successfulImport_writesCopiesCommitsRows_andPublishesResult() = runTest {
        val env = Env(temp, now = 2_000L)
        env.store.addProject("p1")
        env.mime = { uri -> if (uri.endsWith(".png")) "image/png" else null }
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        val uris = listOf("uri://a.jpg", "uri://b.png", "uri://c.jpg")
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertTrue(coordinator.startImport("p1", uris))
            assertEquals(
                ImportState.Running(projectId = "p1", total = 3, processed = 0, currentPhotoId = null),
                coordinator.state.value,
            )
            advanceUntilIdle()
            val expected = ImportBatchResult(
                projectId = "p1",
                receivedCount = 3,
                acceptedCount = 3,
                readyCount = 3,
                failedCount = 0,
                duplicateCount = 0,
                overQuotaCount = 0,
                cancelledCount = 0,
                failures = emptyList(),
            )
            assertEquals(ImportState.Finished(expected), coordinator.state.value)

            val rows = env.store.snapshot()
            assertEquals(listOf("photo-1", "photo-2", "photo-3"), rows.map { it.id })
            assertEquals(listOf(0, 1, 2), rows.map { it.orderIndex })
            assertEquals(listOf(null, "image/png", null), rows.map { it.sourceMime })
            assertEquals(uris.map(::sha256Hex), rows.map { it.sourceUriHash })
            assertTrue(rows.all { it.projectId == "p1" && it.state == PhotoState.READY })
            assertTrue(rows.all { it.width == 640 && it.height == 480 })
            assertTrue(rows.all { it.createdAtMillis == 2_000L && it.updatedAtMillis == 2_000L })
            assertTrue(rows.all { it.failureReason == null })
            for ((index, uri) in uris.withIndex()) {
                val file = env.copies.fileFor("p1", "photo-${index + 1}")
                assertEquals(uri, file.readText())
            }
            assertInvariant(expected)

            coordinator.clearTerminalState()
            assertEquals(ImportState.Idle, coordinator.state.value)
            coordinator.clearTerminalState()
            assertEquals(ImportState.Idle, coordinator.state.value)
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun duplicatesAndQuota_followReceivedEqualsAcceptedPlusDuplicatePlusOverQuota() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        repeat(999) { index ->
            env.store.addPhoto(
                record(
                    id = "existing-$index",
                    orderIndex = index,
                    sourceUriHash = sha256Hex("existing://$index"),
                ),
            )
        }
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertTrue(
                coordinator.startImport("p1", listOf("existing://0", "new://1", "new://2")),
            )
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(3, result.receivedCount)
            assertEquals(1, result.acceptedCount)
            assertEquals(1, result.duplicateCount)
            assertEquals(1, result.overQuotaCount)
            assertEquals(1, result.readyCount)
            assertEquals(0, result.failedCount)
            assertEquals(0, result.cancelledCount)
            assertTrue(result.failures.isEmpty())
            assertInvariant(result)

            val rows = env.store.snapshot()
            assertEquals(1_000, rows.size)
            val imported = rows.single { it.id == "photo-1" }
            assertEquals(999, imported.orderIndex)
            assertEquals(PhotoState.READY, imported.state)
            assertEquals(sha256Hex("new://1"), imported.sourceUriHash)
            assertFalse(rows.any { it.sourceUriHash == sha256Hex("new://2") })
            assertEquals(setOf("photo-1.jpg"), env.projectFiles("p1"))
            assertEquals("new://1", env.copies.fileFor("p1", "photo-1").readText())
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun itemFailures_areClassifiedPerItem_andPartialFilesAndRowsAreRemoved() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        env.mime = { uri -> if (uri == "uri://unsupported") "image/svg+xml" else "image/jpeg" }
        val seenMimes = HashMap<String, String?>()
        val processor = PhotoWorkCopyWriter { target, uri, sourceMime ->
            seenMimes[uri] = sourceMime
            when (uri) {
                "uri://ok" -> {
                    target.parentFile?.mkdirs()
                    target.writeText("ok-bytes")
                    PixelSize(10, 20)
                }
                "uri://decode" -> {
                    target.parentFile?.mkdirs()
                    target.writeText("partial")
                    throw ImportItemFailure(PhotoFailureReason.DECODE_FAILED)
                }
                "uri://oom" -> throw OutOfMemoryError("simulated decode allocation failure")
                "uri://unexpected" -> throw IllegalStateException("simulated decoder bug")
                "uri://unsupported" -> throw ImportItemFailure(PhotoFailureReason.UNSUPPORTED_FORMAT)
                "uri://disk" -> throw ImportItemFailure(PhotoFailureReason.WRITE_FAILED)
                "uri://read" -> throw ImportItemFailure(PhotoFailureReason.READ_FAILED)
                else -> error("unexpected uri")
            }
        }
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        val uris = listOf("uri://ok", "uri://decode", "uri://oom", "uri://unexpected", "uri://unsupported", "uri://disk", "uri://read")
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher, processor)
            assertTrue(coordinator.startImport("p1", uris))
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(7, result.receivedCount)
            assertEquals(7, result.acceptedCount)
            assertEquals(1, result.readyCount)
            assertEquals(6, result.failedCount)
            assertEquals(0, result.cancelledCount)
            assertEquals(0, result.duplicateCount)
            assertEquals(0, result.overQuotaCount)
            assertInvariant(result)
            assertEquals(
                mapOf(
                    "uri://decode" to PhotoFailureReason.DECODE_FAILED,
                    "uri://oom" to PhotoFailureReason.DECODE_FAILED,
                    "uri://unexpected" to PhotoFailureReason.DECODE_FAILED,
                    "uri://unsupported" to PhotoFailureReason.UNSUPPORTED_FORMAT,
                    "uri://disk" to PhotoFailureReason.WRITE_FAILED,
                    "uri://read" to PhotoFailureReason.READ_FAILED,
                ),
                result.failures.associate { it.sourceUri to it.reason },
            )
            assertEquals(6, result.failures.size)
            assertTrue(result.failures.none { it.sourceUri == "uri://ok" })
            assertEquals("image/svg+xml", seenMimes["uri://unsupported"])

            val rows = env.store.snapshot()
            assertEquals(listOf("photo-1"), rows.map { it.id })
            assertEquals(PhotoState.READY, rows.single().state)
            assertEquals(10, rows.single().width)
            assertEquals(20, rows.single().height)
            assertNull(rows.single().failureReason)
            assertEquals(setOf("photo-1.jpg"), env.projectFiles("p1"))
            assertEquals("ok-bytes", env.copies.fileFor("p1", "photo-1").readText())
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun markReadyFalseOrThrow_isWriteFailed_andRemovesCopies() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        env.store.markReadyReturnFalseFor += "photo-2"
        env.store.markReadyThrowFor += "photo-3"
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            val uris = listOf("uri://a", "uri://b", "uri://c")
            assertTrue(coordinator.startImport("p1", uris))
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(3, result.receivedCount)
            assertEquals(3, result.acceptedCount)
            assertEquals(1, result.readyCount)
            assertEquals(2, result.failedCount)
            assertEquals(0, result.cancelledCount)
            assertInvariant(result)
            assertEquals(
                listOf(
                    ImportFailure("uri://b", PhotoFailureReason.WRITE_FAILED),
                    ImportFailure("uri://c", PhotoFailureReason.WRITE_FAILED),
                ),
                result.failures,
            )
            assertEquals(listOf("photo-1"), env.store.snapshot().map { it.id })
            assertEquals(setOf("photo-1.jpg"), env.projectFiles("p1"))
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun markReadyThrowsAndRowDeleteFails_finalPassCleansRow_andCountsRemainInvariant() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        env.store.markReadyThrowFor += "photo-1"
        env.store.deleteRowThrowFor += "photo-1"
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertTrue(coordinator.startImport("p1", listOf("uri://a")))
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(1, result.receivedCount)
            assertEquals(1, result.acceptedCount)
            assertEquals(0, result.readyCount)
            assertEquals(1, result.failedCount)
            assertEquals(0, result.cancelledCount)
            assertEquals(listOf(ImportFailure("uri://a", PhotoFailureReason.WRITE_FAILED)), result.failures)
            assertInvariant(result)
            assertTrue(env.store.snapshot().isEmpty())
            assertEquals(emptySet<String>(), env.projectFiles("p1"))
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun registrationReadFailure_accountsWholeBatchAsFailed_andLeavesNothingRunning() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        env.store.getPhotosErrors["p1"] = IllegalStateException("simulated database read failure")
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        val uris = listOf("uri://a", "uri://b", "uri://c")
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertTrue(coordinator.startImport("p1", uris))
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(3, result.receivedCount)
            assertEquals(3, result.acceptedCount)
            assertEquals(0, result.readyCount)
            assertEquals(3, result.failedCount)
            assertEquals(0, result.duplicateCount)
            assertEquals(0, result.overQuotaCount)
            assertEquals(0, result.cancelledCount)
            assertEquals(
                uris.map { ImportFailure(it, PhotoFailureReason.WRITE_FAILED) },
                result.failures,
            )
            assertInvariant(result)
            assertTrue(env.store.snapshot().isEmpty())
            assertEquals(emptySet<String>(), env.projectFiles("p1"))
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun registrationRowInsertFailure_isItemWriteFailure_andOtherPhotosContinue() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        env.store.insertErrorAtCall = 2
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertTrue(coordinator.startImport("p1", listOf("uri://a", "uri://b", "uri://c")))
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(3, result.receivedCount)
            assertEquals(3, result.acceptedCount)
            assertEquals(2, result.readyCount)
            assertEquals(1, result.failedCount)
            assertEquals(0, result.cancelledCount)
            assertEquals(listOf(ImportFailure("uri://b", PhotoFailureReason.WRITE_FAILED)), result.failures)
            assertInvariant(result)
            val rows = env.store.snapshot()
            assertEquals(listOf("photo-1", "photo-3"), rows.map { it.id })
            assertTrue(rows.all { it.state == PhotoState.READY })
            assertEquals(setOf("photo-1.jpg", "photo-3.jpg"), env.projectFiles("p1"))
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun cancelBeforeWorkersStart_leavesNoRowsOrCopies_andReportsAllAcceptedAsCancelled() = runTest {
        val env = Env(temp)
        env.store.addProject("p1")
        val dispatcher = StandardTestDispatcher(testScheduler)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        try {
            val coordinator = env.coordinator(scope, dispatcher, dispatcher)
            assertTrue(coordinator.startImport("p1", listOf("uri://a", "uri://b", "uri://c")))
            coordinator.clearTerminalState() // Running is not terminal and must stay Running.
            assertTrue(coordinator.state.value is ImportState.Running)
            coordinator.cancelImport()
            advanceUntilIdle()
            val result = (coordinator.state.value as ImportState.Finished).result
            assertEquals(3, result.receivedCount)
            assertEquals(3, result.acceptedCount)
            assertEquals(0, result.readyCount)
            assertEquals(0, result.failedCount)
            assertEquals(3, result.cancelledCount)
            assertTrue(result.failures.isEmpty())
            assertInvariant(result)
            assertTrue(env.store.snapshot().isEmpty())
            assertEquals(emptySet<String>(), env.projectFiles("p1"))
            coordinator.clearTerminalState()
            assertEquals(ImportState.Idle, coordinator.state.value)
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun concurrentRun_usesAtMostTwoWorkers_rejectsBusyStarts_andCancellationKeepsOnlyInflight() = runBlocking {
        val env = Env(temp)
        env.store.addProject("p1")
        val entered = CountDownLatch(2)
        val release = CountDownLatch(1)
        val active = AtomicInteger(0)
        val maxActive = AtomicInteger(0)
        val started = ConcurrentLinkedQueue<String>()
        val processor = PhotoWorkCopyWriter { target, uri, _ ->
            val now = active.incrementAndGet()
            maxActive.accumulateAndGet(now) { a, b -> maxOf(a, b) }
            started += uri
            entered.countDown()
            val released = release.await(5, TimeUnit.SECONDS)
            try {
                if (!released) throw IllegalStateException("test gate timed out")
                target.parentFile?.mkdirs()
                target.writeText(uri)
                PixelSize(100, 200)
            } finally {
                active.decrementAndGet()
            }
        }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val coordinator = env.coordinator(
            scope,
            Dispatchers.IO,
            Dispatchers.IO.limitedParallelism(2),
            processor,
        )
        val uris = listOf("uri://1", "uri://2", "uri://3", "uri://4", "uri://5")
        try {
            assertTrue(coordinator.startImport("p1", uris))
            assertTrue("two workers should reach the processor", entered.await(5, TimeUnit.SECONDS))
            assertEquals(2, active.get())
            val running = coordinator.state.value as ImportState.Running
            assertEquals("p1", running.projectId)
            assertEquals(5, running.total)
            assertFalse(coordinator.startImport("p1", listOf("uri://late")))
            assertFalse(coordinator.startImport("p2", listOf("uri://late")))
            assertTrue(coordinator.state.value is ImportState.Running)

            // Let the cancelled run respond only after the third task cannot have been claimed:
            // both workers are still blocked inside the processor.
            coordinator.cancelImport()
            release.countDown()
            val finished = withTimeout(5_000) {
                coordinator.state.first { it is ImportState.Finished }
            } as ImportState.Finished
            val result = finished.result
            assertEquals(5, result.receivedCount)
            assertEquals(5, result.acceptedCount)
            assertEquals(2, result.readyCount)
            assertEquals(0, result.failedCount)
            assertEquals(0, result.duplicateCount)
            assertEquals(0, result.overQuotaCount)
            assertEquals(3, result.cancelledCount)
            assertTrue(result.failures.isEmpty())
            assertInvariant(result)
            assertEquals(2, maxActive.get())
            assertEquals(2, started.size)
            assertTrue(started.containsAll(listOf("uri://1", "uri://2")))

            val rows = env.store.snapshot()
            val readyIds = rows.filter { it.state == PhotoState.READY }.map { it.id }.toSet()
            assertEquals(2, readyIds.size)
            assertTrue(rows.all { it.state == PhotoState.READY })
            val readyHashes = rows.map { it.sourceUriHash }.toSet()
            assertEquals(setOf(sha256Hex("uri://1"), sha256Hex("uri://2")), readyHashes)
            assertEquals(readyIds.map { "$it.jpg" }.toSet(), env.projectFiles("p1"))
            assertFalse(env.projectFiles("p1").contains("photo-3.jpg"))
            assertFalse(env.projectFiles("p1").contains("photo-4.jpg"))
            assertFalse(env.projectFiles("p1").contains("photo-5.jpg"))
        } finally {
            release.countDown()
            scope.cancel()
        }
    }

    @Test
    fun retryUnavailable_onlyPromotesAnUnavailablePhotoWhoseCopyIsValid() = runBlocking {
        val env = Env(temp, now = 777L)
        env.store.addProject("p1")
        env.store.addProject("p2")
        env.store.addPhoto(record("u-good", state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record("u-missing", state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record("u-corrupt", state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record("u-zero", state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record("u-inspect-throws", state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record("u-ready", state = PhotoState.READY, width = 5, height = 6))
        env.store.addPhoto(record("u-foreign", projectId = "p2", state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        for (id in listOf("u-good", "u-corrupt", "u-zero", "u-inspect-throws", "u-ready")) {
            env.writeCopy("p1", id, "bytes-$id")
        }
        env.writeCopy("p2", "u-foreign", "bytes-foreign")
        env.inspect = { file ->
            when (file.name) {
                "u-good.jpg" -> PixelSize(400, 300)
                "u-corrupt.jpg" -> null
                "u-zero.jpg" -> PixelSize(0, 10)
                "u-inspect-throws.jpg" -> throw IllegalStateException("inspector bug")
                "u-foreign.jpg" -> PixelSize(8, 9)
                else -> null
            }
        }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val coordinator = env.coordinator(scope, Dispatchers.IO, Dispatchers.IO.limitedParallelism(2))
        try {
            assertTrue(coordinator.retryUnavailable("p1", "u-good"))
            val good = env.store.photo("u-good")!!
            assertEquals(PhotoState.READY, good.state)
            assertEquals(400, good.width)
            assertEquals(300, good.height)
            assertNull(good.failureReason)
            assertEquals(777L, good.updatedAtMillis)
            assertEquals(1L, good.createdAtMillis)

            assertFalse(coordinator.retryUnavailable("p1", "u-missing"))
            assertFalse(coordinator.retryUnavailable("p1", "u-corrupt"))
            assertFalse(coordinator.retryUnavailable("p1", "u-zero"))
            assertFalse(coordinator.retryUnavailable("p1", "u-inspect-throws"))
            assertFalse(coordinator.retryUnavailable("p1", "u-ready"))
            assertEquals(PhotoState.READY, env.store.photo("u-ready")!!.state)
            assertEquals(5, env.store.photo("u-ready")!!.width)
            assertFalse(coordinator.retryUnavailable("p1", "u-foreign"))
            val foreign = env.store.photo("u-foreign")!!
            assertEquals(PhotoState.UNAVAILABLE, foreign.state)
            assertEquals(PhotoFailureReason.INTERNAL_COPY_MISSING, foreign.failureReason)
            assertFalse(coordinator.retryUnavailable("p1", "does-not-exist"))
            for (id in listOf("u-missing", "u-corrupt", "u-zero", "u-inspect-throws")) {
                val row = env.store.photo(id)!!
                assertEquals(id, PhotoState.UNAVAILABLE, row.state)
                assertEquals(id, PhotoFailureReason.INTERNAL_COPY_MISSING, row.failureReason)
            }

            env.store.retryError = IllegalStateException("simulated write failure")
            assertFalse(coordinator.retryUnavailable("p2", "u-foreign"))
            assertEquals(PhotoState.UNAVAILABLE, env.store.photo("u-foreign")!!.state)
            env.store.retryError = null
            assertTrue(coordinator.retryUnavailable("p2", "u-foreign"))
            val retried = env.store.photo("u-foreign")!!
            assertEquals(PhotoState.READY, retried.state)
            assertEquals(8, retried.width)
            assertEquals(9, retried.height)
            assertEquals(777L, retried.updatedAtMillis)

            env.store.getPhotosErrors["p1"] = IllegalStateException("simulated read failure")
            assertFalse(coordinator.retryUnavailable("p1", "u-good"))
            env.store.getPhotosErrors.clear()
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun removePhotos_removeUnavailable_andClearPhotos_deleteRowsAndCopiesScopedToProject() = runBlocking {
        val env = Env(temp)
        env.store.addProject("p1")
        env.store.addProject("p2")
        env.store.addPhoto(record("a", orderIndex = 0, sourceUriHash = "ha"))
        env.store.addPhoto(record("b", orderIndex = 1, sourceUriHash = "hb"))
        env.store.addPhoto(record("c", orderIndex = 2, state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record("imp", orderIndex = 3, state = PhotoState.IMPORTING))
        env.store.addPhoto(record("x", projectId = "p2", orderIndex = 0, sourceUriHash = "hx"))
        for (id in listOf("a", "b", "c", "imp")) env.writeCopy("p1", id, "bytes-$id")
        env.writeCopy("p2", "x", "bytes-x")
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val coordinator = env.coordinator(scope, Dispatchers.IO, Dispatchers.IO.limitedParallelism(2))
        try {
            coordinator.removePhotos("p1", listOf("a", "missing", "a"))
            assertEquals(listOf(listOf("a", "missing")), env.store.removeRequests)
            assertEquals(setOf("b", "c", "imp", "x"), env.store.snapshot().map { it.id }.toSet())
            assertFalse(env.copies.fileFor("p1", "a").exists())
            assertTrue(env.copies.fileFor("p1", "b").exists())
            assertTrue(env.copies.fileFor("p2", "x").exists())

            coordinator.removePhotos("p1", emptyList())
            assertEquals(1, env.store.removeRequests.size) // no call for an empty request

            // A row is already deleted; a failing file cleanup must not resurrect it or throw.
            env.copies.throwOnDelete = "b"
            coordinator.removePhotos("p1", listOf("b"))
            assertNull(env.store.photo("b"))
            assertEquals(setOf("c", "imp", "x"), env.store.snapshot().map { it.id }.toSet())
            assertTrue(env.copies.fileFor("p1", "b").exists()) // orphan left for startup reconciliation

            env.copies.throwOnDelete = null
            assertTrue(env.copies.fileFor("p1", "b").delete()) // simulate the reconciliation pass
            coordinator.removeUnavailable("p1")
            assertNull(env.store.photo("c"))
            assertEquals(setOf("imp", "x"), env.store.snapshot().map { it.id }.toSet())
            assertTrue(env.copies.fileFor("p1", "imp").exists())
            assertTrue(env.copies.fileFor("p2", "x").exists())
            assertEquals(setOf("imp.jpg"), env.projectFiles("p1"))
            val requestsBeforeNoop = env.store.removeRequests.size
            coordinator.removeUnavailable("p1") // only IMPORTING remains -> no Unavailable rows
            assertEquals(requestsBeforeNoop, env.store.removeRequests.size)
            assertEquals(listOf("c"), env.store.removeRequests.last())

            coordinator.clearPhotos("p1")
            assertNull(env.store.photo("imp"))
            assertEquals(listOf("x"), env.store.snapshot().map { it.id })
            assertEquals(emptySet<String>(), env.projectFiles("p1"))
            assertTrue(env.copies.fileFor("p2", "x").exists())
            val clearRequestCount = env.store.removeRequests.size
            coordinator.clearPhotos("p1") // already empty: harmless
            assertEquals(clearRequestCount, env.store.removeRequests.size)
            assertEquals(listOf("x"), env.store.snapshot().map { it.id })
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun recoverOnStartup_deletesImportingRowsAndAllOrphans_butKeepsReadyAndUnavailableCopies() = runBlocking {
        val env = Env(temp)
        // Recovery names must be canonical UUID.jpg (32-hex compact is also supported).
        val r = "10000000-0000-0000-0000-000000000001"
        val u = "10000000-0000-0000-0000-000000000002"
        val i1 = "10000000-0000-0000-0000-000000000003"
        val r2 = "10000000-0000-0000-0000-000000000004"
        val i2 = "10000000-0000-0000-0000-000000000005"
        for (id in listOf("p1", "p2", "p-empty")) env.store.addProject(id)
        env.store.addPhoto(record(r, orderIndex = 0, sourceUriHash = "hr"))
        env.store.addPhoto(record(u, orderIndex = 1, state = PhotoState.UNAVAILABLE, failure = PhotoFailureReason.INTERNAL_COPY_MISSING))
        env.store.addPhoto(record(i1, orderIndex = 2, state = PhotoState.IMPORTING))
        env.store.addPhoto(record(r2, projectId = "p2", orderIndex = 0, sourceUriHash = "hr2"))
        env.store.addPhoto(record(i2, projectId = "p2", orderIndex = 1, state = PhotoState.IMPORTING))
        for (id in listOf(r, u, i1)) env.writeCopy("p1", id, "bytes-$id")
        for (id in listOf(r2, i2)) env.writeCopy("p2", id, "bytes-$id")
        env.writeFile("p1/$r.jpg.part", "half")
        env.writeFile("p1/$i1.jpg.part", "half")
        env.writeFile("p1/orphan.jpg", "orphan")
        env.writeFile("p1/orphan.jpg.part", "orphan-part")
        env.writeFile("p1/sub/child.txt", "nested")
        env.writeFile("p-empty/orphan.jpg", "orphan")
        env.writeFile("ghost-project/orphan.jpg", "orphan")
        env.writeFile("stray.jpg", "orphan")
        env.writeFile("p2/$i2.jpg.part", "half")
        // Simulate a failing direct delete for i1: reconciliation must still remove its final file.
        env.copies.throwOnDelete = i1
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val coordinator = env.coordinator(scope, Dispatchers.IO, Dispatchers.IO.limitedParallelism(2))
        try {
            coordinator.recoverOnStartup()
            assertEquals(setOf(r, u, r2), env.store.snapshot().map { it.id }.toSet())
            assertTrue(env.copies.fileFor("p1", r).exists())
            assertTrue(env.copies.fileFor("p1", u).exists())
            assertTrue(env.copies.fileFor("p2", r2).exists())
            assertFalse(env.copies.fileFor("p1", i1).exists())
            assertFalse(env.copies.fileFor("p2", i2).exists())
            assertEquals(setOf("$r.jpg", "$u.jpg"), env.projectFiles("p1"))
            assertEquals(setOf("$r2.jpg"), env.projectFiles("p2"))
            assertTrue(env.copies.projectDir("p-empty").isDirectory)
            assertEquals(emptySet<String>(), env.projectFiles("p-empty"))
            assertEquals(setOf("p1", "p2", "p-empty"), env.root.list()!!.toSet())
            assertFalse(File(env.root, "stray.jpg").exists())
            assertFalse(File(env.root, "ghost-project").exists())
            assertEquals("bytes-$r", env.copies.fileFor("p1", r).readText())

            env.copies.throwOnDelete = null
            coordinator.recoverOnStartup() // idempotent second launch
            assertEquals(setOf(r, u, r2), env.store.snapshot().map { it.id }.toSet())
            assertTrue(env.copies.fileFor("p1", r).exists())
            assertTrue(env.copies.fileFor("p1", u).exists())
            assertTrue(env.copies.fileFor("p2", r2).exists())
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun recoverOnStartup_databaseReadFailuresNeverDeleteRowsOrCopies() = runBlocking {
        val env = Env(temp)
        val r = "20000000-0000-0000-0000-000000000001"
        val i1 = "20000000-0000-0000-0000-000000000002"
        val r2 = "20000000-0000-0000-0000-000000000003"
        val i2 = "20000000-0000-0000-0000-000000000004"
        for (id in listOf("p1", "p2")) env.store.addProject(id)
        env.store.addPhoto(record(r, orderIndex = 0, sourceUriHash = "hr"))
        env.store.addPhoto(record(i1, orderIndex = 1, state = PhotoState.IMPORTING))
        env.store.addPhoto(record(r2, projectId = "p2", orderIndex = 0, sourceUriHash = "hr2"))
        env.store.addPhoto(record(i2, projectId = "p2", orderIndex = 1, state = PhotoState.IMPORTING))
        for (id in listOf(r, i1)) env.writeCopy("p1", id, "bytes-$id")
        for (id in listOf(r2, i2)) env.writeCopy("p2", id, "bytes-$id")
        env.writeFile("p1/orphan.jpg", "orphan")
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val coordinator = env.coordinator(scope, Dispatchers.IO, Dispatchers.IO.limitedParallelism(2))
        try {
            // Project list unavailable: do nothing at all.
            env.store.getAllError = IllegalStateException("simulated database unavailable")
            coordinator.recoverOnStartup()
            assertEquals(setOf(r, i1, r2, i2), env.store.snapshot().map { it.id }.toSet())
            assertTrue(env.copies.fileFor("p1", i1).exists())
            assertTrue(env.copies.fileFor("p2", i2).exists())
            env.store.getAllError = null

            // p1 rows cannot be read: its IMPORTING row/file and orphans must survive. p2 is healthy
            // and its stale IMPORTING row can be cleaned; global orphan reconciliation is skipped
            // because p1's survivors are unknown.
            env.store.getPhotosErrors["p1"] = IllegalStateException("simulated read failure")
            coordinator.recoverOnStartup()
            assertEquals(setOf(r, i1, r2), env.store.snapshot().map { it.id }.toSet())
            assertTrue(env.copies.fileFor("p1", r).exists())
            assertTrue(env.copies.fileFor("p1", i1).exists())
            assertTrue(File(env.root, "p1/orphan.jpg").exists())
            assertTrue(env.store.photo(i1)!!.state == PhotoState.IMPORTING)
            assertTrue(env.copies.fileFor("p2", r2).exists())
            assertFalse(env.copies.fileFor("p2", i2).exists())
            assertEquals(setOf("$r2.jpg"), env.projectFiles("p2"))

            env.store.getPhotosErrors.clear()
            coordinator.recoverOnStartup()
            assertEquals(setOf(r, r2), env.store.snapshot().map { it.id }.toSet())
            assertEquals(setOf("$r.jpg"), env.projectFiles("p1"))
            assertEquals(setOf("$r2.jpg"), env.projectFiles("p2"))
            assertTrue(env.copies.fileFor("p1", r).exists())
        } finally {
            scope.cancel()
        }
    }

    private fun assertInvariant(result: ImportBatchResult) {
        assertEquals(
            "received = accepted + duplicate + overQuota",
            result.receivedCount,
            result.acceptedCount + result.duplicateCount + result.overQuotaCount,
        )
        assertEquals(
            "accepted = ready + failed + cancelled",
            result.acceptedCount,
            result.readyCount + result.failedCount + result.cancelledCount,
        )
        assertFalse(result.busyRejected)
        assertEquals(result.failedCount, result.failures.size)
    }

    private fun record(
        id: String,
        projectId: String = "p1",
        orderIndex: Int = 0,
        state: PhotoState = PhotoState.READY,
        width: Int? = if (state == PhotoState.READY) 10 else null,
        height: Int? = if (state == PhotoState.READY) 10 else null,
        sourceUriHash: String? = null,
        failure: PhotoFailureReason? = null,
    ) = PhotoRecord(
        id = id,
        projectId = projectId,
        orderIndex = orderIndex,
        state = state,
        width = width,
        height = height,
        sourceMime = "image/jpeg",
        sourceUriHash = sourceUriHash,
        failureReason = failure,
        createdAtMillis = 1L,
        updatedAtMillis = 1L,
    )

    private class Env(
        private val temp: TemporaryFolder,
        val now: Long = 1_000L,
        val batchLimit: Int = 100,
    ) {
        val store = FakeImportStore()
        val root: File = File(temp.root, "working").apply { mkdirs() }
        val copies = TestWorkingCopyStore(root)
        val ids = ArrayDeque<String>()
        var nextGeneratedId = 1
        var mime: (String) -> String? = { "image/jpeg" }
        var inspect: (File) -> PixelSize? = { null }

        fun coordinator(
            scope: CoroutineScope,
            registrationDispatcher: CoroutineDispatcher,
            processingDispatcher: CoroutineDispatcher,
            processor: PhotoWorkCopyWriter = defaultProcessor(),
        ): DefaultImportCoordinator = DefaultImportCoordinator(
            store = store,
            workingCopies = copies,
            appScope = scope,
            workingRoot = root,
            processor = processor,
            mimeResolver = SourceMimeResolver { uri -> mime(uri) },
            inspector = WorkingCopyInspector { file -> inspect(file) },
            batchLimitProvider = { batchLimit },
            uriHasher = ::sha256Hex,
            idGenerator = {
                if (ids.isEmpty()) "photo-${nextGeneratedId++}" else ids.removeFirst()
            },
            clock = { now },
            registrationDispatcher = registrationDispatcher,
            processingDispatcher = processingDispatcher,
        )

        private fun defaultProcessor() = PhotoWorkCopyWriter { target, uri, _ ->
            target.parentFile?.mkdirs()
            target.writeText(uri)
            PixelSize(640, 480)
        }

        fun writeCopy(projectId: String, photoId: String, text: String): File =
            copies.fileFor(projectId, photoId).apply {
                parentFile?.mkdirs()
                writeText(text)
            }

        fun writeFile(relativePath: String, text: String): File =
            File(root, relativePath).apply {
                parentFile?.mkdirs()
                writeText(text)
            }

        fun projectFiles(projectId: String): Set<String> {
            val dir = File(root, projectId)
            return dir.walkTopDown()
                .filter { it.isFile }
                .map { it.relativeTo(dir).invariantSeparatorsPath }
                .toSet()
        }
    }

    private class TestWorkingCopyStore(private val root: File) : WorkingCopyStore {
        @Volatile
        var throwOnDelete: String? = null

        // Coordinator tests deliberately use short readable ids; real WorkingCopyPaths validates
        // UUID-shaped ids, so the fake mirrors the same project/photo layout without that guard.
        override fun projectDir(projectId: String): File = File(root, projectId)

        override fun fileFor(projectId: String, photoId: String): File =
            File(projectDir(projectId), "$photoId.jpg")

        override suspend fun deletePhoto(projectId: String, photoId: String) {
            val file = fileFor(projectId, photoId)
            if (throwOnDelete == photoId) throw IOException("simulated file cleanup failure")
            if (file.exists() && !file.delete()) throw IOException("could not delete $file")
        }

        override suspend fun deleteProject(projectId: String) {
            projectDir(projectId).deleteRecursively()
        }
    }

    private class FakeImportStore : ImportStore {
        private val projects = LinkedHashMap<String, ProjectRecord>()
        private val photos = LinkedHashMap<String, PhotoRecord>()
        private val insertCalls = AtomicInteger(0)
        private val lock = Any()

        private inline fun <T> locked(block: () -> T): T = synchronized(lock) { block() }

        @Volatile var getAllError: RuntimeException? = null
        val getPhotosErrors = HashMap<String, RuntimeException>()
        @Volatile var insertErrorAtCall: Int? = null
        val markReadyReturnFalseFor = HashSet<String>()
        val markReadyThrowFor = HashSet<String>()
        val deleteRowThrowFor = HashSet<String>()
        @Volatile var deleteImportingError: RuntimeException? = null
        @Volatile var retryError: RuntimeException? = null
        val removeRequests = Collections.synchronizedList(ArrayList<List<String>>())

        fun addProject(id: String) = locked {
            projects[id] = newProjectRecord(id, ProjectMode.MOSAIC, 1L)
        }

        fun addPhoto(photo: PhotoRecord) = locked {
            photos[photo.id] = photo
        }

        fun photo(id: String): PhotoRecord? = locked { photos[id] }

        fun snapshot(): List<PhotoRecord> = locked { photos.values.toList() }

        override suspend fun getAllProjects(): List<ProjectRecord> = locked {
            getAllError?.let { throw it }
            projects.values.toList()
        }

        override suspend fun getProject(projectId: String): ProjectRecord? = locked { projects[projectId] }

        override suspend fun getPhotos(projectId: String): List<PhotoRecord> = locked {
            getPhotosErrors[projectId]?.let { throw it }
            photos.values.filter { it.projectId == projectId }
                .sortedWith(compareBy<PhotoRecord> { it.orderIndex }.thenBy { it.id })
        }

        override suspend fun insertImportingPhoto(photo: PhotoRecord) {
            locked {
                val call = insertCalls.incrementAndGet()
                if (insertErrorAtCall == call) throw IllegalStateException("simulated row insert failure")
                check(photos.put(photo.id, photo) == null) { "duplicate photo id ${photo.id}" }
            }
        }

        override suspend fun markPhotoReady(
            projectId: String,
            photoId: String,
            width: Int,
            height: Int,
            updatedAtMillis: Long,
        ): Boolean = locked {
            if (photoId in markReadyThrowFor) throw IllegalStateException("simulated markReady failure")
            val current = photos[photoId] ?: return@locked false
            if (current.projectId != projectId || current.state != PhotoState.IMPORTING) return@locked false
            if (photoId in markReadyReturnFalseFor) return@locked false
            photos[photoId] = current.copy(
                state = PhotoState.READY,
                width = width,
                height = height,
                failureReason = null,
                updatedAtMillis = updatedAtMillis,
            )
            true
        }

        override suspend fun deletePhotoRow(projectId: String, photoId: String): Boolean = locked {
            if (photoId in deleteRowThrowFor) throw IllegalStateException("simulated row delete failure")
            val current = photos[photoId]
            if (current == null || current.projectId != projectId) return@locked false
            photos.remove(photoId)
            true
        }

        override suspend fun deleteImportingPhotos(projectId: String, photoIds: Set<String>): List<String> = locked {
            deleteImportingError?.let { throw it }
            val removed = ArrayList<String>()
            for (id in photoIds) {
                val current = photos[id] ?: continue
                if (current.projectId == projectId && current.state == PhotoState.IMPORTING) {
                    photos.remove(id)
                    removed += id
                }
            }
            removed
        }

        override suspend fun removePhotos(projectId: String, photoIds: List<String>): List<PhotoRecord> = locked {
            removeRequests += photoIds
            val removed = ArrayList<PhotoRecord>()
            for (id in photoIds) {
                val current = photos[id] ?: continue
                if (current.projectId == projectId) {
                    photos.remove(id)
                    removed += current
                }
            }
            removed
        }

        override suspend fun clearPhotos(projectId: String): List<PhotoRecord> = locked {
            val removed = photos.values.filter { it.projectId == projectId }
            for (row in removed) photos.remove(row.id)
            removed
        }

        override suspend fun retryMarkPhotoReady(
            projectId: String,
            photoId: String,
            width: Int,
            height: Int,
            updatedAtMillis: Long,
        ): Boolean = locked {
            retryError?.let { throw it }
            val current = photos[photoId] ?: return@locked false
            if (current.projectId != projectId || current.state != PhotoState.UNAVAILABLE) return@locked false
            photos[photoId] = current.copy(
                state = PhotoState.READY,
                width = width,
                height = height,
                failureReason = null,
                updatedAtMillis = updatedAtMillis,
            )
            true
        }
    }
}
