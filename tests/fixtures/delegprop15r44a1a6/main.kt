// A user-delegated property that is private (its accessors are private, called from the class), or open
// (public accessors that are not final). Row 15r44a1a6.
import kotlin.reflect.KProperty

class Counter {
    private var calls = 0
    operator fun getValue(thisRef: Any?, property: KProperty<*>): Int {
        calls++
        return calls * 10
    }
    operator fun setValue(thisRef: Any?, property: KProperty<*>, value: Int) {
        calls = value
    }
}

class Tag(private val label: String) {
    operator fun getValue(thisRef: Any?, property: KProperty<*>): String = label + property.name
}

class Shape {
    private var size: Int by Counter()
    private val tag: String by Tag("t-")
    open var weight: Int by Counter()

    fun grow(): Int {
        size = size + 1
        return size
    }

    fun name(): String = tag
}

open class Box {
    open var capacity: Int by Counter()
}

fun main() {
    val s = Shape()
    println(s.grow())
    println(s.grow())
    println(s.name())
    s.weight = 4
    println(s.weight)
    val b = Box()
    b.capacity = 2
    println(b.capacity)
}
