// `Array(3, f)` with a `var` function value captured by a lambda: the `Ref` cell's `element` is read once, after the array
// is created, into a temporary (`aload_0; getfield element; checkcast Function1; astore 3`), and the loop reads the
// temporary. Derived from kotlinc output (probe `s1`, and a captured `var` read in its own function).
fun sq(i: Int): Int = i * i

fun captured(): Int {
    var f: (Int) -> Int = ::sq
    val run = { Array(3, f) }
    val a = run()
    return a[2]
}

fun direct(): Int {
    var f: (Int) -> Int = ::sq
    val run = { f(1) }
    val a = Array(3, f)
    return a[2] + run()
}

fun main() {
    println(captured())
    println(direct())
}
