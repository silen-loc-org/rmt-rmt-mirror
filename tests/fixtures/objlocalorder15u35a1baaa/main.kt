import kotlin.properties.Delegates

object O {
    var first by Delegates.observable(1) { _, old, new -> println("first $old $new") }

    fun f() {
        var y by Delegates.observable(0) { _, old, new -> println("y $old $new") }
        y = 3
        println(y)
    }

    var second by Delegates.vetoable(2) { _, _, new -> new >= 0 }

    fun g(): Int {
        val lz by lazy { 7 }
        var w by Delegates.vetoable(5) { _, old, new -> println("w $old $new"); new > 0 }
        w = -1
        w = 9
        return w + lz
    }
}

fun main() {
    O.f()
    O.first = 4
    O.second = -3
    println(O.g())
    println(O.first)
    println(O.second)
}
