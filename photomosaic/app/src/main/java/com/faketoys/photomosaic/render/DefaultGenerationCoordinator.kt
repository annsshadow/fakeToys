package com.faketoys.photomosaic.render

import com.faketoys.photomosaic.contract.GenerationCoordinator
import com.faketoys.photomosaic.contract.GenerationError
import com.faketoys.photomosaic.contract.GenerationStage
import com.faketoys.photomosaic.contract.GenerationState
import com.faketoys.photomosaic.contract.MIN_MOSAIC_VALID_PHOTOS
import com.faketoys.photomosaic.contract.PhotoFailureReason
import com.faketoys.photomosaic.contract.PhotoRecord
import com.faketoys.photomosaic.contract.PhotoState
import com.faketoys.photomosaic.contract.ProjectMode
import com.faketoys.photomosaic.contract.ProjectRecord
import com.faketoys.photomosaic.contract.ProjectRepository
import com.faketoys.photomosaic.contract.RenderPlan
import com.faketoys.photomosaic.contract.WorkingCopyStore
import com.faketoys.photomosaic.engine.LabColor
import com.faketoys.photomosaic.engine.MosaicGridPlanner
import com.faketoys.photomosaic.engine.MosaicMatcher
import com.faketoys.photomosaic.engine.PerceptualMosaic
import com.faketoys.photomosaic.engine.PhotoRef
import com.faketoys.photomosaic.engine.RegionAppearance
import com.faketoys.photomosaic.engine.RenderPlanBuilder
import com.faketoys.photomosaic.engine.WallGridPlanner
import com.faketoys.photomosaic.engine.frameAspect
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale
import kotlin.coroutines.CoroutineContext

/**
 * Generation state machine (engineering contract section 8).
 *
 * observeProject -> debounce -> one generation at a time. Every input change bumps a token, cancels the previous
 * job and makes any late result from it stale. Planning is pure engine code; material decoding is blocking and
 * runs on [GenerationEnvironment.workContext] (Dispatchers.Default limited to 2). The coordinator never renders or
 * encodes pixels.
 */
