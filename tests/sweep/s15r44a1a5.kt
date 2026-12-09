// Delegated properties of an `object` (row 15r44a1a5): a user-delegated `var` and a map-delegated `val`
// inside `object Settings`, read and written from `main`, with an ordinary property beside them.
import kotlin.reflect.KProperty

class Ticks {
    private var n = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Long {
        n++
        return n.toLong() * 100L
    }
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Long) {
        n = value.toInt()
    }
}

object Settings {
    var ticks: Long by Ticks()
    val level: Int by mapOf("level" to 3)
    val name = "cfg"
}

fun main() {
    println(Settings.ticks)
    Settings.ticks = 5L
    println(Settings.ticks + Settings.level)
    println(Settings.name)
}
