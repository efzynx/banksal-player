package id.banksal.player

import android.app.Application
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.CrashLogStore

class BanksalApp : Application() {
    override fun onCreate() {
        super.onCreate()
        // Inisialisasi Rust Core + ndk_context sejak awal proses aplikasi
        BanksalNativeBridge.init(this)
        CrashLogStore.install(this)
    }
}
