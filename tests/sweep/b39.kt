// Interface properties with getters, a lazy property, a delegated property, and a map-backed property.
interface Measurable {
    val unit: String
    val raw: Int
    val display: String
        get() = "$raw$unit"
}

class Meter(override val raw: Int) : Measurable {
    override val unit: String = "m"
}

class Scaled(private val base: Measurable, private val factor: Int) : Measurable by base {
    override val raw: Int get() = base.raw * factor
}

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

class Report(private val rows: List<Int>) {
    val total: Int by lazy {
        println("summing ${rows.size} rows")
        rows.sum()
    }

    val average: Double
        get() = if (rows.isEmpty()) 0.0 else total.toDouble() / rows.size
}

fun main() {
    val m = Meter(12)
    println(m.display)
    val s = Scaled(m, 3)
    println(s.display)
    println(s.unit + s.raw)

    val all: List<Measurable> = listOf(m, s, Meter(0))
    println(all.map { it.display })
    println(all.sumOf { it.raw })

    val store = mutableMapOf<String, String>()
    val settings = Settings(store)
    println(settings.theme)
    println(settings.volume)
    settings.theme = "dark"
    settings.volume = settings.volume + 2
    println(store.toSortedMap())
    println(settings.volume * 10)

    val r = Report(listOf(4, 6, 8))
    println("created")
    println(r.total)
    println(r.total)
    println(r.average)
    println(Report(emptyList()).average)
    println(Report(listOf(1)).total)
}
