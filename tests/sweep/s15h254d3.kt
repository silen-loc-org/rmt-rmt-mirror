import kotlin.reflect.KProperty

val events = mutableListOf<String>()

class Store<T>(private var value: T, private val tag: String) {
    operator fun provideDelegate(thisRef: Any?, prop: KProperty<*>): Store<T> {
        events += "provide $tag ${prop.name}"
        return this
    }

    operator fun getValue(thisRef: Any?, prop: KProperty<*>): T {
        events += "get $tag ${prop.name}"
        return value
    }

    operator fun setValue(thisRef: Any?, prop: KProperty<*>, newValue: T) {
        events += "set $tag ${prop.name}=$newValue"
        value = newValue
    }
}

class Counter(val step: Int) {
    operator fun getValue(thisRef: Any?, prop: KProperty<*>): Int = step * 10
}

operator fun Counter.provideDelegate(thisRef: Any?, prop: KProperty<*>): Counter {
    events += "ext ${prop.name} step=$step"
    return this
}

class Plain(val name: String) {
    operator fun getValue(thisRef: Any?, prop: KProperty<*>): String = name + "/" + prop.name
}

class Owner(seed: Int) {
    var score: Int by Store(seed, "score")
    val label: String by Plain("label")
    val ticks by Counter(3)
    var grade: String = "none"
        set(value) {
            field = value
        }

    fun bump() {
        score += 5
        val inner by Store(1, "inner")
        events += "inner=$inner"
    }
}

object Settings {
    var mode: Int by Store(7, "mode")
    val flag: String by Plain("flag")
}

var topScore: Int by Store(100, "top")
val topCounter by Counter(9)

fun local(): String {
    var counter by Store(0, "local")
    counter += 2
    val text by Plain("text")
    return "$counter $text"
}

fun main() {
    val owner = Owner(4)
    println(owner.score)
    owner.score = 9
    owner.bump()
    println(owner.score)
    println(owner.label)
    println(owner.ticks)
    println(Settings.mode)
    Settings.mode = 8
    println(Settings.mode + Settings.flag.length)
    println(topScore)
    topScore = 101
    println(topScore + topCounter)
    println(local())
    val anon = object {
        val hits: Int by Store(2, "anon")
        val text: String by Plain("anon-text")
    }
    println(anon.hits * 3)
    println(anon.text)
    println(events)
}
