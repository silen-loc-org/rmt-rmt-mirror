// Row 15u36w: a function value's call that ends a `Unit` lambda inlined by `repeat` is discarded: its erased
// `Object` is popped, not unboxed (`checkcast Number; intValue; pop` is wrong). Derived from kotlinc output.
var t = 0

fun tick(by: Int): Int {
    t += by
    return t
}

fun main() {
    val step = { tick(2) }
    repeat(2) { step() }
    println(t)
}
