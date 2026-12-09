// A class property delegated to a user class with `getValue` and `setValue` (row 15r44a1a, shape 1).
import kotlin.reflect.KProperty

class Trail(private var log: String) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = log
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: String) {
        println("set ${property.name} to $newValue")
        log = newValue
    }
}

class Tally {
    var sum = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int = sum
    operator fun setValue(thisRef: Any?, property: KProperty<*>, newValue: Int) {
        println("tally ${property.name} = $newValue")
        sum = newValue
    }
}

class Fixed {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Long = 7L
}

class Box(seed: Int) {
    var label: String by Trail("start")
    var count: Int by Tally()
    val fixed: Long by Fixed()
    val lazily: String by lazy { "lazy$seed" }
    fun describe(): String = "$label/$count/$fixed/$lazily"
}

fun main() {
    val box = Box(4)
    println(box.describe())
    box.label = "middle"
    box.count = 9
    println(box.label)
    println(box.count + 1)
    println(box.describe())
}
