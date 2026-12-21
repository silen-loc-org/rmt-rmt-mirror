import java.util.ArrayDeque

fun f(tok: String, a: Long, b: Long): Long {
    val st = ArrayDeque<Long>()
    st.push(when (tok) { "+" -> a + b; else -> { var r = 1L; repeat(b.toInt()) { r *= a }; r } })
    return st.pop()
}

fun main() {
    println(f("+", 3L, 4L))
    println(f("^", 3L, 4L))
}
