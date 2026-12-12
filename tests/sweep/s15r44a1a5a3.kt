// Companion user-class delegates with a `private set`: an `Int` `var` through `Counter` and a `String` `var` through
// `Named` (its `setValue` prints), assigned from the companion's own members and read from `main`. Row 15r44a1a5a3.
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
        var y: Int by Counter()
            private set
        var t: String by Named()
            private set
        fun bump(): Int {
            y = y + 1
            t = t + "!"
            return y
        }
    }
}

fun main() {
    println(Comp.bump())
    println(Comp.t)
    println(Comp.bump())
    println(Comp.y)
}
