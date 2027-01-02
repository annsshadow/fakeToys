@file:OptIn(ExperimentalCoroutinesApi::class)

package com.faketoys.photomosaic.export

import android.graphics.Bitmap
import com.faketoys.photomosaic.contract.DeviceProfile
import com.faketoys.photomosaic.contract.DeviceProfileProvider
import com.faketoys.photomosaic.contract.ExportErrorCode
import com.faketoys.photomosaic.contract.ExportRequest
import com.faketoys.photomosaic.contract.ExportStage
import com.faketoys.photomosaic.contract.ExportState
import com.faketoys.photomosaic.contract.ExportTarget
import com.faketoys.photomosaic.contract.ExportTier
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WallSpacing
import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.engine.PhotoRef
import com.faketoys.photomosaic.engine.RenderPlanBuilder
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.io.ByteArrayOutputStream
import java.util.UUID
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.withContext
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Behavioural specs for the export state machine using pure-JVM fakes: tier downgrade after OOM, progress,
 * failure classification, cancellation cleanup, journal phases and crash recovery.
 */
class DefaultExportCoordinatorTest {
    @get:Rule
    val temp = TemporaryFolder()

    // -------------------------------------------------------------------------------------------- fixtures

    private val startedAt = 1_700_000_000_000L
    private val projectId = "p1"

