// A companion inside an interface with user-class delegates: a `String` `val` and a `String` `var` through `Named`,
// and an `Int` `var` through `Counter`, read and written from the companion and from `main`. Row 15r44a1a2c6c.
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

interface I {
    companion object {
        val q: String by Named()
        var r: String by Named()
        var c: Int by Counter()
        fun bump(): Int {
            c = c + 1
            r = r + "!"
            return c
        }
    }
}

fun main() {
    println(I.q)
    I.r = "x"
    println(I.r)
    println(I.bump())
    println(I.bump())
    println(I.c)
}
