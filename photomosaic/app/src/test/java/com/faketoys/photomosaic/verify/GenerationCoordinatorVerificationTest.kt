package com.faketoys.photomosaic.verify

import com.faketoys.photomosaic.contract.BackgroundPreset
import com.faketoys.photomosaic.contract.Density
import com.faketoys.photomosaic.contract.FrameRatio
import com.faketoys.photomosaic.contract.GenerationError
import com.faketoys.photomosaic.contract.GenerationStage
import com.faketoys.photomosaic.contract.GenerationState
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.ProjectSettings
import com.faketoys.photomosaic.contract.ProjectSummary
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.engine.LabColor
import com.faketoys.photomosaic.render.DefaultGenerationCoordinator
import com.faketoys.photomosaic.render.GenerationEnvironment
import com.faketoys.photomosaic.render.MaterialAnalyzer
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestCoroutineScheduler
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Independent t9 verification of AC-F06 (generation state machine) through the real [DefaultGenerationCoordinator].
 * The repository, working-copy store and material analyzer are in-memory fakes; debounce uses virtual time; the
 * gated analyzer uses a real background thread only to freeze the coordinator mid-generation so cancellation can be
 * observed. No Android rendering/decoding happens here.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class GenerationCoordinatorVerificationTest {

    @get:Rule
    val temp = TemporaryFolder()

    @Test
    fun f06_wallGeneration_reachesReadyWithDeterministicHash_andRegeneratesAfterDroppedFrameChange() = runTest {
        val repo = FakeRepo(
            mode = ProjectMode.WALL,
            settings = ProjectSettings(frame = FrameRatio.SQUARE, wallSpacing = com.faketoys.photomosaic.contract.WallSpacing.STANDARD),
            photos = listOf(photo("a", 0), photo("b", 1), photo("c", 2)),
        )
        val store = FakeStore(temp.newFolder("wall"))
        val analyzer = FakeAnalyzer()
        val coordinator = DefaultGenerationCoordinator(repo, store, this, Env(analyzer, null, 120L))
        val states = CopyOnWriteArrayList<GenerationState>()
        val collector = backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { coordinator.state.collect { states += it } }

        coordinator.observeProject("p1")
        advanceUntilIdle()

        val ready = coordinator.state.value as GenerationState.Ready
        val plan0 = ready.plan
        assertEquals("p1", plan0.projectId)
        assertEquals(ProjectMode.WALL, plan0.mode)
        assertEquals(FrameRatio.SQUARE, plan0.frame)
        assertEquals(3, plan0.cellCount)
        assertEquals(4, plan0.ops.size)
        assertNull("background fill has no photo", plan0.ops[0].photoId)
        assertEquals(BackgroundPreset.PAPER_WHITE.argb, plan0.ops[0].fillArgb)
        assertEquals(listOf("a", "b", "c"), plan0.usedPhotoIds)
        assertEquals(64, plan0.layoutHash.length)
        assertTrue(plan0.layoutHash.all { it in "0123456789abcdef" })
        assertTrue("first generation starts from Generating(previous=null)", states.any { it is GenerationState.Generating && it.previousPlan == null && it.stage == GenerationStage.PREPARING_MATERIALS })
        assertTrue(states.any { it is GenerationState.Generating && it.stage == GenerationStage.BUILDING_PLAN })
        assertTrue("wall planning needs no material decoding", analyzer.mainCalls.get() == 0 && analyzer.tileCalls.get() == 0)

        // requestNow() with unchanged input reproduces the same Ready plan and identical layoutHash.
        coordinator.requestNow()
        advanceUntilIdle()
        val again = coordinator.state.value as GenerationState.Ready
        assertEquals(plan0.layoutHash, again.plan.layoutHash)
        assertEquals(plan0.usedPhotoIds, again.plan.usedPhotoIds)

        // Changing the frame marks the previous plan stale, debounces, then regenerates with previousPlan visible.
        repo.project.value = repo.project.value.copy(settings = repo.project.value.settings.copy(frame = FrameRatio.PORTRAIT_4_5))
        advanceTimeBy(60)
        runCurrent()
        val mid = coordinator.state.value
        assertTrue("within the debounce window the old plan is retained as Stale/Generating, was $mid", mid is GenerationState.Stale || (mid is GenerationState.Generating && mid.previousPlan == plan0))
        advanceUntilIdle()
        val ready2 = coordinator.state.value as GenerationState.Ready
        assertEquals(FrameRatio.PORTRAIT_4_5, ready2.plan.frame)
        assertNotEquals("layout hash must bind the frame", plan0.layoutHash, ready2.plan.layoutHash)
        assertTrue(states.any { it is GenerationState.Stale && it.projectId == "p1" && it.plan == plan0 })
        assertTrue(states.any { it is GenerationState.Generating && it.previousPlan == plan0 })
        assertTrue("Ready precedes Stale", states.indexOfLast { it is GenerationState.Ready } > states.indexOfFirst { it is GenerationState.Stale })

        collector.cancel()
        coordinator.close()
        advanceUntilIdle()
        assertEquals(GenerationState.Idle, coordinator.state.value)
    }

    @Test
    fun f06_tenRapidChangesWithinDebounceWindow_produceExactlyOneFinalReady() = runTest {
        val repo = FakeRepo(
            mode = ProjectMode.WALL,
            settings = ProjectSettings(frame = FrameRatio.SQUARE),
            photos = listOf(photo("a", 0), photo("b", 1), photo("c", 2), photo("d", 3)),
        )
        val store = FakeStore(temp.newFolder("burst"))
        val coordinator = DefaultGenerationCoordinator(repo, store, this, Env(FakeAnalyzer(), null, 120L))
        val states = CopyOnWriteArrayList<GenerationState>()
        val collector = backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { coordinator.state.collect { states += it } }
        coordinator.observeProject("p1")
        advanceUntilIdle()
        assertTrue(coordinator.state.value is GenerationState.Ready)

        val readyBefore = states.count { it is GenerationState.Ready }
        val buildingBefore = states.count { it is GenerationState.Generating && it.stage == GenerationStage.BUILDING_PLAN }
        val frames = listOf(FrameRatio.PORTRAIT_4_5, FrameRatio.PORTRAIT_3_4, FrameRatio.LANDSCAPE_16_9, FrameRatio.SQUARE)
        var lastFrame = FrameRatio.SQUARE
        for (i in 1..10) {
            lastFrame = frames[i % frames.size]
            repo.project.value = repo.project.value.copy(settings = repo.project.value.settings.copy(frame = lastFrame))
            advanceTimeBy(20) // well below the 120 ms debounce: each change cancels the pending window
            runCurrent()
        }
        assertEquals("no Ready may be published while the input is still churning", readyBefore, states.count { it is GenerationState.Ready })
        assertEquals("no plan building may start before the debounce elapses", buildingBefore, states.count { it is GenerationState.Generating && it.stage == GenerationStage.BUILDING_PLAN })

        advanceUntilIdle()
        assertEquals("exactly one final Ready after ten rapid changes", readyBefore + 1, states.count { it is GenerationState.Ready })
        assertEquals("exactly one plan build after the burst", buildingBefore + 1, states.count { it is GenerationState.Generating && it.stage == GenerationStage.BUILDING_PLAN })
        val finalReady = coordinator.state.value as GenerationState.Ready
        assertEquals(lastFrame, finalReady.plan.frame)
        collector.cancel()
        coordinator.close()
        advanceUntilIdle()
    }

    @Test
    fun f06_cancelWhileMatching_isIgnoredByLateResult_returnsToStaleWithPreviousPlan_thenNextGenerationSucceeds() = runTest {
        val repo = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(frame = FrameRatio.SQUARE, mosaicMainPhotoId = "m"),
            photos = listOf(photo("m", 0), photo("c1", 1), photo("c2", 2), photo("c3", 3), photo("c4", 4)),
        )
        val store = FakeStore(temp.newFolder("cancel"))
        val analyzer = FakeAnalyzer()
        val switch = SwitchDispatcher(testScheduler)
        val coordinator = DefaultGenerationCoordinator(repo, store, this, Env(analyzer, switch, 120L))
        val states = CopyOnWriteArrayList<GenerationState>()
        val collector = backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { coordinator.state.collect { states += it } }
        coordinator.observeProject("p1")
        advanceUntilIdle()
        val plan0 = (coordinator.state.value as GenerationState.Ready).plan
        assertEquals(4, plan0.cellCount)
        assertEquals(listOf("c4", "c3", "c2", "c1"), plan0.usedPhotoIds)
        assertEquals("one tile analysis per candidate", 4, analyzer.tileCalls.get())
        assertEquals(1, analyzer.mainCalls.get())

        // Second generation is pushed onto a real background thread and frozen inside the first tile signature.
        switch.gated = true
        analyzer.armGate()
        repo.project.value = repo.project.value.copy(settings = repo.project.value.settings.copy(mainFocalX = 0.4f))
        advanceTimeBy(120)
        runCurrent()
        assertTrue("worker reached material analysis", analyzer.awaitEntered())
        val generating = coordinator.state.value as GenerationState.Generating
        assertEquals("p1", generating.projectId)
        assertSame("previous plan is exposed while regenerating", plan0, generating.previousPlan)
        assertEquals("still analysing candidate materials; MATCHING is only entered after every signature is read", GenerationStage.PREPARING_MATERIALS, generating.stage)

        coordinator.cancelGeneration()
        val cancelled = coordinator.state.value
        assertTrue("cancel during Generating yields Stale(previous)", cancelled is GenerationState.Stale && cancelled.plan == plan0)

        // Let the stale worker finish its blocking work; its late result must not overwrite Stale or publish Ready.
        analyzer.releaseGate()
        assertTrue(analyzer.awaitFinished())
        Thread.sleep(100)
        runCurrent()
        advanceUntilIdle()
        val afterLateResult = coordinator.state.value
        assertTrue("late result must be ignored, was $afterLateResult", afterLateResult is GenerationState.Stale && afterLateResult.plan == plan0)
        assertEquals("only the initial Ready was ever published", 1, states.count { it is GenerationState.Ready })
        assertEquals("no second BUILDING_PLAN stage", 1, states.count { it is GenerationState.Generating && it.stage == GenerationStage.BUILDING_PLAN })

        // A fresh generation can run after cancellation and succeeds with the updated focal point.
        switch.gated = false
        coordinator.requestNow()
        advanceUntilIdle()
        val regenerated = coordinator.state.value as GenerationState.Ready
        assertEquals("p1", regenerated.plan.projectId)
        assertEquals(4, regenerated.plan.cellCount)
        assertNotEquals("focal change alters the plan fingerprint", plan0.layoutHash, regenerated.plan.layoutHash)
        collector.cancel()
        coordinator.close()
        advanceUntilIdle()
    }

    @Test
    fun f06_cancelBeforeFirstReady_returnsToIdle_andLateResultIsNotPublished() = runTest {
        val repo = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(mosaicMainPhotoId = "m"),
            photos = listOf(photo("m", 0), photo("c1", 1), photo("c2", 2), photo("c3", 3), photo("c4", 4)),
        )
        val store = FakeStore(temp.newFolder("cancel-first"))
        val analyzer = FakeAnalyzer()
        val switch = SwitchDispatcher(testScheduler).apply { gated = true }
        val coordinator = DefaultGenerationCoordinator(repo, store, this, Env(analyzer, switch, 120L))
        val states = CopyOnWriteArrayList<GenerationState>()
        val collector = backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { coordinator.state.collect { states += it } }
        analyzer.armGate()
        coordinator.observeProject("p1")
        advanceTimeBy(120)
        runCurrent()
        assertTrue(analyzer.awaitEntered())
        val generating = coordinator.state.value as GenerationState.Generating
        assertNull("no previous plan exists yet", generating.previousPlan)
        coordinator.cancelGeneration()
        assertEquals(GenerationState.Idle, coordinator.state.value)
        analyzer.releaseGate()
        assertTrue(analyzer.awaitFinished())
        Thread.sleep(100)
        runCurrent()
        advanceUntilIdle()
        assertEquals("late result must not publish a plan", GenerationState.Idle, coordinator.state.value)
        assertEquals(0, states.count { it is GenerationState.Ready })
        collector.cancel()
        coordinator.close()
        advanceUntilIdle()
    }

    @Test
    fun f06_mosaic_p3WithFourValidPhotos_buildsGreedyDistinctPlan() = runTest {
        val repo = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(frame = FrameRatio.SQUARE, density = Density.FULL, mosaicMainPhotoId = "m"),
            photos = listOf(photo("m", 0), photo("c1", 1), photo("c2", 2), photo("c3", 3)),
        )
        val store = FakeStore(temp.newFolder("mosaic3"))
        val analyzer = FakeAnalyzer()
        val coordinator = DefaultGenerationCoordinator(repo, store, this, Env(analyzer, null, 120L))
        coordinator.observeProject("p1")
        advanceUntilIdle()
        val ready = coordinator.state.value as GenerationState.Ready
        val plan = ready.plan
        assertEquals(ProjectMode.MOSAIC, plan.mode)
        assertEquals(2, plan.cellCount)
        assertEquals(2, plan.gridCols)
        assertEquals(1, plan.gridRows)
        assertEquals(3, plan.ops.size)
        assertNull(plan.ops[0].photoId)
        assertEquals(BackgroundPreset.PAPER_WHITE.argb, plan.ops[0].fillArgb)
        // Global greedy by ascending ΔE: the exact match (cell a*=30, tile c3) is taken first, so the a*=40 cell
        // falls back to c2 (the closest remaining material); row-major usedPhotoIds is therefore [c2, c3].
        assertEquals("greedy Lab matching assigns c2 to the a*=40 cell and c3 to the a*=30 cell", listOf("c2", "c3"), plan.usedPhotoIds)
        assertEquals("c2", plan.ops[1].photoId)
        assertEquals("c3", plan.ops[2].photoId)
        assertEquals("main excluded from candidates", 1, analyzer.mainCalls.get())
        assertEquals("three candidates analyzed once each", 3, analyzer.tileCalls.get())
        for (op in plan.ops.drop(1)) {
            assertTrue(op.photoId in setOf("c1", "c2", "c3"))
            assertTrue(op.srcCrop != null)
            assertTrue(op.dst.left >= 0f && op.dst.top >= 0f && op.dst.right <= 1f && op.dst.bottom <= 1f && op.dst.left < op.dst.right && op.dst.top < op.dst.bottom)
        }
        // c1 (a*=10) is not chosen for either cell; every cell uses a different material.
        assertEquals(2, plan.usedPhotoIds.toSet().size)
        coordinator.close()
        advanceUntilIdle()
    }

    @Test
    fun f06_mosaic_tileFailure_returnsMaterialUnreadableWithPreviousPlan_thenRetrySucceeds() = runTest {
        val repo = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(frame = FrameRatio.SQUARE, mosaicMainPhotoId = "m"),
            photos = listOf(photo("m", 0), photo("c1", 1), photo("c2", 2), photo("c3", 3), photo("c4", 4)),
        )
        val store = FakeStore(temp.newFolder("mosaic-fail"))
        val analyzer = FakeAnalyzer()
        val coordinator = DefaultGenerationCoordinator(repo, store, this, Env(analyzer, null, 120L))
        coordinator.observeProject("p1")
        advanceUntilIdle()
        val plan0 = (coordinator.state.value as GenerationState.Ready).plan
        assertEquals(listOf("c4", "c3", "c2", "c1"), plan0.usedPhotoIds)

        analyzer.failTileName = "c3"
        repo.project.value = repo.project.value.copy(settings = repo.project.value.settings.copy(mainFocalY = 0.4f))
        advanceUntilIdle()
        val failed = coordinator.state.value as GenerationState.Failed
        assertEquals("p1", failed.projectId)
        assertSame("failure keeps the previous plan", plan0, failed.previousPlan)
        assertEquals(GenerationError.MaterialUnreadable("c3"), failed.error)
        assertEquals("unreadable photo is marked unavailable in the repository", listOf("c3" to PhotoFailureReason.INTERNAL_COPY_MISSING), repo.unavailableCalls.toList())
        // Initial plan analyzed 4 candidates; the retry analyzes c1, c2 (ok) and stops at the failing c3, never reaching c4.
        assertEquals("4 initial + c1,c2,c3 attempted; c4 not reached", 7, analyzer.tileCalls.get())
        assertEquals(2, analyzer.mainCalls.get())

        // Transient repository view did not re-emit; the failure is terminal for this snapshot and stays visible.
        assertEquals(failed, coordinator.state.value)

        // The analyzer recovers and the user retries: a new Ready plan is produced from the intact photos.
        analyzer.failTileName = null
        coordinator.requestNow()
        advanceUntilIdle()
        val recovered = coordinator.state.value as GenerationState.Ready
        assertEquals(plan0.usedPhotoIds, recovered.plan.usedPhotoIds)
        // The focal change (mainFocalY 0.5 -> 0.4) remains part of the project settings, so it stays bound into the hash.
        assertNotEquals("recovered plan reflects the new focal point", plan0.layoutHash, recovered.plan.layoutHash)
        val recoveredHash = recovered.plan.layoutHash
        coordinator.requestNow()
        advanceUntilIdle()
        val repeated = coordinator.state.value as GenerationState.Ready
        assertEquals("same inputs reproduce the same hash", recoveredHash, repeated.plan.layoutHash)
        coordinator.close()
        advanceUntilIdle()
    }

    @Test
    fun f06_mosaic_mainMissingAndInsufficientMaterials_areReportedWithoutAnalysis() = runTest {
        // Main id points at a photo that is no longer READY; four other photos are valid.
        val repoMainMissing = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(mosaicMainPhotoId = "m"),
            photos = listOf(photo("m", 0, PhotoState.UNAVAILABLE), photo("c1", 1), photo("c2", 2), photo("c3", 3), photo("c4", 4)),
        )
        val analyzer1 = FakeAnalyzer()
        val c1 = DefaultGenerationCoordinator(repoMainMissing, FakeStore(temp.newFolder("missing")), this, Env(analyzer1, null, 120L))
        c1.observeProject("p1")
        advanceUntilIdle()
        val failed1 = c1.state.value as GenerationState.Failed
        assertEquals(GenerationError.MainMissing(validCount = 4), failed1.error)
        assertNull(failed1.previousPlan)
        assertEquals("no material analysis when main is missing", 0, analyzer1.mainCalls.get() + analyzer1.tileCalls.get())
        c1.close()
        advanceUntilIdle()

        // Only three READY photos (main included + two candidates) is below MIN_MOSAIC_VALID_PHOTOS = 4.
        val repoTooFew = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(mosaicMainPhotoId = "m"),
            photos = listOf(photo("m", 0), photo("c1", 1), photo("c2", 2)),
        )
        val analyzer2 = FakeAnalyzer()
        val c2 = DefaultGenerationCoordinator(repoTooFew, FakeStore(temp.newFolder("few")), this, Env(analyzer2, null, 120L))
        c2.observeProject("p1")
        advanceUntilIdle()
        val failed2 = c2.state.value as GenerationState.Failed
        assertEquals(GenerationError.InsufficientMaterials(validCount = 3, requiredValidPhotos = 4), failed2.error)
        assertNull(failed2.previousPlan)
        assertEquals("no material analysis below the minimum", 0, analyzer2.mainCalls.get() + analyzer2.tileCalls.get())
        c2.close()
        advanceUntilIdle()

        // No main selected at all behaves as MainMissing(validCount).
        val repoNoMain = FakeRepo(
            mode = ProjectMode.MOSAIC,
            settings = ProjectSettings(mosaicMainPhotoId = null),
            photos = listOf(photo("c1", 0), photo("c2", 1), photo("c3", 2), photo("c4", 3)),
        )
        val c3 = DefaultGenerationCoordinator(repoNoMain, FakeStore(temp.newFolder("nomain")), this, Env(FakeAnalyzer(), null, 120L))
        c3.observeProject("p1")
        advanceUntilIdle()
        assertEquals(GenerationError.MainMissing(validCount = 4), (c3.state.value as GenerationState.Failed).error)
        c3.close()
        advanceUntilIdle()
    }

    // ------------------------------------------------------------------------------------------------ fakes

    private fun photo(id: String, order: Int, state: PhotoState = PhotoState.READY): PhotoRecord = PhotoRecord(
        id = id,
        projectId = "p1",
        orderIndex = order,
        state = state,
        width = if (state == PhotoState.READY) 600 else null,
        height = if (state == PhotoState.READY) 600 else null,
        sourceMime = "image/jpeg",
        sourceUriHash = "hash-$id",
        failureReason = null,
        createdAtMillis = 1L,
        updatedAtMillis = 1L,
    )

    private class Env(
        override val analyzer: MaterialAnalyzer,
        override val workContext: CoroutineContext?,
        override val debounceMillis: Long,
    ) : GenerationEnvironment

    /** Pure in-memory analyzer: main cells get a*=40,30,20,10 row-major; tile "cN" gets a*=N*10. */
    private class FakeAnalyzer(private val root: File? = null) : MaterialAnalyzer {
        val tileCalls = AtomicInteger(0)
        val mainCalls = AtomicInteger(0)
        @Volatile var failTileName: String? = null
        @Volatile private var enteredLatch: CountDownLatch? = null
        @Volatile private var releaseLatch: CountDownLatch? = null
        @Volatile private var finishedLatch: CountDownLatch? = null

        fun armGate() {
            enteredLatch = CountDownLatch(1)
            releaseLatch = CountDownLatch(1)
            finishedLatch = CountDownLatch(1)
        }

        fun awaitEntered(): Boolean = (enteredLatch ?: return false).await(10, TimeUnit.SECONDS)

        fun awaitFinished(): Boolean = (finishedLatch ?: return false).await(10, TimeUnit.SECONDS)

        fun releaseGate() {
            releaseLatch?.countDown()
        }

        override fun mainCellTargets(file: File, canvasAspect: Float, focalX: Float, focalY: Float, cols: Int, rows: Int): List<LabColor> {
            mainCalls.incrementAndGet()
            val g = cols * rows
            return List(g) { i -> LabColor(50f, 40f - i * 10f, 0f) }
        }

        override fun tileSignature(file: File): LabColor {
            tileCalls.incrementAndGet()
            val entered = enteredLatch
            val release = releaseLatch
            if (entered != null && release != null) {
                entered.countDown()
                release.await(10, TimeUnit.SECONDS)
                enteredLatch = null
                releaseLatch = null
            }
            try {
                val name = file.nameWithoutExtension
                if (name == failTileName) throw IllegalStateException("corrupt working copy $name")
                val index = name.removePrefix("c").toIntOrNull() ?: 0
                return LabColor(50f, index * 10f, 0f)
            } finally {
                finishedLatch?.countDown()
            }
        }
    }

    private class FakeStore(private val root: File) : WorkingCopyStore {
        override fun projectDir(projectId: String): File = File(root, projectId).apply { mkdirs() }

        override fun fileFor(projectId: String, photoId: String): File {
            val file = File(projectDir(projectId), "$photoId.jpg")
            if (!file.exists()) file.writeBytes(byteArrayOf(1, 2, 3))
            return file
        }

        override suspend fun deletePhoto(projectId: String, photoId: String) {
            fileFor(projectId, photoId).delete()
        }

        override suspend fun deleteProject(projectId: String) {
            projectDir(projectId).deleteRecursively()
        }
    }

    private class FakeRepo(
        mode: ProjectMode,
        settings: ProjectSettings,
        photos: List<PhotoRecord>,
    ) : ProjectRepository {
        val project = MutableStateFlow(ProjectRecord("p1", "Test project", mode, settings, createdAtMillis = 1L, updatedAtMillis = 1L))
        val photosFlow = MutableStateFlow(photos)
        val unavailableCalls = CopyOnWriteArrayList<Pair<String, PhotoFailureReason>>()

        override fun observeProjects(): Flow<List<ProjectSummary>> = MutableStateFlow(emptyList())
        override fun observeProject(projectId: String): Flow<ProjectRecord?> = project.map { if (it.id == projectId) it else null }
        override fun observePhotos(projectId: String): Flow<List<PhotoRecord>> = photosFlow.map { list -> if (projectId == "p1") list.sortedBy { it.orderIndex } else emptyList() }
        override suspend fun getProject(projectId: String): ProjectRecord? = project.value.takeIf { it.id == projectId }
        override suspend fun getPhotos(projectId: String): List<PhotoRecord> = photosFlow.value
        override suspend fun createProject(mode: ProjectMode): ProjectRecord = error("not used")
        override suspend fun renameProject(projectId: String, name: String) = error("not used")
        override suspend fun updateSettings(projectId: String, transform: (ProjectSettings) -> ProjectSettings): ProjectRecord? = error("not used")
        override suspend fun setMainPhoto(projectId: String, photoId: String?): Boolean = error("not used")
        override suspend fun markPhotoUnavailable(projectId: String, photoId: String, reason: PhotoFailureReason) {
            // Deliberately does not re-emit photosFlow: keeps the Failed state observable for assertion.
            unavailableCalls += photoId to reason
        }

        override suspend fun deleteProject(projectId: String) = error("not used")
        override suspend fun deleteAllLocalData() = error("not used")
    }

    /** Test dispatcher that can switch to a real background thread to freeze the coordinator mid-analysis. */
    private class SwitchDispatcher(scheduler: TestCoroutineScheduler) : CoroutineDispatcher() {
        private val test = StandardTestDispatcher(scheduler)
        @Volatile var gated: Boolean = false

        override fun dispatch(context: CoroutineContext, block: Runnable) {
            if (gated) Dispatchers.Default.dispatch(context, block) else test.dispatch(context, block)
        }
    }
}
