// An `arrayOf(3)` passed to a parameter of `Array<out Number>` is cast to that array type (`checkcast
// [Ljava/lang/Number;`) before the call, as kotlinc writes it; rmt passes it without the cast (row 15u35m2e).
class Holder {
    var outs: Array<out Number> = arrayOf(2)
}

fun main() {
    val h = Holder()
    h.outs = arrayOf(3)
    println(h.outs.size)
}
