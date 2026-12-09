// Sweep of row 15u35m2e: an array argument of another array class is cast to the parameter's array class
// (`arrayOf(3)` for `Array<out Number>`), in a call, a constructor and a setter.
class Holder(val o: Array<out Number>) {
    var outs: Array<out Number> = arrayOf(2)
}

fun takeNum(a: Array<out Number>): Int = a.size

fun main() {
    val local: Array<Int> = arrayOf(4)
    println(takeNum(local))
    println(takeNum(arrayOf(1, 2)))
    val h = Holder(local)
    h.outs = arrayOf(3)
    h.outs = local
    println(h.o.size + h.outs.size)
}
