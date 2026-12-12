// A class with a companion whose properties are delegated to user classes: an `Int` `var` through `Counter`,
// a `String` `var` through `Named` (with `setValue`) and a `String` `val` through `Named`, read and written from
// the companion's members and from `main`. Row 15r44a1a5a.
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
        var t: String by Named()
        val s: String by Named()
        fun bump(): Int {
            y = y + 1
            t = t + "!"
            return y
        }
    }
}

fun main() {
    println(Comp.s)
    Comp.y = 4
    println(Comp.y)
    println(Comp.bump())
    Comp.t = "x"
    println(Comp.t)
    println(Comp.bump())
}
