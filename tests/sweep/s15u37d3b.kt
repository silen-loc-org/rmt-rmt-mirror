// Captured locals of local classes (row 15u37d3): two captures of one function, a local class of the same
// name in another function, constructed in a loop and in a call argument.
fun sumUp(k: Int, s: String): String {
    class Acc(val start: Int) {
        fun add(): Int = start + k + s.length
        fun twice(): Int = k * 2
    }
    var total = 0
    for (i in 0 until 3) total += Acc(i).add()
    return "$total ${Acc(9).twice()}"
}

fun other(k: Int): Int {
    class Acc(val start: Int) {
        fun add(): Int = start * k
    }
    return Acc(k).add() + Acc(1).add()
}

fun main() {
    println(sumUp(4, "ab"))
    println(other(3))
}