    private inner class Fixture(
        dispatcher: CoroutineDispatcher,
        profile: DeviceProfile = DeviceProfile(memoryClassMiB = 512, maxHeapMiB = 512, isLowRam = false),
        supportsGallery: Boolean = true,
    ) {
        val root: File = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), supportsGallery).also { it.now = startedAt }
        val projects = FakeProjects()
        val copies = FakeCopies()
        val photos = mutableListOf<PhotoRecord>()
        val profileProvider: DeviceProfileProvider = providerOf(profile)
        val scope = CoroutineScope(SupervisorJob() + dispatcher)
        val coordinator: DefaultExportCoordinator
        val plan: RenderPlan
        val photoIds: List<String>

        init {
            val refs = (1..3).map { PhotoRef("ph$it", 1000, 800) }
            photoIds = refs.map { it.id }
            for ((index, ref) in refs.withIndex()) {
                val file = File(root, "working/ph${index + 1}.jpg")
                file.parentFile.mkdirs()
                file.writeBytes(ByteArray(64) { index.toByte() })
                copies.files[ref.id] = file
                photos += PhotoRecord(
                    id = ref.id,
                    projectId = projectId,
                    orderIndex = index,
                    state = PhotoState.READY,
                    width = ref.width,
                    height = ref.height,
                    sourceMime = "image/jpeg",
                    sourceUriHash = null,
                    failureReason = null,
                    createdAtMillis = 1L,
                    updatedAtMillis = 1L,
                )
            }
            projects.photos += photos
            plan = RenderPlanBuilder.wall(projectId, FrameRatio.SQUARE, WallSpacing.STANDARD, BackgroundPreset.PAPER_WHITE, refs, null)
            coordinator = DefaultExportCoordinator(projects, copies, profileProvider, scope, env)
            // Record every accepted transition synchronously (StateFlow itself conflates rapid progress values).
            coordinator.stateObserver = { state -> env.stateHistory += state }
            env.stateHistory.clear()
            env.stateHistory += coordinator.state.value
        }

        fun request(tier: ExportTier = ExportTier.HIGH, plan: RenderPlan = this.plan): ExportRequest =
            ExportRequest(projectId, plan, tier)

        fun workDir(): File = env.workDir
        fun journal(): ExportJournal? = ExportJournals.readLatest(env.workDir)
        fun journals(): List<ExportJournalEntry> = ExportJournals.scan(env.workDir)
        fun tempNames(): List<String> = env.workDir.listFiles()?.map { it.name }?.sorted() ?: emptyList()
        fun close() {
            scope.cancel()
        }
    }

    private fun exportStageHistory(env: FakeEnv): List<ExportState.Running> = env.stateHistory.filterIsInstance<ExportState.Running>()

    private fun providerOf(profile: DeviceProfile): DeviceProfileProvider = object : DeviceProfileProvider {
        override fun current(): DeviceProfile = profile
    }

    // -------------------------------------------------------------------------------------------- happy paths

    @Test
    fun galleryExport_publishesJpegAndReportsProgressPhasesAndSuccess() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val publisher = FakePublisher()
            val renderer = FakeRenderer()
            f.env.rendererFor = { renderer }
            f.env.publisherFor = { publisher }
            val observedJournalDuringRender = mutableListOf<ExportJournal?>()
            renderer.action = { params, materials, onProgress ->
                observedJournalDuringRender += f.journal()
                assertEquals(3, materials.size)
                assertEquals(4, params.plan.ops.size) // background + 3 photos
                var done = 0
                for (op in params.plan.ops) {
                    if (op.photoId != null) {
                        done++
                        onProgress(done)
                    }
                }
            }
            publisher.behavior = { jpg, name, onPendingUri, onCommit, _ ->
                f.env.now += 2500
                val bytes = jpg.readBytes()
                onPendingUri("content://media/external/images/media/42")
                assertTrue("commit must succeed", onCommit())
                publisher.capturedBytes = bytes
                publisher.capturedName = name
                assertEquals("SAVING", f.journal()?.phase)
                assertEquals("content://media/external/images/media/42", f.journal()?.pendingUri)
                Publication("content://media/external/images/media/42", name, GALLERY_RELATIVE_PATH)
            }

            val accepted = f.coordinator.startExport(f.request(), ExportTarget.Gallery)
            assertTrue(accepted)
            advanceUntilIdle()

            val state = f.coordinator.state.value
            assertTrue("expected Succeeded but was $state", state is ExportState.Succeeded)
            val result = (state as ExportState.Succeeded).result
            assertEquals(projectId, result.projectId)
            assertEquals("content://media/external/images/media/42", result.outputUri)
            assertTrue(result.displayName.matches(Regex("PhotoMosaic_\\d{8}_\\d{6}_\\d{3}\\.jpg")))
            assertEquals(result.displayName, publisher.capturedName)
            assertEquals("Pictures/PhotoMosaic", result.relativeLocation)
            assertEquals(4096, result.width)
            assertEquals(4096, result.height)
            assertEquals(ExportTier.HIGH, result.tier)
            assertEquals(ExportTier.HIGH, result.requestedTier)
            assertFalse(result.autoDowngraded)
            assertEquals("JPEG", result.format.name)
            assertEquals("image/jpeg", result.format.mimeType)
            assertEquals(publisher.capturedBytes!!.size.toLong(), result.byteCount)
            assertEquals(2500L, result.elapsedMillis)

            // progress: RENDERING 1..3 then ENCODING, SAVING (total stays 3), then Succeeded
            val running = exportStageHistory(f.env)
            assertTrue(running.all { it.totalCells == 3 && it.projectId == projectId && it.requestedTier == ExportTier.HIGH })
            assertTrue(running.none { it.isRetryAfterOom })
            val rendering = running.filter { it.stage == ExportStage.RENDERING }
            assertEquals(listOf(0, 1, 2, 3), rendering.map { it.completedCells })
            assertEquals(ExportStage.ENCODING, running.first { it.stage == ExportStage.ENCODING }.stage)
            assertEquals(3, running.first { it.stage == ExportStage.ENCODING }.completedCells)
            assertEquals(3, running.first { it.stage == ExportStage.SAVING }.completedCells)
            assertEquals(ExportStage.SAVING, f.env.stateHistory[f.env.stateHistory.size - 2].let { (it as ExportState.Running).stage })

            // journal lifecycle
            val journalDuringRender = observedJournalDuringRender.single()
            assertNotNull(journalDuringRender)
            assertEquals("RENDER", journalDuringRender?.phase)
            assertEquals(projectId, journalDuringRender?.projectId)
            assertNull(journalDuringRender?.pendingUri)
            assertEquals(result.displayName, journalDuringRender?.displayName)
            assertEquals(startedAt, journalDuringRender?.startedAtMillis)
            assertNull("journal removed after success", f.journal())

            // temp files cleaned; output recycled before publishing; renderer released
            assertEquals(emptyList<String>(), f.tempNames())
            assertEquals(1, f.env.outputs.size)
            assertTrue(f.env.outputs.single().recycled >= 1)
            assertEquals(1, renderer.released)
            assertEquals(1, publisher.publishCalls)
            assertEquals(0, publisher.cleanupCalls)
            assertEquals(ExportOutputKind.FAKE, f.env.outputs.single().kind)
        } finally {
            f.close()
        }
    }

    @Test
    fun documentTarget_usesSafePublishingPathAndReportsDocumentUri() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val publisher = FakePublisher().apply {
                relativeLocation = null
                resolvedName = "my-collage.jpg"
                pendingUri = "content://documents/document/abc"
            }
            f.env.publisherFor = { publisher }
            var seenTarget: ExportTarget? = null
            val accepted = f.coordinator.startExport(
                f.request(ExportTier.BALANCED),
                ExportTarget.Document("content://documents/document/abc"),
            )
            assertTrue(accepted)
            advanceUntilIdle()
            seenTarget = f.env.publisherTargets.single()
            assertEquals(ExportTarget.Document("content://documents/document/abc"), seenTarget)
            val state = f.coordinator.state.value as ExportState.Succeeded
            assertEquals("content://documents/document/abc", state.result.outputUri)
            assertEquals("my-collage.jpg", state.result.displayName)
            assertNull(state.result.relativeLocation)
            assertEquals(ExportTier.BALANCED, state.result.tier)
            assertEquals(ExportTier.BALANCED, state.result.requestedTier)
            assertEquals(3072, state.result.width)
            assertEquals(3072, state.result.height)
            assertFalse(state.result.autoDowngraded)
        } finally {
            f.close()
        }
    }

    @Test
    fun nonSquareFrame_usesTierPolicyDimensions() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val refs = (1..3).map { PhotoRef("ph$it", 1000, 800) }
            val plan = RenderPlanBuilder.wall(projectId, FrameRatio.PORTRAIT_4_5, WallSpacing.STANDARD, BackgroundPreset.PAPER_WHITE, refs, null)
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH, plan), ExportTarget.Gallery))
            advanceUntilIdle()
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(3277, result.width)
            assertEquals(4096, result.height)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- request validation

    @Test
    fun invalidRequests_areRejectedOrFailWithoutTouchingMaterials() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            // projectId mismatch: plan belongs to another project -> false, still Idle
            assertFalse(f.coordinator.startExport(f.request(plan = f.plan.copy(projectId = "other")), ExportTarget.Gallery))
            assertEquals(ExportState.Idle, f.coordinator.state.value)

            // ops references a photo outside usedPhotoIds -> INVALID_REQUEST before any output is created
            val badOps = f.plan.copy(ops = f.plan.ops.map { op -> op.copy(photoId = op.photoId?.let { "intruder" }) })
            assertTrue(f.coordinator.startExport(f.request(plan = badOps), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.INVALID_REQUEST, failed.failure.code)
            assertEquals(projectId, failed.projectId)
            assertFalse(failed.failure.detail.orEmpty().contains("content://"))
            assertTrue(f.env.outputs.isEmpty())
            assertTrue(f.env.publishers.isEmpty())

            // missing crop on a photo op -> INVALID_REQUEST
            f.coordinator.acknowledgeTerminal()
            val noCrop = f.plan.copy(ops = f.plan.ops.map { op -> if (op.photoId != null) op.copy(srcCrop = null) else op })
            assertTrue(f.coordinator.startExport(f.request(plan = noCrop), ExportTarget.Gallery))
            advanceUntilIdle()
            assertEquals(ExportErrorCode.INVALID_REQUEST, (f.coordinator.state.value as ExportState.Failed).failure.code)
            assertTrue(f.env.outputs.isEmpty())
            assertTrue(projectsUnmarked(f))
        } finally {
            f.close()
        }
    }

    private fun projectsUnmarked(f: Fixture): Boolean = f.projects.marked.isEmpty()

    @Test
    fun galleryOnApiBelow29_failsWithInvalidRequestWithoutStartingWork() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), supportsGallery = false)
        try {
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.INVALID_REQUEST, failed.failure.code)
            assertEquals(projectId, failed.projectId)
            assertTrue(f.env.outputs.isEmpty())
            assertTrue(f.env.renderers.isEmpty())
            assertTrue(f.env.publishers.isEmpty())
            // A Document target still works on such a device.
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Document("content://documents/document/abc")))
            advanceUntilIdle()
            assertTrue(f.coordinator.state.value is ExportState.Succeeded)
        } finally {
            f.close()
        }
    }

    @Test
    fun startWhileRunning_returnsFalseAndKeepsOriginalJob() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val gate = CompletableDeferred<Unit>()
            val renderer = FakeRenderer().apply {
                action = { _, _, onProgress ->
                    onProgress(1)
                    gate.await()
                    onProgress(3)
                }
            }
            f.env.rendererFor = { renderer }
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            val running = f.coordinator.state.value as ExportState.Running
            assertEquals(ExportStage.RENDERING, running.stage)
            assertEquals(1, running.completedCells)

            assertFalse(f.coordinator.startExport(f.request(ExportTier.MEMORY_SAVER), ExportTarget.Gallery))
            assertEquals(running, f.coordinator.state.value)
            assertEquals(1, f.env.outputs.size)

            gate.complete(Unit)
            advanceUntilIdle()
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(ExportTier.HIGH, result.tier)
            assertEquals(1, f.env.publishers.single().publishCalls)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- preflight

    @Test
    fun preflight_missingWorkingCopyMarksPhotoUnavailableAndFailsWithAffectedIds() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val missingFile = f.copies.files.getValue("ph2")
            assertTrue(missingFile.delete())
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.MATERIAL_UNAVAILABLE, failed.failure.code)
            assertEquals(listOf("ph2"), failed.failure.affectedPhotoIds)
            assertEquals(listOf(Triple(projectId, "ph2", PhotoFailureReason.INTERNAL_COPY_MISSING)), f.projects.marked)
            assertTrue(f.env.outputs.isEmpty())
            assertTrue(f.env.renderers.isEmpty())
            assertTrue(f.env.publishers.isEmpty())
            assertFalse("no journal is written before preflight passes", File(f.workDir(), "active.json").exists())
            assertTrue(f.tempNames().isEmpty())
        } finally {
            f.close()
        }
    }

    @Test
    fun preflight_unavailableOrNonReadyRecords_failWithoutMarkingThemAgain() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.projects.photos.replaceAll { record ->
                when (record.id) {
                    "ph1" -> record.copy(state = PhotoState.UNAVAILABLE, failureReason = PhotoFailureReason.DECODE_FAILED)
                    "ph3" -> record.copy(state = PhotoState.IMPORTING)
                    else -> record
                }
            }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.MATERIAL_UNAVAILABLE, failed.failure.code)
            assertEquals(listOf("ph1", "ph3"), failed.failure.affectedPhotoIds)
            assertTrue(f.projects.marked.isEmpty())
            assertTrue(f.env.outputs.isEmpty())
        } finally {
            f.close()
        }
    }

    @Test
    fun preflight_zeroByteWorkingCopyCountsAsMissing() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.copies.files.getValue("ph1").writeBytes(ByteArray(0))
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.MATERIAL_UNAVAILABLE, failed.failure.code)
            assertEquals(listOf("ph1"), failed.failure.affectedPhotoIds)
            assertEquals(listOf("ph1"), f.projects.marked.map { it.second })
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- OOM downgrade

    @Test
    fun oomOnFirstTier_restartsFromNextTierWithFreshOutputAndKeepsJournal() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val renderers = mutableListOf<FakeRenderer>()
            val journalsDuringRender = mutableListOf<ExportJournal?>()
            val firstOutput = FakeOutput(4096, 4096)
            val secondOutput = FakeOutput(3072, 3072)
            f.env.outputFactory = { w, _ -> if (w == 4096) firstOutput else secondOutput }
            f.env.rendererFor = { params ->
                FakeRenderer().also { renderer ->
                    renderers += renderer
                    renderer.action = { _, _, onProgress ->
                        journalsDuringRender += f.journal()
                        if (params.tier == ExportTier.HIGH) {
                            onProgress(2)
                            throw OutOfMemoryError("bitmap too large")
                        } else {
                            for (i in 1..3) onProgress(i)
                        }
                    }
                }
            }
            val publisher = FakePublisher()
            f.env.publisherFor = { publisher }

            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()

            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(ExportTier.BALANCED, result.tier)
            assertEquals(ExportTier.HIGH, result.requestedTier)
            assertTrue(result.autoDowngraded)
            assertEquals(3072, result.width)
            assertEquals(3072, result.height)
            assertEquals("Pictures/PhotoMosaic", result.relativeLocation)

            // both tiers were attempted with the same tempBase and name; second attempt is flagged as retry
            assertEquals(2, f.env.outputs.size)
            assertTrue(firstOutput.recycled >= 1)
            assertTrue(secondOutput.recycled >= 1)
            assertEquals(2, renderers.size)
            assertEquals(1, renderers[0].released)
            assertEquals(1, renderers[1].released)
            assertEquals(1, publisher.publishCalls)

            val running = exportStageHistory(f.env)
            val firstAttempt = running.filter { it.activeTier == ExportTier.HIGH }
            val secondAttempt = running.filter { it.activeTier == ExportTier.BALANCED }
            assertTrue(firstAttempt.none { it.isRetryAfterOom })
            assertTrue(secondAttempt.isNotEmpty() && secondAttempt.all { it.isRetryAfterOom })
            assertEquals(listOf(0, 2), firstAttempt.filter { it.stage == ExportStage.RENDERING }.map { it.completedCells })
            assertEquals(listOf(0, 1, 2, 3), secondAttempt.filter { it.stage == ExportStage.RENDERING }.map { it.completedCells })
            assertEquals(ExportStage.PREPARING, secondAttempt.first().stage)
            assertEquals(0, secondAttempt.first().completedCells)
            assertEquals(3, secondAttempt.first().totalCells)

            // both attempts render under a RENDER-phase journal naming the same tempBase/displayName, no pendingUri
            assertEquals(2, journalsDuringRender.size)
            val journalA = journalsDuringRender[0]!!
            val journalB = journalsDuringRender[1]!!
            assertEquals("RENDER", journalA.phase)
            assertEquals("RENDER", journalB.phase)
            assertEquals(journalA.tempBase, journalB.tempBase)
            assertEquals(journalA.displayName, journalB.displayName)
            assertEquals("run1", journalA.tempBase)
            assertNull(journalA.pendingUri)
            assertNull(journalB.pendingUri)
            assertEquals(projectId, journalB.projectId)

            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun oomOnEveryTier_failsWithOutOfMemoryAndRemovesJournalAndTempFiles() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val outputs = mutableListOf<FakeOutput>()
            f.env.outputFactory = { w, h -> FakeOutput(w, h).also { outputs += it } }
            f.env.rendererFor = {
                FakeRenderer().apply {
                    action = { _, _, onProgress ->
                        onProgress(1)
                        throw OutOfMemoryError("never enough memory")
                    }
                }
            }
            val publisher = FakePublisher()
            f.env.publisherFor = { publisher }

            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.OUT_OF_MEMORY, failed.failure.code)
            assertEquals(projectId, failed.projectId)
            assertEquals(3, f.env.outputs.size) // HIGH, BALANCED, MEMORY_SAVER
            assertTrue(outputs.all { it.recycled >= 1 })
            assertEquals(0, publisher.publishCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
            assertTrue(exportStageHistory(f.env).any { it.activeTier == ExportTier.MEMORY_SAVER && it.isRetryAfterOom })
        } finally {
            f.close()
        }
    }

    @Test
    fun oomDuringEncode_discardsPartialFileAndRetriesWithFreshOutput() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            var calls = 0
            f.env.outputFactory = { w, h ->
                FakeOutput(w, h).also { output ->
                    calls++
                    if (calls == 1) {
                        output.encodeAction = { out ->
                            out.write("partial".toByteArray())
                            out.flush()
                            throw OutOfMemoryError("encoder out of memory")
                        }
                    }
                }
            }
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(ExportTier.HIGH), ExportTarget.Gallery))
            advanceUntilIdle()
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(ExportTier.BALANCED, result.tier)
            assertTrue(result.autoDowngraded)
            assertEquals(2, f.env.outputs.size)
            assertTrue(f.env.outputs[0].recycled >= 1)
            val bytes = f.env.publishers.single().capturedBytes!!
            assertEquals("FAKE-JPEG-3072x3072", String(bytes))
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun oomOnLowEndDeviceWithoutLowerTier_failsDirectly() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler), profile = DeviceProfile(memoryClassMiB = 128, maxHeapMiB = 128, isLowRam = true))
        try {
            f.env.rendererFor = { FakeRenderer().apply { action = { _, _, _ -> throw OutOfMemoryError("oom") } } }
            assertTrue(f.coordinator.startExport(f.request(ExportTier.MEMORY_SAVER), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.OUT_OF_MEMORY, failed.failure.code)
            assertEquals(1, f.env.outputs.size)
            assertEquals(2048, f.env.outputs.single().width)
            assertEquals(2048, f.env.outputs.single().height)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- failure mapping

    @Test
    fun renderFailureWithUnexpectedThrowable_mapsToEncodeFailedAndCleansUp() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.env.rendererFor = {
                FakeRenderer().apply { action = { _, _, _ -> throw IllegalStateException("skia exploded at /secret/path") } }
            }
            val publisher = FakePublisher()
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(ExportTier.BALANCED), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.ENCODE_FAILED, failed.failure.code)
            assertFalse(failed.failure.detail.orEmpty().contains("secret"))
            assertEquals(0, publisher.publishCalls)
            assertTrue(f.env.outputs.single().recycled >= 1)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun encodeReturningFalse_failsWithEncodeFailedWithoutRetryOrPublish() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.env.outputFactory = { w, h -> FakeOutput(w, h).apply { encodeAction = { false } } }
            val publisher = FakePublisher()
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.ENCODE_FAILED, failed.failure.code)
            assertEquals("encode_false", failed.failure.detail)
            assertEquals(1, f.env.outputs.size)
            assertEquals(0, publisher.publishCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun encodeIoFailureWithEnospc_mapsToStorageFull() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.env.outputFactory = { w, h ->
                FakeOutput(w, h).apply {
                    encodeAction = { throw IOException("write failed: ENOSPC (No space left on device)") }
                }
            }
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.STORAGE_FULL, failed.failure.code)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun encodeIoFailureWithoutEnospc_mapsToEncodeFailedWithEncodeIo() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.env.outputFactory = { w, h ->
                FakeOutput(w, h).apply { encodeAction = { throw IOException("EACCES") } }
            }
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.ENCODE_FAILED, failed.failure.code)
            assertEquals("encode_io", failed.failure.detail)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun saveFailureBeforePending_cleansTempFilesAndJournal() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val publisher = FakePublisher().apply { failBeforePending = ExportFailureException(ExportErrorCode.SAVE_FAILED, "insert_denied") }
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.SAVE_FAILED, failed.failure.code)
            assertEquals("insert_denied", failed.failure.detail)
            assertEquals(1, publisher.cleanupCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun saveFailureAfterPending_cleansPendingRowAndDoesNotRetryLowerTier() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val publisher = FakePublisher().apply {
                failAfterPending = ExportFailureException(ExportErrorCode.SAVE_FAILED, "copy_failed")
            }
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.SAVE_FAILED, failed.failure.code)
            assertTrue(publisher.pendingReported)
            assertEquals(1, publisher.cleanupCalls)
            assertEquals(1, f.env.outputs.size)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun saveFailureWithUnexpectedRuntimeException_mapsToSaveFailed() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.env.publisherFor = { FakePublisher().apply { failBeforePending = SecurityException("no permission for content://x/y") } }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Document("content://documents/document/abc")))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.SAVE_FAILED, failed.failure.code)
            assertFalse(failed.failure.detail.orEmpty().contains("content://"))
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun internalCancellationBeforePublication_isReportedAsFailedNotCancelled() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.env.publisherFor = {
                FakePublisher().apply { failAfterPending = kotlinx.coroutines.CancellationException("publish_cancelled") }
            }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            advanceUntilIdle()
            val failed = f.coordinator.state.value as ExportState.Failed
            assertEquals(ExportErrorCode.ENCODE_FAILED, failed.failure.code)
            assertEquals("export_aborted", failed.failure.detail)
            assertFalse(f.env.stateHistory.any { it is ExportState.Cancelled })
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- cancellation

    @Test
    fun cancelDuringRender_emitsCancelledOnceAndCleansEverything() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val renderer = FakeRenderer().apply {
                action = { _, _, onProgress ->
                    onProgress(1)
                    awaitCancellation()
                }
            }
            val publisher = FakePublisher()
            f.env.rendererFor = { renderer }
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            val running = f.coordinator.state.value as ExportState.Running
            assertEquals(ExportStage.RENDERING, running.stage)
            assertEquals(1, running.completedCells)
            assertNotNull(f.journal())

            val countBefore = f.env.stateHistory.size
            f.coordinator.cancelExport()
            advanceUntilIdle()
            assertEquals(ExportState.Cancelled(projectId), f.coordinator.state.value)
            assertEquals(1, f.env.stateHistory.drop(countBefore).count { it is ExportState.Cancelled })
            assertEquals(1, renderer.released)
            assertTrue(f.env.outputs.single().recycled >= 1)
            assertEquals(0, publisher.publishCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
            // cancel without a running export is a no-op
            f.coordinator.cancelExport()
            assertEquals(ExportState.Cancelled(projectId), f.coordinator.state.value)
        } finally {
            f.close()
        }
    }

    @Test
    fun cancelDuringSave_removesPendingDestinationAndPartialJpeg() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val publisher = FakePublisher().apply {
                behavior = { _, _, onPendingUri, _, _ ->
                    onPendingUri("content://media/external/images/media/77")
                    awaitCancellation()
                }
            }
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            val running = f.coordinator.state.value as ExportState.Running
            assertEquals(ExportStage.SAVING, running.stage)
            assertEquals(3, running.completedCells)
            assertEquals("content://media/external/images/media/77", f.journal()?.pendingUri)

            f.coordinator.cancelExport()
            advanceUntilIdle()
            assertEquals(ExportState.Cancelled(projectId), f.coordinator.state.value)
            assertEquals(1, publisher.cleanupCalls)
            assertEquals(1, publisher.releaseCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun cancelledStateIsNotOverwrittenByLateCleanupAndNextExportCanStart() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val renderer = FakeRenderer().apply {
                action = { _, _, onProgress ->
                    onProgress(1)
                    awaitCancellation()
                }
            }
            f.env.rendererFor = { renderer }
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            f.coordinator.cancelExport()
            advanceUntilIdle()
            assertEquals(ExportState.Cancelled(projectId), f.coordinator.state.value)

            // acknowledge -> Idle, then a new export runs normally
            f.coordinator.acknowledgeTerminal()
            assertEquals(ExportState.Idle, f.coordinator.state.value)
            val okRenderer = FakeRenderer()
            f.env.rendererFor = { okRenderer }
            assertTrue(f.coordinator.startExport(f.request(ExportTier.BALANCED), ExportTarget.Gallery))
            advanceUntilIdle()
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(ExportTier.BALANCED, result.tier)
            assertEquals(1, renderer.released)
            assertEquals(1, okRenderer.released)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- acknowledge

    @Test
    fun acknowledgeTerminal_onlyMovesTerminalStatesToIdle() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            f.coordinator.acknowledgeTerminal()
            assertEquals(ExportState.Idle, f.coordinator.state.value)

            val gate = CompletableDeferred<Unit>()
            f.env.rendererFor = { FakeRenderer().apply { action = { _, _, _ -> gate.await() } } }
            f.env.publisherFor = { FakePublisher() }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            val running = f.coordinator.state.value as ExportState.Running
            f.coordinator.acknowledgeTerminal()
            assertEquals(running, f.coordinator.state.value)
            gate.complete(Unit)
            advanceUntilIdle()
            assertTrue(f.coordinator.state.value is ExportState.Succeeded)
            f.coordinator.acknowledgeTerminal()
            assertEquals(ExportState.Idle, f.coordinator.state.value)
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- recovery

    @Test
    fun startupRecovery_withoutJournalOrTempDir_staysIdle() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            assertEquals(ExportState.Idle, f.coordinator.state.value)
            assertTrue(f.env.deletedPendingUris.isEmpty())
        } finally {
            f.close()
        }
    }

    @Test
    fun startupRecovery_withRenderJournal_deletesTempAndReportsInterrupted() = runTest {
        val root = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), true).also { it.now = startedAt }
        val dir = env.workDir.apply { mkdirs() }
        ExportJournalFile(dir, ExportJournals.fileNameFor("run-abc")).write(
            ExportJournal(version = 1, runId = "run-abc", projectId = projectId, phase = "RENDER", tempBase = "run-abc", pendingUri = null, displayName = "PhotoMosaic_20231114_221320_000.jpg", startedAtMillis = startedAt),
        )
        File(dir, "run-abc.part").writeBytes(ByteArray(10))
        File(dir, "run-abc.jpg").writeBytes(ByteArray(10))
        File(dir, "nested").mkdirs()
        File(dir, "nested/child.txt").writeText("x")

        val coordinator = DefaultExportCoordinator(FakeProjects(), FakeCopies(), providerOf(DeviceProfile(512, 512, false)), CoroutineScope(SupervisorJob() + UnconfinedTestDispatcher()), env)
        val state = coordinator.state.value
        assertEquals(ExportState.Interrupted(projectId), state)
        assertTrue(env.deletedPendingUris.isEmpty())
        assertFalse(File(dir, ExportJournals.fileNameFor("run-abc")).exists())
        assertEquals(emptyList<String>(), dir.listFiles()?.toList() ?: emptyList<String>())
        // acknowledge clears Interrupted
        coordinator.acknowledgeTerminal()
        assertEquals(ExportState.Idle, coordinator.state.value)
    }

    @Test
    fun startupRecovery_withSavingJournalAndPendingUri_cleansPendingDestinationFirst() = runTest {
        val root = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), true)
        val dir = env.workDir.apply { mkdirs() }
        ExportJournalFile(dir, ExportJournals.fileNameFor("run-save")).write(
            ExportJournal(version = 1, runId = "run-save", projectId = "p9", phase = "SAVING", tempBase = "run-save", pendingUri = "content://media/external/images/media/99", displayName = "PhotoMosaic_x.jpg", startedAtMillis = 5L),
        )
        File(dir, "run-save.jpg").writeBytes(ByteArray(3))
        env.onPendingDeleted = {
            // the journal and temp files must still be present while the pending row is being deleted
            assertTrue(File(dir, ExportJournals.fileNameFor("run-save")).exists())
            assertTrue(File(dir, "run-save.jpg").isFile)
        }
        val coordinator = DefaultExportCoordinator(FakeProjects(), FakeCopies(), providerOf(DeviceProfile(512, 512, false)), CoroutineScope(SupervisorJob() + UnconfinedTestDispatcher()), env)
        assertEquals(ExportState.Interrupted("p9"), coordinator.state.value)
        assertEquals(listOf("content://media/external/images/media/99"), env.deletedPendingUris)
        assertEquals(emptyList<String>(), dir.listFiles()?.toList() ?: emptyList<String>())
    }

    @Test
    fun startupRecovery_withCorruptJournal_neverCrashesAndReportsUnknownProject() = runTest {
        val root = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), true)
        val dir = env.workDir.apply { mkdirs() }
        File(dir, "active.json").writeText("{\"version\":1,\"projectId\":\"p1\",")
        File(dir, "leftover.part").writeBytes(ByteArray(3))
        val coordinator = DefaultExportCoordinator(FakeProjects(), FakeCopies(), providerOf(DeviceProfile(512, 512, false)), CoroutineScope(SupervisorJob() + UnconfinedTestDispatcher()), env)
        assertEquals(ExportState.Interrupted(null), coordinator.state.value)
        assertTrue(env.deletedPendingUris.isEmpty())
        assertEquals(emptyList<String>(), dir.listFiles()?.toList() ?: emptyList<String>())
    }

    @Test
    fun startupRecovery_withTempFilesButNoJournal_deletesThemAndReportsUnknownProject() = runTest {
        val root = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), true)
        val dir = env.workDir.apply { mkdirs() }
        File(dir, "orphan.part").writeBytes(ByteArray(3))
        val coordinator = DefaultExportCoordinator(FakeProjects(), FakeCopies(), providerOf(DeviceProfile(512, 512, false)), CoroutineScope(SupervisorJob() + UnconfinedTestDispatcher()), env)
        assertEquals(ExportState.Interrupted(null), coordinator.state.value)
        assertEquals(emptyList<String>(), dir.listFiles()?.toList() ?: emptyList<String>())
    }

    @Test
    fun startupRecovery_withEmptyTempDir_staysIdle() = runTest {
        val root = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), true)
        env.workDir.mkdirs()
        val coordinator = DefaultExportCoordinator(FakeProjects(), FakeCopies(), providerOf(DeviceProfile(512, 512, false)), CoroutineScope(SupervisorJob() + UnconfinedTestDispatcher()), env)
        assertEquals(ExportState.Idle, coordinator.state.value)
    }

    @Test
    fun startupRecovery_mergesRunJournalsAndLegacyJournal_deletesEveryPendingUriAndReportsLatest() = runTest {
        val root = File(temp.root, UUID.randomUUID().toString()).apply { mkdirs() }
        val env = FakeEnv(File(root, "cache"), true)
        val dir = env.workDir.apply { mkdirs() }
        val safUri = "content://com.android.externalstorage.documents/document/primary%3APictures%2FPhotoMosaic%2Fa.jpg"
        val olderMediaUri = "content://media/external/images/media/101"
        val legacyMediaUri = "content://media/external/images/media/102"
        ExportJournalFile(dir, ExportJournals.fileNameFor("run-older")).write(
            ExportJournal(version = 1, runId = "run-older", projectId = "p-old", phase = "SAVING", tempBase = "run-older", pendingUri = olderMediaUri, displayName = "old.jpg", startedAtMillis = 10L),
        )
        ExportJournalFile(dir, ExportJournals.fileNameFor("run-newer")).write(
            ExportJournal(version = 1, runId = "run-newer", projectId = "p-new", phase = "SAVING", tempBase = "run-newer", pendingUri = safUri, displayName = "new.jpg", startedAtMillis = 30L),
        )
        ExportJournalFile(dir).write(
            ExportJournal(version = 1, runId = null, projectId = "p-legacy", phase = "SAVING", tempBase = "run-legacy", pendingUri = legacyMediaUri, displayName = "legacy.jpg", startedAtMillis = 20L),
        )
        File(dir, "run-older.jpg").writeBytes(ByteArray(2))
        File(dir, "run-newer.jpg").writeBytes(ByteArray(2))
        File(dir, "run-legacy.jpg").writeBytes(ByteArray(2))

        val coordinator = DefaultExportCoordinator(FakeProjects(), FakeCopies(), providerOf(DeviceProfile(512, 512, false)), CoroutineScope(SupervisorJob() + UnconfinedTestDispatcher()), env)
        assertEquals(ExportState.Interrupted("p-new"), coordinator.state.value)
        assertEquals(setOf(olderMediaUri, legacyMediaUri, safUri), env.deletedPendingUris.toSet())
        assertEquals(3, env.deletedPendingUris.size)
        assertEquals(emptyList<String>(), dir.listFiles()?.toList() ?: emptyList<String>())
    }

    @Test
    fun cancelAndImmediatelyRestart_keepsRunScopedJournalsAndTempFilesIsolated() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val ids = ArrayDeque(listOf("run-a", "run-b"))
            f.env.newId = { ids.removeFirst() }
            val uriA = "content://media/external/images/media/101"
            val uriB = "content://media/external/images/media/102"
            val aAtSave = CompletableDeferred<Unit>()
            val releaseLateA = CompletableDeferred<Unit>()
            val aCleanupDone = CompletableDeferred<Unit>()
            val bAtSave = CompletableDeferred<Unit>()
            val releaseB = CompletableDeferred<Unit>()
            val commitResults = mutableListOf<Boolean>()

            val publisherA = object : FakePublisher() {
                override fun cleanupPending() {
                    super.cleanupPending()
                    aCleanupDone.complete(Unit)
                }
            }.apply {
                pendingUri = uriA
                pendingForCleanup = uriA
                behavior = { jpg, name, onPendingUri, onCommit, _ ->
                    onPendingUri(uriA)
                    aAtSave.complete(Unit)
                    // Reproduce the review F-01 race: run A resumes after cancel + run B start.
                    withContext(NonCancellable) {
                        releaseLateA.await()
                        val committed = onCommit()
                        commitResults += committed
                        if (!committed) throw CancellationException("late_commit_rejected")
                    }
                    Publication(uriA, name, GALLERY_RELATIVE_PATH)
                }
            }
            val publisherB = FakePublisher().apply {
                pendingUri = uriB
                pendingForCleanup = uriB
                behavior = { jpg, name, onPendingUri, onCommit, _ ->
                    onPendingUri(uriB)
                    bAtSave.complete(Unit)
                    withContext(NonCancellable) { releaseB.await() }
                    assertTrue("B commit must succeed", onCommit())
                    Publication(uriB, name, GALLERY_RELATIVE_PATH)
                }
            }
            val publishers = ArrayDeque(listOf(publisherA, publisherB))
            f.env.publisherFor = { publishers.removeFirst() }

            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            aAtSave.await()
            val journalA = ExportJournalFile(f.workDir(), ExportJournals.fileNameFor("run-a"))
            assertTrue(journalA.file.isFile)
            assertEquals(uriA, journalA.read()?.pendingUri)
            assertTrue(File(f.workDir(), "run-a.jpg").isFile)

            f.coordinator.cancelExport()
            assertEquals(ExportState.Cancelled(projectId), f.coordinator.state.value)
            // A's cleanup is still gated; B starts immediately and owns its own journal/temp base.
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            bAtSave.await()
            val journalB = ExportJournalFile(f.workDir(), ExportJournals.fileNameFor("run-b"))
            assertTrue("A's stale cleanup must not remove B's journal", journalB.file.isFile)
            assertTrue("A's stale cleanup must not remove B's temp jpg", File(f.workDir(), "run-b.jpg").isFile)
            assertEquals(listOf(ExportJournals.fileNameFor("run-a"), ExportJournals.fileNameFor("run-b")), f.journals().map { it.fileName })

            releaseLateA.complete(Unit)
            aCleanupDone.await()
            assertTrue("A's late cleanup must leave B's journal intact", journalB.file.isFile)
            releaseB.complete(Unit)
            advanceUntilIdle()

            assertEquals(listOf(false), commitResults)
            val finalState = f.coordinator.state.value
            assertTrue("expected B to succeed but was $finalState", finalState is ExportState.Succeeded)
            assertEquals(uriB, (finalState as ExportState.Succeeded).result.outputUri)
            assertEquals(listOf(uriA), publisherA.cleanupUris)
            assertEquals(emptyList<String>(), publisherB.cleanupUris)
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun cancelRestartThenProcessDeath_preservesBJournalUntilRecovery_andDeletesBothPendingUris() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val newProjectId = "p2"
            val bPlan = f.plan.copy(projectId = newProjectId)
            val bRequest = ExportRequest(newProjectId, bPlan, ExportTier.HIGH)
            val ids = ArrayDeque(listOf("run-a", "run-b"))
            f.env.newId = { ids.removeFirst() }
            val uriA = "content://pending/1"
            val uriB = "content://pending/2"
            val aAtSave = CompletableDeferred<Unit>()
            val releaseLateA = CompletableDeferred<Unit>()
            val aCleanupDone = CompletableDeferred<Unit>()
            val bAtSave = CompletableDeferred<Unit>()
            val releaseB = CompletableDeferred<Unit>()

            val publisherA = object : FakePublisher() {
                override fun cleanupPending() {
                    super.cleanupPending()
                    aCleanupDone.complete(Unit)
                }
            }.apply {
                pendingUri = uriA
                pendingForCleanup = uriA
                behavior = { _, name, onPendingUri, onCommit, _ ->
                    onPendingUri(uriA)
                    aAtSave.complete(Unit)
                    withContext(NonCancellable) {
                        releaseLateA.await()
                        if (!onCommit()) throw CancellationException("late_commit_rejected")
                    }
                    Publication(uriA, name, GALLERY_RELATIVE_PATH)
                }
            }
            val publisherB = FakePublisher().apply {
                pendingUri = uriB
                behavior = { _, name, onPendingUri, onCommit, _ ->
                    onPendingUri(uriB)
                    bAtSave.complete(Unit)
                    // Hold B at SAVING until process-death recovery is asserted.
                    withContext(NonCancellable) { releaseB.await() }
                    assertTrue("B commit must succeed", onCommit())
                    Publication(uriB, name, GALLERY_RELATIVE_PATH)
                }
            }
            val publishers = ArrayDeque(listOf(publisherA, publisherB))
            f.env.publisherFor = { publishers.removeFirst() }

            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            aAtSave.await()
            f.coordinator.cancelExport()
            f.env.now = startedAt + 1000L
            assertTrue(f.coordinator.startExport(bRequest, ExportTarget.Gallery))
            bAtSave.await()

            val journalB = ExportJournalFile(f.workDir(), ExportJournals.fileNameFor("run-b"))
            assertTrue("B journal survives A's stale cleanup", journalB.file.isFile)
            assertEquals(newProjectId, journalB.read()?.projectId)
            assertEquals(uriB, journalB.read()?.pendingUri)
            assertTrue(File(f.workDir(), "run-b.jpg").isFile)

            releaseLateA.complete(Unit)
            aCleanupDone.await()
            assertFalse(ExportJournalFile(f.workDir(), ExportJournals.fileNameFor("run-a")).file.exists())
            assertEquals(listOf(uriA), publisherA.cleanupUris)
            assertTrue(journalB.file.isFile)
            assertTrue(File(f.workDir(), "run-b.jpg").isFile)

            // Simulate process death: same ExportEnvironment, new coordinator performs merge recovery.
            val recovered = DefaultExportCoordinator(f.projects, f.copies, f.profileProvider, f.scope, f.env)
            assertEquals(ExportState.Interrupted(newProjectId), recovered.state.value)
            assertTrue(uriB in f.env.deletedPendingUris)
            assertEquals(emptyList<String>(), f.tempNames())
            recovered.acknowledgeTerminal()
            assertEquals(ExportState.Idle, recovered.state.value)

            releaseB.complete(Unit)
            advanceUntilIdle()
            assertEquals(emptyList<String>(), publisherB.cleanupUris)
        } finally {
            f.close()
        }
    }

    @Test
    fun cancelAfterPendingDestinationIsCommitted_reportsSucceededHonestly() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val uri = "content://media/external/images/media/77"
            val committed = CompletableDeferred<Unit>()
            val finishSave = CompletableDeferred<Unit>()
            val publisher = FakePublisher().apply {
                this.pendingUri = uri
                this.pendingForCleanup = uri
                behavior = { jpg, name, onPendingUri, onCommit, _ ->
                    onPendingUri(uri)
                    assertTrue("commit must succeed", onCommit())
                    committed.complete(Unit)
                    withContext(NonCancellable) { finishSave.await() }
                    val bytes = jpg.readBytes()
                    capturedBytes = bytes
                    Publication(uri, name, GALLERY_RELATIVE_PATH)
                }
            }
            f.env.publisherFor = { publisher }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Gallery))
            committed.await()

            f.coordinator.cancelExport()
            assertTrue("cancelling a committed destination must not emit Cancelled", f.env.stateHistory.none { it is ExportState.Cancelled })
            assertEquals(ExportStage.SAVING, (f.coordinator.state.value as ExportState.Running).stage)

            finishSave.complete(Unit)
            advanceUntilIdle()
            assertTrue(f.coordinator.state.value is ExportState.Succeeded)
            assertEquals(0, publisher.cleanupCalls)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    @Test
    fun pendingUriDeleteRouter_dispatchesSafAndMediaStoreToTheirOwnApis() {
        val safUri = "content://com.android.externalstorage.documents/document/primary%3APictures%2FPhotoMosaic%2Fa.jpg"
        val downloadsSafUri = "content://com.android.providers.downloads.documents/document/42"
        val mediaUri = "content://media/external/images/media/42"
        val safDeletes = mutableListOf<String>()
        val mediaDeletes = mutableListOf<String>()
        val router = PendingUriDeleteRouter(
            deleteSafDocument = { uri -> safDeletes += uri; true },
            deleteMediaRow = { uri -> mediaDeletes += uri; true },
        )

        assertTrue(PendingUriClassifier.isSafDocumentUri(safUri))
        assertTrue(PendingUriClassifier.isSafDocumentUri(downloadsSafUri))
        assertFalse(PendingUriClassifier.isSafDocumentUri(mediaUri))
        assertTrue(router.delete(safUri))
        assertTrue(router.delete(downloadsSafUri))
        assertTrue(router.delete(mediaUri))
        assertEquals(listOf(safUri, downloadsSafUri), safDeletes)
        assertEquals(listOf(mediaUri), mediaDeletes)
    }

    @Test
    fun documentPublisher_commitGateRejectsCancelBeforeFinalize_deletesSafDocument() = runTest {
        val safUri = "content://com.android.externalstorage.documents/document/primary%3APictures%2Fchosen.jpg"
        val access = FakeSafAccess()
        val jpg = File(temp.root, "saf-src.jpg").apply { writeBytes("SAF-JPEG".toByteArray()) }
        var pendingReported: String? = null
        var rollbackCalls = 0
        var cancelled = false
        try {
            DocumentPublisher(access, safUri).publish(
                jpgFile = jpg,
                displayName = "chosen.jpg",
                width = 64,
                height = 64,
                onPendingUri = { pendingReported = it },
                onCommit = { false },
                onCommitFailed = { rollbackCalls++ },
            )
        } catch (_: CancellationException) {
            cancelled = true
        }
        assertTrue("cancellation must win before SAF publication", cancelled)
        assertEquals(safUri, pendingReported)
        assertEquals(1, access.deleteCalls)
        assertEquals(0, rollbackCalls)
        assertArrayEquals("SAF-JPEG".toByteArray(), access.bytes)
    }

    @Test
    fun documentPublisher_finalizeFailureAfterCommit_rollsBackAndDeletesSafDocument() = runTest {
        val safUri = "content://com.android.externalstorage.documents/document/primary%3APictures%2Fchosen.jpg"
        val access = FakeSafAccess().apply { queryAction = { throw IOException("saf_query_failed") } }
        val jpg = File(temp.root, "saf-src.jpg").apply { writeBytes("SAF-JPEG".toByteArray()) }
        var rollbackCalls = 0
        var code: ExportErrorCode? = null
        try {
            DocumentPublisher(access, safUri).publish(
                jpgFile = jpg,
                displayName = "chosen.jpg",
                width = 64,
                height = 64,
                onPendingUri = {},
                onCommit = { true },
                onCommitFailed = { rollbackCalls++ },
            )
        } catch (fe: ExportFailureException) {
            code = fe.code
        }
        assertEquals(ExportErrorCode.SAVE_FAILED, code)
        assertEquals(1, rollbackCalls)
        assertEquals(1, access.deleteCalls)
    }

    @Test
    fun safDocumentPublisher_commitWinsThenCancel_reportsSucceededHonestly() = runTest {
        val f = Fixture(UnconfinedTestDispatcher(testScheduler))
        try {
            val safUri = "content://com.android.externalstorage.documents/document/primary%3APictures%2Fchosen.jpg"
            val committed = CompletableDeferred<Unit>()
            val finishSave = CompletableDeferred<Unit>()
            val access = FakeSafAccess().apply {
                queryAction = {
                    committed.complete(Unit)
                    withContext(NonCancellable) { finishSave.await() }
                    "chosen.jpg"
                }
            }
            f.env.publisherFor = { DocumentPublisher(access, safUri) }
            assertTrue(f.coordinator.startExport(f.request(), ExportTarget.Document(safUri)))
            committed.await()

            f.coordinator.cancelExport()
            assertTrue("cancelling a committed SAF destination must not emit Cancelled", f.env.stateHistory.none { it is ExportState.Cancelled })
            assertEquals(ExportStage.SAVING, (f.coordinator.state.value as ExportState.Running).stage)
            assertEquals(0, access.deleteCalls)

            finishSave.complete(Unit)
            advanceUntilIdle()
            val result = (f.coordinator.state.value as ExportState.Succeeded).result
            assertEquals(safUri, result.outputUri)
            assertEquals("chosen.jpg", result.displayName)
            assertNull(result.relativeLocation)
            assertEquals(0, access.deleteCalls)
            assertTrue(f.env.createdPublishers.single() is DocumentPublisher)
            assertNull(f.journal())
            assertEquals(emptyList<String>(), f.tempNames())
        } finally {
            f.close()
        }
    }

    // -------------------------------------------------------------------------------------------- fakes

    private class FakeProjects : ProjectRepository {
        val photos = mutableListOf<PhotoRecord>()
        val marked = mutableListOf<Triple<String, String, PhotoFailureReason>>()
        override fun observeProjects(): Flow<List<ProjectSummary>> = flowOf(emptyList())
        override fun observeProject(projectId: String): Flow<ProjectRecord?> = flowOf(null)
        override fun observePhotos(projectId: String): Flow<List<PhotoRecord>> = flowOf(photos.toList())
        override suspend fun getProject(projectId: String): ProjectRecord? = null
        override suspend fun getPhotos(projectId: String): List<PhotoRecord> = photos.toList()
        override suspend fun createProject(mode: ProjectMode): ProjectRecord = throw UnsupportedOperationException()
        override suspend fun renameProject(projectId: String, name: String) = Unit
        override suspend fun updateSettings(projectId: String, transform: (ProjectSettings) -> ProjectSettings): ProjectRecord? = null
        override suspend fun setMainPhoto(projectId: String, photoId: String?): Boolean = false
        override suspend fun markPhotoUnavailable(projectId: String, photoId: String, reason: PhotoFailureReason) {
            marked += Triple(projectId, photoId, reason)
        }
        override suspend fun deleteProject(projectId: String) = Unit
        override suspend fun deleteAllLocalData() = Unit
    }

    private class FakeCopies : WorkingCopyStore {
        val files = HashMap<String, File>()
        override fun projectDir(projectId: String): File = File("unused-project-dir")
        override fun fileFor(projectId: String, photoId: String): File = files[photoId] ?: File("missing-$photoId")
        override suspend fun deletePhoto(projectId: String, photoId: String) = Unit
        override suspend fun deleteProject(projectId: String) = Unit
    }

    private enum class ExportOutputKind { FAKE }

    private class FakeOutput(override val width: Int, override val height: Int) : ExportOutput {
        override val bitmap: Bitmap? = null
        val kind = ExportOutputKind.FAKE
        var recycled = 0
        var encodeCalls = 0
        var encodeAction: (OutputStream) -> Boolean = { out ->
            out.write("FAKE-JPEG-${width}x$height".toByteArray())
            true
        }
        override fun encodeJpeg(quality: Int, out: OutputStream): Boolean {
            encodeCalls++
            return encodeAction(out)
        }
        override fun recycle() {
            recycled++
        }
    }

    private class FakeRenderer : ExportRenderer {
        var released = 0
        var action: suspend (RenderParams, Map<String, RenderMaterial>, (Int) -> Unit) -> Unit = { params, _, onProgress ->
            var done = 0
            for (op in params.plan.ops) {
                if (op.photoId != null) onProgress(++done)
            }
        }
        override suspend fun render(params: RenderParams, materials: Map<String, RenderMaterial>, onProgress: (Int) -> Unit) {
            action(params, materials, onProgress)
        }
        override fun release() {
            released++
        }
    }

    private open class FakePublisher : ExportPublisher {
        var publishCalls = 0
        var cleanupCalls = 0
        var releaseCalls = 0
        var pendingReported = false
        var capturedBytes: ByteArray? = null
        var capturedName: String? = null
        var relativeLocation: String? = GALLERY_RELATIVE_PATH
        var resolvedName: String? = null
        var pendingUri: String = "content://media/external/images/media/42"
        var pendingForCleanup: String? = null
        var failBeforePending: Throwable? = null
        var failAfterPending: Throwable? = null
        var behavior: (suspend (File, String, (String?) -> Unit, () -> Boolean, () -> Unit) -> Publication)? = null

        override suspend fun publish(
            jpgFile: File,
            displayName: String,
            width: Int,
            height: Int,
            onPendingUri: (String?) -> Unit,
            onCommit: () -> Boolean,
            onCommitFailed: () -> Unit,
        ): Publication {
            publishCalls++
            behavior?.let { return it(jpgFile, displayName, onPendingUri, onCommit, onCommitFailed) }
            failBeforePending?.let { throw it }
            if (!jpgFile.isFile) throw AssertionError("publisher expected the finished temp jpg")
            capturedBytes = jpgFile.readBytes()
            capturedName = displayName
            onPendingUri(pendingUri)
            pendingReported = true
            if (!onCommit()) throw CancellationException("commit_rejected")
            failAfterPending?.let {
                onCommitFailed()
                throw it
            }
            return Publication(pendingUri, resolvedName ?: displayName, relativeLocation)
        }

        override fun cleanupPending() {
            cleanupCalls++
            pendingForCleanup?.let { cleanupUris += it }
        }
        val cleanupUris = mutableListOf<String>()

        override fun release() {
            releaseCalls++
        }
    }

    private class FakeSafAccess : SafDocumentAccess {
        var bytes: ByteArray? = null
        var deleteCalls = 0
        var queryCalls = 0
        var queryAction: suspend () -> String? = { "chosen.jpg" }
        var openAction: (() -> OutputStream?)? = null

        override fun openOutputStream(): OutputStream? {
            openAction?.let { return it() }
            return object : OutputStream() {
                private val buffer = ByteArrayOutputStream()
                override fun write(b: Int) {
                    buffer.write(b)
                }

                override fun close() {
                    bytes = buffer.toByteArray()
                    super.close()
                }
            }
        }

        override suspend fun queryDisplayName(): String? {
            queryCalls++
            return queryAction()
        }

        override fun deleteDocument(): Boolean {
            deleteCalls++
            return true
        }
    }

    private class FakeEnv(private val cacheDir: File, override val supportsGallery: Boolean) : ExportEnvironment {
        override val workDir: File = File(cacheDir, "export-tmp")
        var now = 0L
        override val clock: () -> Long = { now }
        override var newId: () -> String = { "run1" }
        val outputs = mutableListOf<FakeOutput>()
        val renderers = mutableListOf<ExportRenderer>()
        val publishers = mutableListOf<FakePublisher>()
        val createdPublishers = mutableListOf<ExportPublisher>()
        val publisherTargets = mutableListOf<ExportTarget>()
        val deletedPendingUris = mutableListOf<String>()
        val stateHistory = mutableListOf<ExportState>()
        var onPendingDeleted: (() -> Unit)? = null
        var outputFactory: (Int, Int) -> FakeOutput = { w, h -> FakeOutput(w, h) }
        var rendererFor: (RenderParams) -> FakeRenderer = { FakeRenderer() }
        var publisherFor: (ExportTarget) -> ExportPublisher = { FakePublisher() }

        override fun createOutput(width: Int, height: Int): ExportOutput = outputFactory(width, height).also { outputs += it }

        override fun createRenderer(params: RenderParams): ExportRenderer = rendererFor(params).also { renderers += it }

        override fun createPublisher(target: ExportTarget): ExportPublisher {
            publisherTargets += target
            return publisherFor(target).also {
                createdPublishers += it
                if (it is FakePublisher) publishers += it
            }
        }

        override fun deletePendingUri(uri: String) {
            onPendingDeleted?.invoke()
            deletedPendingUris += uri
        }
    }
}
