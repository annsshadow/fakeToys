package com.faketoys.photomosaic.data.local

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase

@Database(
    entities = [ProjectEntity::class, PhotoEntity::class],
    version = 1,
    exportSchema = true,
)
abstract class PhotoMosaicDatabase : RoomDatabase() {
    abstract fun photoMosaicDao(): PhotoMosaicDao

    companion object {
        const val DATABASE_NAME = "photomosaic.db"

        /** No destructive migration: schema changes require a real migration under change control. */
        fun create(context: Context): PhotoMosaicDatabase =
            Room.databaseBuilder(
                context.applicationContext,
                PhotoMosaicDatabase::class.java,
                DATABASE_NAME,
            ).build()
    }
}
