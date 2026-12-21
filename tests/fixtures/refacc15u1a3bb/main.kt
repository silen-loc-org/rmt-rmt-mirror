// `Array(3, Box(4)::f)` in a nested class `Box.Inner`, with `f` a private member of `Box`: kotlinc calls the synthetic
// accessor `static int access$f(Box, int)` of `Box`. The receiver is copied once into a temporary before the loop, as
// for a computed receiver. A stable local or parameter receiver is read in place. Derived from kotlinc output (probes
// `a3`, `s1`); the unbound `Box::f` is a reference class whose `invoke` calls the same accessor (probe `u1`).
class Box(val k: Int) {
    private fun f(i: Int): Int = i + k

    fun unbound(): (Box, Int) -> Int = Box::f

    // The same class's own private member on a computed receiver: `invokespecial f` on the temporary (no accessor).
    fun own(): Array<Int> = Array(3, Box(4)::f)

    class Inner {
        fun computed(): Array<Int> = Array(3, Box(4)::f)

        fun param(b: Box): Array<Int> = Array(3, b::f)

        fun local(): Array<Int> {
            val r = Box(4)
            return Array(3, r::f)
        }

        fun unboundInner(): (Box, Int) -> Int = Box::f
    }
}

fun main() {
    println(Box(1).own().joinToString())
    println(Box.Inner().computed().joinToString())
    println(Box.Inner().param(Box(2)).joinToString())
    println(Box.Inner().local().joinToString())
    println(Box(1).unbound()(Box(5), 2))
    println(Box.Inner().unboundInner()(Box(6), 3))
}