class DefaultGenerationCoordinator internal constructor(
    private val projects: ProjectRepository,
    private val workingCopies: WorkingCopyStore,
    private val appScope: CoroutineScope,
    private val env: GenerationEnvironment,
) : GenerationCoordinator {

    constructor(
        projects: ProjectRepository,
        workingCopies: WorkingCopyStore,
        appScope: CoroutineScope,
    ) : this(projects, workingCopies, appScope, DefaultGenerationEnvironment())

    private data class Snapshot(val project: ProjectRecord, val photos: List<PhotoRecord>)

    private val lock = Any()
    private val mutableState = MutableStateFlow<GenerationState>(GenerationState.Idle)
    override val state: StateFlow<GenerationState> = mutableState.asStateFlow()

    private var observeJob: Job? = null
    private var debounceJob: Job? = null
    private var runJob: Job? = null
    private var token: Long = 0L
    private var observedProjectId: String? = null
    private var lastFingerprint: String? = null
    private var lastPlan: RenderPlan? = null
    private var latestSnapshot: Snapshot? = null

    override fun observeProject(projectId: String) {
        val oldObserve: Job?
        val oldDebounce: Job?
        val oldRun: Job?
        synchronized(lock) {
            token++
            oldObserve = observeJob
            oldDebounce = debounceJob
            oldRun = runJob
            observeJob = null
            debounceJob = null
            runJob = null
            observedProjectId = projectId
            lastFingerprint = null
            lastPlan = null
            latestSnapshot = null
            mutableState.value = GenerationState.Idle
        }
        oldObserve?.cancel()
        oldDebounce?.cancel()
        oldRun?.cancel()

        val job = appScope.launch {
            combine(
                projects.observeProject(projectId),
                projects.observePhotos(projectId),
            ) { project, photos -> project to photos }.collect { (project, photos) ->
                onSnapshot(projectId, project, photos)
            }
        }
        synchronized(lock) {
            if (observedProjectId == projectId) observeJob = job else job.cancel()
        }
    }

    override fun requestNow() {
        val snapshot: Snapshot
        val previous: RenderPlan?
        val myToken: Long
        val oldDebounce: Job?
        val oldRun: Job?
        synchronized(lock) {
            val latest = latestSnapshot ?: return
            snapshot = latest
            token++
            myToken = token
            previous = lastPlan?.takeIf { it.projectId == snapshot.project.id }
            oldDebounce = debounceJob
            oldRun = runJob
            debounceJob = null
            runJob = null
        }
        oldDebounce?.cancel()
        oldRun?.cancel()
        launchGeneration(snapshot, myToken, previous)
    }

    override fun cancelGeneration() {
        val toCancelRun: Job?
        val toCancelDebounce: Job?
        synchronized(lock) {
            val current = mutableState.value
            if (current !is GenerationState.Generating) return
            token++
            toCancelRun = runJob
            toCancelDebounce = debounceJob
            runJob = null
            debounceJob = null
            val previous = current.previousPlan
            mutableState.value = if (previous != null) {
                GenerationState.Stale(current.projectId, previous)
            } else {
                GenerationState.Idle
            }
        }
        toCancelRun?.cancel()
        toCancelDebounce?.cancel()
    }

    override fun close() {
        val oldObserve: Job?
        val oldDebounce: Job?
        val oldRun: Job?
        synchronized(lock) {
            token++
            oldObserve = observeJob
            oldDebounce = debounceJob
            oldRun = runJob
            observeJob = null
            debounceJob = null
            runJob = null
            observedProjectId = null
            lastFingerprint = null
            lastPlan = null
            latestSnapshot = null
            mutableState.value = GenerationState.Idle
        }
        oldObserve?.cancel()
        oldDebounce?.cancel()
        oldRun?.cancel()
    }

    // ---------------------------------------------------------------- input snapshots

    private fun onSnapshot(projectId: String, project: ProjectRecord?, photos: List<PhotoRecord>) {
        if (project == null) {
            val oldDebounce: Job?
            val oldRun: Job?
            synchronized(lock) {
                if (observedProjectId != projectId) return
                oldDebounce = debounceJob
                oldRun = runJob
                token++
                debounceJob = null
                runJob = null
                lastFingerprint = null
                lastPlan = null
                latestSnapshot = null
                mutableState.value = GenerationState.Idle
            }
            oldDebounce?.cancel()
            oldRun?.cancel()
            return
        }
        val ordered = photos.sortedBy { it.orderIndex }
        val snapshot = Snapshot(project, ordered)
        val fingerprint = fingerprintOf(project, ordered)
        val myToken: Long
        val oldDebounce: Job?
        val oldRun: Job?
        synchronized(lock) {
            if (observedProjectId != projectId) return
            latestSnapshot = snapshot
            if (fingerprint == lastFingerprint) return
            lastFingerprint = fingerprint
            token++
            myToken = token
            oldDebounce = debounceJob
            oldRun = runJob
            debounceJob = null
            runJob = null
            val previous = lastPlan?.takeIf { it.projectId == projectId }
            // Keep the last good plan visible while debouncing: marking it Stale on every
            // incremental import snapshot flashes "上次结果，已过期" dozens of times.
            // Stale is reserved for explicit cancellation; a failed regeneration reports Failed.
            mutableState.value = if (previous != null) GenerationState.Ready(previous) else GenerationState.Idle
        }
        oldDebounce?.cancel()
        oldRun?.cancel()
        val debounce = appScope.launch {
            delay(env.debounceMillis)
            beginGeneration(myToken)
        }
        synchronized(lock) {
            if (myToken == token) {
                debounceJob = debounce
            } else {
                debounce.cancel()
            }
        }
    }

    private fun beginGeneration(myToken: Long) {
        val snapshot: Snapshot
        val previous: RenderPlan?
        synchronized(lock) {
            if (myToken != token) return
            snapshot = latestSnapshot ?: return
            debounceJob = null
            previous = lastPlan?.takeIf { it.projectId == snapshot.project.id }
        }
        launchGeneration(snapshot, myToken, previous)
    }

    private fun launchGeneration(snapshot: Snapshot, myToken: Long, previous: RenderPlan?) {
        synchronized(lock) {
            if (myToken != token) return
            mutableState.value = GenerationState.Generating(
                snapshot.project.id,
                previous,
                GenerationStage.PREPARING_MATERIALS,
            )
            val job = appScope.launch {
                execute(snapshot, myToken, previous)
            }
            // An unconfined/immediate dispatcher may already have finished inline; only track live jobs.
            if (myToken == token && mutableState.value is GenerationState.Generating) {
                runJob = job
            }
        }
    }

    // ---------------------------------------------------------------- generation

    private suspend fun execute(snapshot: Snapshot, myToken: Long, previous: RenderPlan?) {
        val project = snapshot.project
        try {
            val ready = snapshot.photos.filter { it.state == PhotoState.READY }
            when (project.mode) {
                ProjectMode.WALL -> runWall(project, ready, myToken, previous)
                ProjectMode.MOSAIC -> runMosaic(project, ready, myToken, previous)
            }
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            emitIfCurrent(myToken, GenerationState.Failed(project.id, previous, GenerationError.Internal("generation_failed")))
        }
    }

    private suspend fun runWall(
        project: ProjectRecord,
        ready: List<PhotoRecord>,
        myToken: Long,
        previous: RenderPlan?,
    ) {
        val projectId = project.id
        val settings = project.settings
        if (ready.isEmpty()) {
            emitIfCurrent(
                myToken,
                GenerationState.Failed(projectId, previous, GenerationError.InsufficientMaterials(0, 1)),
            )
            return
        }
        onWork {
            val refs = ready.map { PhotoRef(it.id, it.width ?: 0, it.height ?: 0) }
            val ordered = WallGridPlanner.ordered(refs, settings.wallShuffleSeed)
            for (ref in ordered) {
                currentCoroutineContext().ensureActive()
                if (!isCurrent(myToken)) return@onWork
                val file = runCatching { workingCopies.fileFor(projectId, ref.id) }.getOrNull()
                if (ref.width <= 0 || ref.height <= 0 || file == null || !file.isFile) {
                    markUnavailable(projectId, ref.id)
                    emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.MaterialUnreadable(ref.id)))
                    return@onWork
                }
            }
            currentCoroutineContext().ensureActive()
            if (!emitIfCurrent(myToken, GenerationState.Generating(projectId, previous, GenerationStage.BUILDING_PLAN))) {
                return@onWork
            }
            val plan = RenderPlanBuilder.wall(
                projectId,
                settings.frame,
                settings.wallSpacing,
                settings.wallBackground,
                refs,
                settings.wallShuffleSeed,
            )
            currentCoroutineContext().ensureActive()
            completeIfCurrent(myToken, plan)
        }
    }

    private suspend fun runMosaic(
        project: ProjectRecord,
        ready: List<PhotoRecord>,
        myToken: Long,
        previous: RenderPlan?,
    ) {
        val projectId = project.id
        val settings = project.settings
        onWork {
            // 1. Availability: READY record, dimensions, and an existing working copy.
            val valid = ArrayList<PhotoRecord>(ready.size)
            for (photo in ready) {
                currentCoroutineContext().ensureActive()
                if (!isCurrent(myToken)) return@onWork
                val width = photo.width
                val height = photo.height
                val file = runCatching { workingCopies.fileFor(projectId, photo.id) }.getOrNull()
                if (width == null || height == null || width <= 0 || height <= 0 || file == null || !file.isFile) {
                    markUnavailable(projectId, photo.id)
                } else {
                    valid.add(photo)
                }
            }
            currentCoroutineContext().ensureActive()
            if (!isCurrent(myToken)) return@onWork

            // 2. Main photo and material counts.
            val validCount = valid.size
            val mainId = settings.mosaicMainPhotoId
            val main = if (mainId == null) null else valid.firstOrNull { it.id == mainId }
            if (mainId == null || main == null) {
                emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.MainMissing(validCount)))
                return@onWork
            }
            if (validCount < MIN_MOSAIC_VALID_PHOTOS) {
                emitIfCurrent(
                    myToken,
                    GenerationState.Failed(
                        projectId,
                        previous,
                        GenerationError.InsufficientMaterials(validCount, MIN_MOSAIC_VALID_PHOTOS),
                    ),
                )
                return@onWork
            }
            val candidates = valid.filter { it.id != main.id }
            val perceptual = env.analyzer as? PerceptualMaterialAnalyzer
            if (perceptual != null) {
                runPerceptualMosaic(projectId, settings, main, candidates, perceptual, myToken, previous)
                return@onWork
            }
            val cols = MosaicGridPlanner.plan(candidates.size, settings.frame, settings.density).cols
            val rows = MosaicGridPlanner.plan(candidates.size, settings.frame, settings.density).rows
            val g = cols * rows

            // 3. PREPARING_MATERIALS: main targets then one 8x8 signature per candidate.
            val targets: List<LabColor> = try {
                env.analyzer.mainCellTargets(
                    workingCopies.fileFor(projectId, main.id),
                    frameAspect(settings.frame),
                    settings.mainFocalX,
                    settings.mainFocalY,
                    cols,
                    rows,
                )
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                markUnavailable(projectId, main.id)
                emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.MaterialUnreadable(main.id)))
                return@onWork
            }
            currentCoroutineContext().ensureActive()
            if (!isCurrent(myToken)) return@onWork
            if (targets.size != g) {
                emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.Internal("generation_failed")))
                return@onWork
            }
            val tileIds = ArrayList<String>(candidates.size)
            val tileColors = ArrayList<LabColor>(candidates.size)
            for (candidate in candidates) {
                currentCoroutineContext().ensureActive()
                if (!isCurrent(myToken)) return@onWork
                val signature: LabColor = try {
                    env.analyzer.tileSignature(workingCopies.fileFor(projectId, candidate.id))
                } catch (ce: CancellationException) {
                    throw ce
                } catch (t: Throwable) {
                    markUnavailable(projectId, candidate.id)
                    emitIfCurrent(
                        myToken,
                        GenerationState.Failed(projectId, previous, GenerationError.MaterialUnreadable(candidate.id)),
                    )
                    return@onWork
                }
                tileIds.add(candidate.id)
                tileColors.add(signature)
            }

            // 4. MATCHING.
            currentCoroutineContext().ensureActive()
            if (!emitIfCurrent(myToken, GenerationState.Generating(projectId, previous, GenerationStage.MATCHING))) {
                return@onWork
            }
            val assignment = MosaicMatcher.assign(targets, tileIds.indices.map { tileIds[it] to tileColors[it] })
            currentCoroutineContext().ensureActive()

            // 5. BUILDING_PLAN.
            if (!emitIfCurrent(myToken, GenerationState.Generating(projectId, previous, GenerationStage.BUILDING_PLAN))) {
                return@onWork
            }
            val candidateRefs = candidates.map { PhotoRef(it.id, it.width ?: 1, it.height ?: 1) }
            val mainRef = PhotoRef(main.id, main.width ?: 1, main.height ?: 1)
            val plan = RenderPlanBuilder.mosaicWithAssignment(
                projectId,
                settings.frame,
                settings.density,
                mainRef,
                settings.mainFocalX,
                settings.mainFocalY,
                candidateRefs,
                assignment,
            )
            currentCoroutineContext().ensureActive()
            completeIfCurrent(myToken, plan)
        }
    }

    /**
     * Structure-aware mosaic path used by the production analyzer. Legacy test analyzers only implement
     * [MaterialAnalyzer], so the frozen v1 pipeline above stays reachable and unchanged.
     */
    private suspend fun runPerceptualMosaic(
        projectId: String,
        settings: com.faketoys.photomosaic.contract.ProjectSettings,
        main: PhotoRecord,
        candidates: List<PhotoRecord>,
        analyzer: PerceptualMaterialAnalyzer,
        myToken: Long,
        previous: RenderPlan?,
    ) {
        val aspect = frameAspect(settings.frame)
        val grid = PerceptualMosaic.planGrid(candidates.size, settings.frame, settings.density)
        val cellAspect = (aspect * grid.rows) / grid.cols
        val targets: List<RegionAppearance> = try {
            analyzer.perceptualMainCells(
                workingCopies.fileFor(projectId, main.id),
                aspect,
                settings.mainFocalX,
                settings.mainFocalY,
                grid.cols,
                grid.rows,
            )
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            markUnavailable(projectId, main.id)
            emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.MaterialUnreadable(main.id)))
            return
        }
        currentCoroutineContext().ensureActive()
        if (!isCurrent(myToken)) return
        if (targets.size != grid.cells) {
            emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.Internal("generation_failed")))
            return
        }
        val tileAppearances = ArrayList<RegionAppearance>(candidates.size)
        for (candidate in candidates) {
            currentCoroutineContext().ensureActive()
            if (!isCurrent(myToken)) return
            val appearance = try {
                analyzer.perceptualTileAppearance(
                    workingCopies.fileFor(projectId, candidate.id),
                    candidate.width ?: 1,
                    candidate.height ?: 1,
                    cellAspect,
                )
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                markUnavailable(projectId, candidate.id)
                emitIfCurrent(myToken, GenerationState.Failed(projectId, previous, GenerationError.MaterialUnreadable(candidate.id)))
                return
            }
            tileAppearances.add(appearance)
        }
        currentCoroutineContext().ensureActive()
        if (!emitIfCurrent(myToken, GenerationState.Generating(projectId, previous, GenerationStage.MATCHING))) return
        val assignment = PerceptualMosaic.assignForGrid(targets, tileAppearances, grid)
        currentCoroutineContext().ensureActive()
        if (!emitIfCurrent(myToken, GenerationState.Generating(projectId, previous, GenerationStage.BUILDING_PLAN))) return
        val candidateRefs = candidates.map { PhotoRef(it.id, it.width ?: 1, it.height ?: 1) }
        val mainRef = PhotoRef(main.id, main.width ?: 1, main.height ?: 1)
        val plan = PerceptualMosaic.buildPlan(
            projectId,
            settings.frame,
            settings.density,
            mainRef,
            settings.mainFocalX,
            settings.mainFocalY,
            candidateRefs,
            targets,
            assignment,
            grid,
        )
        currentCoroutineContext().ensureActive()
        completeIfCurrent(myToken, plan)
    }

    // ---------------------------------------------------------------- helpers

    private suspend fun <T> onWork(block: suspend () -> T): T {
        val ctx: CoroutineContext? = env.workContext
        return if (ctx != null) withContext(ctx) { block() } else block()
    }

    private fun isCurrent(myToken: Long): Boolean = synchronized(lock) { myToken == token }

    private fun emitIfCurrent(myToken: Long, newState: GenerationState): Boolean = synchronized(lock) {
        if (myToken != token) return false
        mutableState.value = newState
        if (newState is GenerationState.Ready) lastPlan = newState.plan
        if (newState !is GenerationState.Generating) runJob = null
        true
    }

    private fun completeIfCurrent(myToken: Long, plan: RenderPlan) {
        synchronized(lock) {
            if (myToken != token) return
            lastPlan = plan
            runJob = null
            mutableState.value = GenerationState.Ready(plan)
        }
    }

    private suspend fun markUnavailable(projectId: String, photoId: String) {
        try {
            projects.markPhotoUnavailable(projectId, photoId, PhotoFailureReason.INTERNAL_COPY_MISSING)
        } catch (ce: CancellationException) {
            throw ce
        } catch (_: Throwable) {
            // Marking is best effort; generation still reports MaterialUnreadable(photoId).
        }
    }

    private fun fingerprintOf(project: ProjectRecord, orderedPhotos: List<PhotoRecord>): String {
        val s = project.settings
        val sb = StringBuilder(96)
        sb.append(project.id).append('|').append(project.mode.name).append('|')
        sb.append(s.frame.name).append(',').append(s.density.name).append(',')
            .append(s.mosaicMainPhotoId ?: "-").append(',')
            .append(java.lang.Float.toString(s.mainFocalX)).append(',')
            .append(java.lang.Float.toString(s.mainFocalY)).append(',')
            .append(s.wallSpacing.name).append(',').append(s.wallBackground.name).append(',')
            .append(s.wallShuffleSeed?.let { java.lang.Long.toString(it) } ?: "null")
            .append('|')
        for (photo in orderedPhotos) {
            if (photo.state == PhotoState.READY) {
                sb.append(photo.id).append(':').append(photo.orderIndex).append(':')
                    .append(photo.width ?: -1).append('x').append(photo.height ?: -1).append(';')
            }
        }
        return sb.toString()
    }
}
