package run.freefall.android

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.projection.MediaProjectionManager
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {

    private var wsClient: FreefallWsClient? = null
    private var standaloneRunner: StandaloneAgentRunner? = null
    private lateinit var config: FreefallConfigStore
    private lateinit var statusLine: TextView
    private lateinit var logView: TextView
    private lateinit var logScroll: ScrollView

    private val bgColor = Color.parseColor("#121418")
    private val cardColor = Color.parseColor("#1B1E24")
    private val strokeColor = Color.parseColor("#2A2F3A")
    private val accentColor = Color.parseColor("#10B981")
    private val mutedBtnColor = Color.parseColor("#252932")
    private val textPrimary = Color.parseColor("#ECEEF2")
    private val textSecondary = Color.parseColor("#9AA3B2")

    private val captureLauncher =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { res ->
            if (res.resultCode == Activity.RESULT_OK && res.data != null) {
                val svc = Intent(this, ScreenCaptureService::class.java)
                    .putExtra(ScreenCaptureService.EXTRA_RESULT_CODE, res.resultCode)
                    .putExtra(ScreenCaptureService.EXTRA_DATA, res.data)
                startForegroundService(svc)
                appendLog("Screen capture started")
                refreshStatus()
            } else {
                appendLog("Screen capture permission denied")
            }
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        config = FreefallConfigStore(this)

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(bgColor)
            setPadding(36, 32, 36, 36)
        }

        statusLine = TextView(this).apply {
            textSize = 13f
            setTextColor(textSecondary)
            setPadding(0, 0, 0, 20)
        }
        root.addView(statusLine)

        // Mode switcher
        var currentMode = config.mode
        val standaloneBtn = Button(this)
        val brainBtn = Button(this)
        val modeRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(standaloneBtn, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = 12
            })
            addView(brainBtn, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        }
        root.addView(modeRow)

        // Standalone card
        val standaloneCard = makeCard()
        val presetRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val endpointInput = makeInput("Endpoint URL (e.g. https://integrate.api.nvidia.com/v1)", config.endpointUrl)
        val apiKeyInput = makeInput("API Key (optional for PocketPal local)", config.apiKey).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        }
        val modelInput = makeInput("Model ID", config.modelId)
        val browseModelsBtn = makeButton("Browse", mutedBtnColor, textPrimary)

        val presetButtons = ProviderPreset.entries.map { preset ->
            makeButton(preset.label, mutedBtnColor, textPrimary).apply {
                textSize = 11f
                setPadding(12, 16, 12, 16)
                setOnClickListener {
                    config.preset = preset
                    endpointInput.setText(preset.defaultUrl)
                    if (preset.defaultModel.isNotEmpty()) {
                        modelInput.setText(preset.defaultModel)
                    }
                    config.endpointUrl = preset.defaultUrl
                    config.modelId = modelInput.text.toString()
                    appendLog("Preset: ${preset.label}")
                }
            }
        }
        presetButtons.forEachIndexed { idx, btn ->
            presetRow.addView(btn, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                if (idx < presetButtons.lastIndex) marginEnd = 8
            })
        }

        val modelRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(modelInput, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
                marginEnd = 12
            })
            addView(browseModelsBtn, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        }

        browseModelsBtn.setOnClickListener {
            val url = endpointInput.text.toString().trim()
            val key = apiKeyInput.text.toString().trim()
            if (url.isEmpty()) {
                appendLog("Enter Endpoint URL first.")
                return@setOnClickListener
            }
            config.endpointUrl = url
            config.apiKey = key
            browseModelsBtn.isEnabled = false
            appendLog("Fetching models from $url ...")
            Thread {
                try {
                    val models = LlmApiClient().fetchModels(url, key)
                    runOnUiThread {
                        browseModelsBtn.isEnabled = true
                        if (models.isEmpty()) {
                            appendLog("No models returned from endpoint.")
                        } else {
                            showModelPicker(models) { picked ->
                                modelInput.setText(picked)
                                config.modelId = picked
                                appendLog("Selected model: $picked")
                            }
                        }
                    }
                } catch (t: Throwable) {
                    runOnUiThread {
                        browseModelsBtn.isEnabled = true
                        appendLog("Browse failed: ${t.message}")
                    }
                }
            }.start()
        }

        standaloneCard.addView(makeLabel("Provider & Model (No PC Required)"))
        standaloneCard.addView(presetRow)
        standaloneCard.addView(endpointInput)
        standaloneCard.addView(apiKeyInput)
        standaloneCard.addView(modelRow)
        root.addView(standaloneCard)

        // Brain WS card
        val brainCard = makeCard()
        val brainInput = makeInput("Brain WebSocket URL", config.brainWsUrl)
        brainCard.addView(makeLabel("Freefall Brain Session URL"))
        brainCard.addView(brainInput)
        root.addView(brainCard)

        fun applyModeUi(mode: AgentMode) {
            currentMode = mode
            config.mode = mode
            standaloneCard.visibility = if (mode == AgentMode.STANDALONE) View.VISIBLE else View.GONE
            brainCard.visibility = if (mode == AgentMode.BRAIN_WS) View.VISIBLE else View.GONE
            styleButton(
                standaloneBtn,
                "Standalone (On-Device)",
                if (mode == AgentMode.STANDALONE) accentColor else mutedBtnColor,
                if (mode == AgentMode.STANDALONE) Color.BLACK else textPrimary
            )
            styleButton(
                brainBtn,
                "Brain (ws://)",
                if (mode == AgentMode.BRAIN_WS) accentColor else mutedBtnColor,
                if (mode == AgentMode.BRAIN_WS) Color.BLACK else textPrimary
            )
        }
        standaloneBtn.setOnClickListener { applyModeUi(AgentMode.STANDALONE) }
        brainBtn.setOnClickListener { applyModeUi(AgentMode.BRAIN_WS) }
        applyModeUi(currentMode)

        // Task & controls card
        val taskCard = makeCard()
        val taskInput = makeInput("What should Freefall do?", "")
        val driveCheck = CheckBox(this).apply {
            text = "Allow Drive mode (touch & type)"
            isChecked = config.allowDrive
            setTextColor(textPrimary)
            setOnCheckedChangeListener { _, checked -> config.allowDrive = checked }
        }
        val a11yBtn = makeButton("1. Enable Accessibility Service", mutedBtnColor, textPrimary).apply {
            setOnClickListener { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }
        }
        val capBtn = makeButton("2. Start Screen Capture", mutedBtnColor, textPrimary).apply {
            setOnClickListener {
                val mgr = getSystemService(MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
                captureLauncher.launch(mgr.createScreenCaptureIntent())
            }
        }
        val runBtn = makeButton("3. Run Task", accentColor, Color.BLACK)
        val stopBtn = makeButton("Stop", mutedBtnColor, textPrimary)

        val actionRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            addView(runBtn, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 2f).apply {
                marginEnd = 12
            })
            addView(stopBtn, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        }

        runBtn.setOnClickListener {
            val taskText = taskInput.text.toString().trim()
            val allowDrive = driveCheck.isChecked
            config.allowDrive = allowDrive
            wsClient?.stop()
            standaloneRunner?.stop()

            if (currentMode == AgentMode.STANDALONE) {
                val url = endpointInput.text.toString().trim()
                val key = apiKeyInput.text.toString().trim()
                val model = modelInput.text.toString().trim()
                config.endpointUrl = url
                config.apiKey = key
                config.modelId = model
                standaloneRunner = StandaloneAgentRunner(
                    context = applicationContext,
                    endpointUrl = url,
                    apiKey = key,
                    modelId = model,
                    goal = taskText,
                    allowDrive = allowDrive,
                    onLog = { msg -> runOnUiThread { appendLog(msg) } },
                    onStateChange = { active ->
                        runOnUiThread { runBtn.isEnabled = !active }
                    }
                ).also { it.start() }
            } else {
                val wsUrl = brainInput.text.toString().trim()
                config.brainWsUrl = wsUrl
                val modeStr = if (allowDrive) "drive" else "dry-run"
                wsClient = FreefallWsClient(
                    brainUrl = wsUrl,
                    mode = modeStr,
                    allowDrive = allowDrive,
                    taskText = taskText,
                    onLog = { msg -> runOnUiThread { appendLog(msg) } },
                    onConfirm = { summary, reply ->
                        runOnUiThread {
                            AlertDialog.Builder(this@MainActivity)
                                .setTitle("Freefall Confirmation")
                                .setMessage(summary)
                                .setPositiveButton("Allow") { _, _ -> reply(true) }
                                .setNegativeButton("Deny") { _, _ -> reply(false) }
                                .setCancelable(false)
                                .show()
                        }
                    }
                ).also { it.start() }
            }
        }

        stopBtn.setOnClickListener {
            standaloneRunner?.stop()
            wsClient?.stop()
            runBtn.isEnabled = true
        }

        taskCard.addView(taskInput)
        taskCard.addView(driveCheck)
        taskCard.addView(a11yBtn)
        taskCard.addView(capBtn)
        taskCard.addView(actionRow)
        root.addView(taskCard)

        logView = TextView(this).apply {
            setTextColor(textSecondary)
            textSize = 12f
            typeface = Typeface.MONOSPACE
            setPadding(16, 16, 16, 16)
        }
        logScroll = ScrollView(this).apply {
            background = GradientDrawable().apply {
                setColor(cardColor)
                cornerRadius = 20f
                setStroke(2, strokeColor)
            }
            addView(logView)
        }
        root.addView(logScroll, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 460).apply {
            topMargin = 16
        })

        setContentView(ScrollView(this).apply {
            setBackgroundColor(bgColor)
            addView(root)
        })
        refreshStatus()
    }

    override fun onResume() {
        super.onResume()
        refreshStatus()
    }

    private fun refreshStatus() {
        val a11yReady = FreefallAccessibilityService.instance != null
        val capReady = ScreenCaptureService.instance != null
        statusLine.text = "Accessibility: ${if (a11yReady) "Ready" else "Off"}  •  Screen Capture: ${if (capReady) "Ready" else "Off"}"
    }

    private fun showModelPicker(models: List<String>, onPicked: (String) -> Unit) {
        val items = models.toTypedArray()
        AlertDialog.Builder(this)
            .setTitle("Select Model (${models.size})")
            .setItems(items) { _, which -> onPicked(items[which]) }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun makeCard(): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(24, 20, 24, 20)
        background = GradientDrawable().apply {
            setColor(cardColor)
            cornerRadius = 20f
            setStroke(2, strokeColor)
        }
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ).apply { topMargin = 16 }
    }

    private fun makeLabel(text: String): TextView = TextView(this).apply {
        this.text = text
        setTextColor(textSecondary)
        textSize = 12f
        setPadding(0, 0, 0, 8)
    }

    private fun makeInput(hintText: String, initial: String): EditText = EditText(this).apply {
        hint = hintText
        setText(initial)
        setTextColor(textPrimary)
        setHintTextColor(textSecondary)
        textSize = 14f
    }

    private fun makeButton(label: String, bg: Int, fg: Int): Button = Button(this).apply {
        styleButton(this, label, bg, fg)
        layoutParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ).apply { topMargin = 10 }
    }

    private fun styleButton(btn: Button, label: String, bg: Int, fg: Int) {
        btn.text = label
        btn.setTextColor(fg)
        btn.isAllCaps = false
        btn.background = GradientDrawable().apply {
            setColor(bg)
            cornerRadius = 16f
        }
    }

    private fun appendLog(line: String) {
        logView.append("$line\n")
        logScroll.post { logScroll.fullScroll(View.FOCUS_DOWN) }
    }
}
