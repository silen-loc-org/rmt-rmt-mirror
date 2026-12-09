// Private, public and open user-delegated properties (row 15r44a1a6): a private `var` and `val` read and
// written from the class, an open `var` read and written from outside, and a `lazy` beside them.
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
    val area: Int by lazy { 42 }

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
    println(s.area)
    val b = Box()
    b.capacity = 2
    println(b.capacity)
}
