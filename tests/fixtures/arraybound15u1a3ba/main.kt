// `Array(3, bx::f)` with `var bx` captured by a lambda: the `Ref` cell's `element` is read once, after the array is
// created, into a temporary (`aload_0; getfield element; checkcast Box; astore 3`), and the loop reads the temporary.
// Derived from kotlinc output (probe `a2`, and a `var` read directly in its own function, probe `p3`).
class Box(val k: Int) {
    fun f(i: Int): Int = i + k
}

fun captured(): Int {
    var bx = Box(4)
    val run = { Array(3, bx::f) }
    val a = run()
    return a[2]
}

fun direct(): Int {
    var bx = Box(5)
    val run = { bx.k }
    val a = Array(3, bx::f)
    return a[1] + run()
}

fun main() {
    println(captured())
    println(direct())
}
