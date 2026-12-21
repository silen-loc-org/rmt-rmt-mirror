import kotlin.reflect.KProperty

val topLog = mutableListOf<String>()

class Tracker(private val label: String) {
    operator fun provideDelegate(thisRef: Any?, prop: KProperty<*>): Tracker {
        topLog += "provide $label ${prop.name}"
        return this
    }

    operator fun getValue(thisRef: Any?, prop: KProperty<*>): String = "$label:${prop.name}"
}

class Plain(val tag: String) {
    operator fun getValue(thisRef: Any?, prop: KProperty<*>): String = tag + "/" + prop.name
}

operator fun Plain.provideDelegate(thisRef: Any?, prop: KProperty<*>): Plain {
    topLog += "ext ${prop.name}"
    return this
}

class Registry {
    val entries = mutableMapOf<String, Any?>()

    inner class Slot<T>(private val default: T) {
        operator fun provideDelegate(thisRef: Registry, prop: KProperty<*>): Slot<T> {
            entries[prop.name] = default
            return this
        }

        operator fun getValue(thisRef: Registry, prop: KProperty<*>): T = default
    }

    fun <T> slot(default: T) = Slot(default)

    val size by slot(0)
    val member by Tracker("member")
    val ext by Plain("ext")
}

object Config {
    val key by Tracker("object")
}

val topValue by Tracker("top")
val topExt by Plain("topext")

fun local() {
    val loc by Tracker("local")
    println(loc)
}

fun main() {
    val r = Registry()
    println(r.entries)
    println(r.size)
    println(r.member)
    println(r.ext)
    println(topLog)
    println(topValue)
    println(topExt)
    println(Config.key)
    local()
    val anon = object {
        val inner by Tracker("anon")
    }
    println(anon.inner)
    println(topLog)
}
