class Settings(private val values: MutableMap<String, String>) {
    var theme: String by MapDelegate(values, "theme", "light")
    var volume: Int by MapDelegate(values, "volume", 5)
}

class MapDelegate<T>(
    private val store: MutableMap<String, String>,
    private val key: String,
    private val default: T
) {
    @Suppress("UNCHECKED_CAST")
    operator fun getValue(thisRef: Any?, property: Any?): T {
        val raw = store[key] ?: return default
        return when (default) {
            is Int -> raw.toInt() as T
            else -> raw as T
        }
    }

    operator fun setValue(thisRef: Any?, property: Any?, value: T) {
        store[key] = value.toString()
    }
}

fun main() {
    val store = mutableMapOf<String, String>()
    val settings = Settings(store)
    println(settings.theme)
    println(settings.volume)
    settings.theme = "dark"
    settings.volume = settings.volume + 2
    println(store.toSortedMap())
}
