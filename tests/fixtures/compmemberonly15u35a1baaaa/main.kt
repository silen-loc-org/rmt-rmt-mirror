import kotlin.properties.Delegates

class C {
    companion object {
        fun g() = 4
    }
    fun f() {
        var y by Delegates.observable(0) { _, o, n -> println("y $o $n") }
        y = 2
    }
}

fun main() {
    C().f()
    println(C.g())
}
