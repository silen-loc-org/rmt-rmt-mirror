class Op(val op: Char)

fun apply(op: Op, a: Long, b: Long): Long =
    when (op.op) {
        '+' -> a + b
        '-' -> a - b
        '*' -> a * b
        else -> error("bad op ${op.op}")
    }

fun first(s: String): Int =
    when (s[0]) {
        'a' -> 1
        'b' -> 2
        else -> 0
    }

fun main() {
    println(apply(Op('+'), 2L, 3L))
    println(apply(Op('*'), 2L, 3L))
    println(first("b"))
}
