package id.banksal.player

import android.app.Application
import id.banksal.player.core.BanksalNativeBridge

class BanksalApp : Application() {
    override fun onCreate() {
        super.onCreate()
        // Inisialisasi Rust Core + ndk_context sejak awal proses aplikasi
        BanksalNativeBridge.init(this)
    }
}
