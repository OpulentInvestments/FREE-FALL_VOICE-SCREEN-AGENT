package run.freefall.android

import android.content.Context

class FreefallConfigStore(context: Context) {
    private val prefs = context.getSharedPreferences("freefall_config", Context.MODE_PRIVATE)

    var mode: AgentMode
        get() = if (prefs.getString("mode", "STANDALONE") == "BRAIN_WS") AgentMode.BRAIN_WS else AgentMode.STANDALONE
        set(value) = prefs.edit().putString("mode", value.name).apply()

    var preset: ProviderPreset
        get() = runCatching {
            ProviderPreset.valueOf(prefs.getString("preset", ProviderPreset.NVIDIA.name)!!)
        }.getOrDefault(ProviderPreset.NVIDIA)
        set(value) = prefs.edit().putString("preset", value.name).apply()

    var endpointUrl: String
        get() = prefs.getString("endpoint_url", ProviderPreset.NVIDIA.defaultUrl).orEmpty()
        set(value) = prefs.edit().putString("endpoint_url", value.trim()).apply()

    var apiKey: String
        get() = prefs.getString("api_key", "").orEmpty()
        set(value) = prefs.edit().putString("api_key", value.trim()).apply()

    var modelId: String
        get() = prefs.getString("model_id", ProviderPreset.NVIDIA.defaultModel).orEmpty()
        set(value) = prefs.edit().putString("model_id", value.trim()).apply()

    var brainWsUrl: String
        get() = prefs.getString("brain_ws_url", "ws://127.0.0.1:8765/v1/session").orEmpty()
        set(value) = prefs.edit().putString("brain_ws_url", value.trim()).apply()

    var allowDrive: Boolean
        get() = prefs.getBoolean("allow_drive", true)
        set(value) = prefs.edit().putBoolean("allow_drive", value).apply()
}
