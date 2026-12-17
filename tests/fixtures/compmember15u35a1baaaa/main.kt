import kotlin.properties.Delegates

class C {
    var q by Delegates.observable(0) { _, o, n -> println("q $o $n") }
    companion object {
        fun g() {
            var z by Delegates.vetoable(0) { _, o, n -> n > o }
            z = 3
            println(z)
        }
    }
    fun f() {
        var y by Delegates.observable(0) { _, o, n -> println("y $o $n") }
        y = 2
    }
}

fun main() {
    C().f()
    C.g()
    C().q = 4
}
