import kotlin.reflect.KProperty

class Registry {
    inner class Slot<T>(private val default: T) {
        operator fun getValue(thisRef: Registry, prop: KProperty<*>): T = default
    }

    fun <T> slot(default: T) = Slot(default)

    val size by slot(0)
}

fun main() {
    println(Registry().size + 1)
}
