package com.faketoys.photomosaic.contract

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import java.io.File

// Frozen v1.0 public contract. See docs/work/photomosaic/engineering-contract.md sections 4.3-4.4.

interface ProjectRepository {
    fun observeProjects(): Flow<List<ProjectSummary>>
    fun observeProject(projectId: String): Flow<ProjectRecord?>
    fun observePhotos(projectId: String): Flow<List<PhotoRecord>>   // orderIndex 升序
    suspend fun getProject(projectId: String): ProjectRecord?
    suspend fun getPhotos(projectId: String): List<PhotoRecord>
    suspend fun createProject(mode: ProjectMode): ProjectRecord
    suspend fun renameProject(projectId: String, name: String)
    suspend fun updateSettings(projectId: String, transform: (ProjectSettings) -> ProjectSettings): ProjectRecord?
    suspend fun setMainPhoto(projectId: String, photoId: String?): Boolean   // 校验属于项目且 READY；null 清除
    suspend fun markPhotoUnavailable(projectId: String, photoId: String, reason: PhotoFailureReason = PhotoFailureReason.INTERNAL_COPY_MISSING)
    suspend fun deleteProject(projectId: String)
    suspend fun deleteAllLocalData()
}

interface SettingsRepository {
    val settings: Flow<AppSettings>
    suspend fun setOnboardingSeen(seen: Boolean)
    suspend fun setThemeMode(mode: ThemeMode)
    suspend fun setLastExportTier(tier: ExportTier)
    suspend fun clear()
}

interface WorkingCopyStore {
    fun projectDir(projectId: String): File
    fun fileFor(projectId: String, photoId: String): File           // <noBackupFilesDir>/working/<projectId>/<photoId>.jpg
    suspend fun deletePhoto(projectId: String, photoId: String)
    suspend fun deleteProject(projectId: String)
}

interface DeviceProfileProvider {
    fun current(): DeviceProfile
}

data class ImportFailure(val sourceUri: String, val reason: PhotoFailureReason)

data class ImportBatchResult(
    val projectId: String,
    val receivedCount: Int,
    val acceptedCount: Int,
    val readyCount: Int,
    val failedCount: Int,
    val duplicateCount: Int,
    val overQuotaCount: Int,
    val cancelledCount: Int,
    val failures: List<ImportFailure>,
    val busyRejected: Boolean = false
)
// 不变量：received = accepted + duplicate + overQuota；accepted = ready + failed + cancelled（非 busy 时）。

sealed interface ImportState {
    data object Idle : ImportState
    data class Running(val projectId: String, val total: Int, val processed: Int, val currentPhotoId: String?) : ImportState
    data class Finished(val result: ImportBatchResult) : ImportState
}

interface ImportCoordinator {
    val state: StateFlow<ImportState>
    fun nextBatchLimit(remaining: Int): Int                 // max(1, min(remaining, platformMax))
    fun startImport(projectId: String, sourceUris: List<String>): Boolean   // 应用作用域启动；忙/空列表返回 false
    fun cancelImport()
    fun clearTerminalState()                                // Finished -> Idle
    suspend fun retryUnavailable(projectId: String, photoId: String): Boolean
    suspend fun removePhotos(projectId: String, photoIds: List<String>)
    suspend fun removeUnavailable(projectId: String)
    suspend fun clearPhotos(projectId: String)
    suspend fun recoverOnStartup()                          // 清 IMPORTING 行/半成品/孤儿文件
}
