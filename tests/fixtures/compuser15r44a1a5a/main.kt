// A class with a companion object that has user-class delegates: an `Int` `var` through `Counter` and a
// `String` `val` through `Named`, read and written from the companion and from `main`. Row 15r44a1a5a.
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
        val s: String by Named()
        fun bump(): Int {
            y = y + 1
            return y
        }
    }
}

fun main() {
    println(Comp.s)
    Comp.y = 4
    println(Comp.y)
    println(Comp.bump())
}
