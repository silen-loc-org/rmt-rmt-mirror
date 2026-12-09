// Sweep of row 15u35j1b1 (refused): a `for` over an Iterator class that inherits its `hasNext` and `next`.
open class Base : Iterator<Int> {
    var n = 0
    override fun hasNext() = n < 3
    override fun next(): Int = n++
}

class Sub : Base()

fun main() {
    for (i in Sub()) println(i)
}
