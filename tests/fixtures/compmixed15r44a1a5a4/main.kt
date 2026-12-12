// A class's companion mixing a user-class delegate (an `Int` `var` through `Counter`, a `String` `val` through
// `Named`) with a `lazy` property, read and written from the companion's `bump` and from `main`. Row 15r44a1a5a4.
class Named {
    operator fun getValue(thisRef: Any?, property: Any?): String = "named"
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
        val q: String by Named()
        fun bump(): Int {
            y = y + 1
            return y
        }
    }
}

fun main() {
    println(Comp.s)
    println(Comp.q)
    println(Comp.bump())
}
