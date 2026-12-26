package run.freefall.android

import android.content.Context
import android.util.DisplayMetrics
import java.util.concurrent.atomic.AtomicBoolean

class StandaloneAgentRunner(
    private val context: Context,
    private val endpointUrl: String,
    private val apiKey: String,
    private val modelId: String,
    private val goal: String,
    private val allowDrive: Boolean,
    private val onLog: (String) -> Unit,
    private val onStateChange: (Boolean) -> Unit
) {
    private val running = AtomicBoolean(false)
    private val api = LlmApiClient()
    private var worker: Thread? = null

    fun start() {
        if (!running.compareAndSet(false, true)) return
        onStateChange(true)
        worker = Thread {
            runLoop()
        }.apply {
            name = "freefall-standalone-agent"
            start()
        }
    }

    fun stop() {
        if (running.compareAndSet(true, false)) {
            onLog("Stopping standalone agent...")
        }
        worker?.interrupt()
    }

    private fun runLoop() {
        val maxSteps = 30
        val history = mutableListOf<String>()
        try {
            if (goal.isBlank()) {
                onLog("Please enter a task first.")
                return
            }
            if (endpointUrl.isBlank() || modelId.isBlank()) {
                onLog("Please set Endpoint URL and Model ID.")
                return
            }
            val a11y = FreefallAccessibilityService.instance
            if (a11y == null) {
                onLog("Enable Accessibility Service first (step 1).")
                return
            }

            val dm: DisplayMetrics = context.resources.displayMetrics
            val screenW = dm.widthPixels.coerceAtLeast(1)
            val screenH = dm.heightPixels.coerceAtLeast(1)
            onLog("Standalone agent started ($modelId)")
            onLog("Mode: ${if (allowDrive) "Drive (autonomous)" else "Dry-run (plan only)"}")

            for (step in 1..maxSteps) {
                if (!running.get()) break

                val nodes = a11y.dumpUiHints()
                val jpeg = ScreenCaptureService.instance?.captureJpeg()
                onLog("Step $step: observing (${nodes.size} UI nodes${if (jpeg != null) ", screen frame" else ", no capture"})")

                val turn = try {
                    api.decideNextActions(
                        baseUrl = endpointUrl,
                        apiKey = apiKey,
                        model = modelId,
                        goal = goal,
                        step = step,
                        maxSteps = maxSteps,
                        screenWidth = screenW,
                        screenHeight = screenH,
                        nodes = nodes,
                        screenshotJpeg = jpeg,
                        history = history
                    )
                } catch (t: Throwable) {
                    onLog("Model error: ${t.message}")
                    break
                }

                if (turn.thought.isNotEmpty()) {
                    onLog("Thought: ${turn.thought}")
                }

                var finished = false
                for (action in turn.actions) {
                    if (!running.get()) break
                    when (action) {
                        is StandaloneAction.Done -> {
                            onLog("Done: ${action.summary}")
                            finished = true
                            break
                        }
                        is StandaloneAction.Fail -> {
                            onLog("Failed: ${action.reason}")
                            finished = true
                            break
                        }
                        else -> {
                            val desc = describeAction(action)
                            if (!allowDrive) {
                                onLog("[DRY RUN] Would run: $desc")
                                history += "planned: $desc"
                                finished = true
                                break
                            }
                            onLog("Action: $desc")
                            val ok = executeAction(a11y, action, nodes, screenW, screenH)
                            history += "$desc -> ${if (ok) "ok" else "failed"}"
                            Thread.sleep(650)
                        }
                    }
                }
                if (finished) break
                Thread.sleep(750)
            }
        } catch (_: InterruptedException) {
            onLog("Agent stopped.")
        } finally {
            running.set(false)
            onStateChange(false)
        }
    }

    private fun describeAction(action: StandaloneAction): String = when (action) {
        is StandaloneAction.Click -> "click(${action.x.toInt()}, ${action.y.toInt()}${if (action.label.isNotEmpty()) " '${action.label}'" else ""})"
        is StandaloneAction.LongPress -> "long_press(${action.x.toInt()}, ${action.y.toInt()})"
        is StandaloneAction.TypeText -> "type('${action.text}', submit=${action.submit})"
        is StandaloneAction.PressKey -> "key(${action.key})"
        is StandaloneAction.Scroll -> "scroll(${action.direction})"
        is StandaloneAction.Swipe -> "swipe(${action.x1.toInt()},${action.y1.toInt()}->${action.x2.toInt()},${action.y2.toInt()})"
        is StandaloneAction.OpenApp -> "open_app('${action.appName}')"
        is StandaloneAction.Wait -> "wait(${action.ms}ms)"
        is StandaloneAction.Done -> "done(${action.summary})"
        is StandaloneAction.Fail -> "fail(${action.reason})"
    }

    private fun executeAction(
        a11y: FreefallAccessibilityService,
        action: StandaloneAction,
        nodes: List<UiNodeHint>,
        screenW: Int,
        screenH: Int
    ): Boolean = when (action) {
        is StandaloneAction.Click -> a11y.tap(action.x, action.y)
        is StandaloneAction.LongPress -> a11y.longPress(action.x, action.y)
        is StandaloneAction.TypeText -> {
            if (action.targetId != null) {
                nodes.firstOrNull { it.id == action.targetId }?.let {
                    a11y.tap(it.centerX, it.centerY)
                    Thread.sleep(350)
                }
            }
            val typed = a11y.setTextOnFocused(action.text)
            if (typed && action.submit) {
                Thread.sleep(200)
                a11y.globalKey("enter")
            }
            typed
        }
        is StandaloneAction.PressKey -> a11y.globalKey(action.key)
        is StandaloneAction.Scroll -> a11y.scroll(action.direction, screenW, screenH)
        is StandaloneAction.Swipe -> a11y.swipe(action.x1, action.y1, action.x2, action.y2, action.durationMs)
        is StandaloneAction.OpenApp -> {
            val pkg = AppLauncherHelper.resolvePackage(context, action.appName)
            if (pkg != null) {
                a11y.launchPackage(pkg)
            } else {
                onLog("App not found: ${action.appName}")
                false
            }
        }
        is StandaloneAction.Wait -> {
            Thread.sleep(action.ms)
            true
        }
        is StandaloneAction.Done, is StandaloneAction.Fail -> true
    }
}
