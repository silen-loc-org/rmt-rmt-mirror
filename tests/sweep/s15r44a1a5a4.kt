// A class's companion mixing user-class delegates with `lazy` and `Delegates.observable`: a `lazy` `val` between two
// user delegates, an `Int` `var` through `Counter`, a `String` `var` through `Named` (its `setValue` prints) and an
// `observable` `var`. Read and written from the companion's `bump` and from `main`. Row 15r44a1a5a4.
import kotlin.properties.Delegates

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
        val s: String by lazy { "lz" }
        var t: String by Named()
        var o: Int by Delegates.observable(5) { _, old, new -> println("obs $old $new") }
        fun bump(): Int {
            y = y + 1
            t = t + "!"
            o = o + 1
            return y
        }
    }
}

fun main() {
    println(Comp.s)
    println(Comp.bump())
    println(Comp.t)
    println(Comp.o)
    Comp.o = 9
    println(Comp.bump())
}
