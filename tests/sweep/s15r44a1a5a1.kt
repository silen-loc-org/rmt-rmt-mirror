// A companion's `private` user-class delegates: an `Int` `var` through `Counter` and a `String` `var` through
// `Named` (with a `setValue` that prints), read and written from the companion's own `bump`, and a `private val`
// through `Named` read from `bump`. Row 15r44a1a5a1.
class Named {
    private var stored: String = "init"
    operator fun getValue(thisRef: Any?, property: Any?): String = "named:" + stored
    operator fun setValue(thisRef: Any?, property: Any?, value: String) {
        println("set " + value)
        stored = value
    }
}

class Counter {
    private var n: Int = 0
    operator fun getValue(thisRef: Any?, property: Any?): Int = n
    operator fun setValue(thisRef: Any?, property: Any?, value: Int) {
        n = value
    }
}

class Comp {
    companion object {
        private var y: Int by Counter()
        private var t: String by Named()
        private val s: String by Named()
        fun bump(): Int {
            y = y + 1
            t = t + "!"
            println(s)
            return y
        }
        fun show(): String = t
    }
}

fun main() {
    println(Comp.bump())
    println(Comp.bump())
    println(Comp.show())
}
