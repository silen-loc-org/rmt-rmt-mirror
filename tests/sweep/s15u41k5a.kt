// Constant-valued last statements of `Unit` lambdas (observable, forEach) are dropped; a `vetoable` keeps
// its `Boolean` result. Each still runs its other statements.
import kotlin.properties.Delegates

class Cell {
    var v: Int by Delegates.observable(0) { _, o, n ->
        println("old $o")
        1
    }
    var s: String by Delegates.observable("a") { _, o, n ->
        println("s $o")
        "x".length
    }
    var w: Int by Delegates.vetoable(0) { _, o, n ->
        println("veto $o")
        n < 5
    }
}

fun each(xs: List<Int>) {
    xs.forEach {
        println("each $it")
        7
    }
}

fun main() {
    val c = Cell()
    c.v = 3
    c.s = "b"
    c.w = 2
    c.w = 9
    println(c.v)
    println(c.w)
    each(listOf(1, 2))
}
