import java.util.ArrayDeque

fun prec(op: Char): Int = when (op) {
    '+', '-' -> 1
    '*', '/', '%' -> 2
    '^' -> 3
    else -> 0
}

fun toRpn(expr: String): List<String> {
    val out = mutableListOf<String>()
    val ops = ArrayDeque<Char>()
    var i = 0
    while (i < expr.length) {
        val c = expr[i]
        when {
            c == ' ' -> {}
            c.isDigit() -> {
                val start = i
                while (i + 1 < expr.length && expr[i + 1].isDigit()) i++
                out += expr.substring(start, i + 1)
            }
            c == '(' -> ops.push(c)
            c == ')' -> {
                while (ops.peek() != '(') out += ops.pop().toString()
                ops.pop()
            }
            else -> {
                while (ops.isNotEmpty() && ops.peek() != '(' &&
                    (prec(ops.peek()) > prec(c) || (prec(ops.peek()) == prec(c) && c != '^'))
                ) {
                    out += ops.pop().toString()
                }
                ops.push(c)
            }
        }
        i++
    }
    while (ops.isNotEmpty()) out += ops.pop().toString()
    return out
}

fun evalRpn(tokens: List<String>): Long {
    val st = ArrayDeque<Long>()
    for (t in tokens) {
        if (t[0].isDigit()) {
            st.push(t.toLong())
            continue
        }
        val b = st.pop()
        val a = st.pop()
        st.push(
            when (t) {
                "+" -> a + b
                "-" -> a - b
                "*" -> a * b
                "/" -> {
                    if (b == 0L) throw ArithmeticException("divide by zero")
                    a / b
                }
                "%" -> a % b
                "^" -> {
                    var r = 1L
                    repeat(b.toInt()) { r *= a }
                    r
                }
                else -> error("bad token $t")
            }
        )
    }
    return st.pop()
}

fun evaluate(expr: String): Result<Long> = runCatching { evalRpn(toRpn(expr)) }

fun main() {
    val exprs = listOf(
        "3 + 4 * 2",
        "(1 + 2) * (3 + 4)",
        "2 ^ 3 ^ 2",
        "100 / (5 - 5)",
        "7 % 4 + 10",
        "20 - 8 - 4",
        "1 +"
    )
    for (e in exprs) {
        println("$e => ${toRpn(e).joinToString(" ")}")
        val r = evaluate(e)
        r.onSuccess { println("  = $it") }
        r.onFailure { println("  error: ${it.javaClass.simpleName}: ${it.message}") }
    }
    println(evaluate("9 * 9 * 9").getOrDefault(-1))
}
