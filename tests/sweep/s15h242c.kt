import java.util.ArrayDeque

// Row 15h242c: a `when` value with a branch that declares a captured `var` (inlined `repeat`), pushed onto a
// deque under a spilled receiver. The spill slots come before the captured `var`s.
fun pushLong(st: ArrayDeque<Long>, tok: String, a: Long, b: Long) {
    st.push(when (tok) { "+" -> a + b; else -> { var r = 1L; repeat(b.toInt()) { r *= a }; r } })
}

fun pushInt(st: ArrayDeque<Int>, tok: String, a: Int, b: Int): Int {
    st.push(when (tok) { "+" -> a + b; else -> { var r = 1; repeat(b) { r *= a }; r } })
    return st.pop()
}

fun pushDouble(st: ArrayDeque<Double>, tok: String, a: Double, b: Int) {
    st.push(when (tok) { "+" -> a + b; else -> { var r = 1.0; repeat(b) { r *= a }; r } })
}

fun main() {
    val st = ArrayDeque<Long>()
    pushLong(st, "+", 3L, 4L)
    pushLong(st, "^", 3L, 4L)
    println(st.pop())
    println(st.pop())
    println(pushInt(ArrayDeque(), "^", 2, 10))
    val ds = ArrayDeque<Double>()
    pushDouble(ds, "^", 1.5, 3)
    println(ds.pop())
}
