package com.faketoys.photomosaic.ui.image

import android.content.Context
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import okio.Path.Companion.toOkioPath
import java.io.File

/**
 * App-wide Coil loader for local photographs only.
 * - Decodes exclusively from local working-copy files (and in-memory placeholders while importing).
 * - Network access is disabled at the loader level: no http(s) fetchers are registered.
 * - Memory cache is bounded; disk cache lives in the app cache directory.
 */
object ImageLoaderFactory {
    private const val MEMORY_CACHE_BYTES = 32L * 1024L * 1024L
    private const val DISK_CACHE_BYTES = 128L * 1024L * 1024L

    fun diskCacheDir(context: Context): File = File(context.cacheDir, "image_cache")

    fun build(context: Context): ImageLoader {
        val app = context.applicationContext
        return ImageLoader.Builder(app)
            .memoryCache {
                MemoryCache.Builder()
                    .maxSizeBytes(MEMORY_CACHE_BYTES)
                    .build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(diskCacheDir(app).toOkioPath())
                    .maxSizeBytes(DISK_CACHE_BYTES)
                    .build()
            }
            .build()
    }

    fun install(context: Context) {
        val app = context.applicationContext
        SingletonImageLoader.setSafe { app -> build(app) }
    }

    /** Drops cached bitmaps; used when the user clears all local application data. */
    fun clearCaches(context: Context) {
        val app = context.applicationContext
        runCatching {
            val loader = SingletonImageLoader.get(app)
            loader.memoryCache?.clear()
            loader.diskCache?.clear()
        }
    }
}
