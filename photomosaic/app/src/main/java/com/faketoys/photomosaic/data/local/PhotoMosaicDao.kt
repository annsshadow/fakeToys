package com.faketoys.photomosaic.data.local

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import androidx.room.Transaction
import androidx.room.Update
import kotlinx.coroutines.flow.Flow

@Dao
interface PhotoMosaicDao {
    @Transaction
    @Query("SELECT * FROM projects ORDER BY updatedAtMillis DESC")
    fun observeProjectsWithPhotos(): Flow<List<ProjectWithPhotos>>

    @Query("SELECT * FROM projects WHERE id = :projectId")
    fun observeProject(projectId: String): Flow<ProjectEntity?>

    @Query("SELECT * FROM photos WHERE projectId = :projectId ORDER BY orderIndex ASC")
    fun observePhotos(projectId: String): Flow<List<PhotoEntity>>

    @Query("SELECT * FROM projects WHERE id = :projectId")
    suspend fun getProject(projectId: String): ProjectEntity?

    @Query("SELECT * FROM projects ORDER BY updatedAtMillis DESC")
    suspend fun getProjects(): List<ProjectEntity>

    @Query("SELECT * FROM photos WHERE projectId = :projectId ORDER BY orderIndex ASC")
    suspend fun getPhotos(projectId: String): List<PhotoEntity>

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertProject(project: ProjectEntity)

    @Update
    suspend fun updateProject(project: ProjectEntity): Int

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertPhoto(photo: PhotoEntity)

    @Update
    suspend fun updatePhoto(photo: PhotoEntity): Int

    @Query("UPDATE projects SET name = :name, updatedAtMillis = :updatedAtMillis WHERE id = :projectId")
    suspend fun renameProject(projectId: String, name: String, updatedAtMillis: Long): Int

    @Query(
        "UPDATE photos SET state = 'READY', width = :width, height = :height, failureReason = NULL, " +
            "updatedAtMillis = :updatedAtMillis WHERE id = :photoId AND projectId = :projectId AND state = 'IMPORTING'",
    )
    suspend fun markImportingPhotoReady(
        projectId: String,
        photoId: String,
        width: Int,
        height: Int,
        updatedAtMillis: Long,
    ): Int

    @Query(
        "UPDATE photos SET state = 'READY', width = :width, height = :height, failureReason = NULL, " +
            "updatedAtMillis = :updatedAtMillis WHERE id = :photoId AND projectId = :projectId AND state = 'UNAVAILABLE'",
    )
    suspend fun retryMarkPhotoReady(
        projectId: String,
        photoId: String,
        width: Int,
        height: Int,
        updatedAtMillis: Long,
    ): Int

    @Query("DELETE FROM photos WHERE id = :photoId AND projectId = :projectId")
    suspend fun deletePhotoRow(projectId: String, photoId: String): Int

    @Query("DELETE FROM photos WHERE id = :photoId AND projectId = :projectId AND state = 'IMPORTING'")
    suspend fun deleteImportingPhotoRow(projectId: String, photoId: String): Int

    @Query("DELETE FROM photos WHERE projectId = :projectId")
    suspend fun deletePhotosByProject(projectId: String): Int

    @Query("DELETE FROM projects WHERE id = :projectId")
    suspend fun deleteProject(projectId: String): Int
}
