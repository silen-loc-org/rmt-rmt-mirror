sealed interface Tok {
    data class Num(val v: Long) : Tok
    data class Ident(val name: String) : Tok
    data class Op(val c: Char) : Tok
    data object LParen : Tok
    data object RParen : Tok
}

class Lexer(private val src: String) {
    private var pos = 0

    private fun peek(): Char? = if (pos < src.length) src[pos] else null

    fun tokens(): Pair<List<Tok>, Int> {
        val out = ArrayList<Tok>()
        var errors = 0
        while (true) {
            val c = peek() ?: break
            when (c) {
                in '0'..'9' -> {
                    var v = 0L
                    while (peek()?.isDigit() == true) {
                        v = v * 10 + (peek()!! - '0')
                        pos++
                    }
                    out += Tok.Num(v)
                }
                in 'a'..'z', in 'A'..'Z', '_' -> {
                    val start = pos
                    while (peek()?.let { it.isLetterOrDigit() || it == '_' } == true) pos++
                    out += Tok.Ident(src.substring(start, pos))
                }
                '(' -> {
                    out += Tok.LParen
                    pos++
                }
                ')' -> {
                    out += Tok.RParen
                    pos++
                }
                '+', '-', '*', '/', '%' -> {
                    out += Tok.Op(c)
                    pos++
                }
                ' ', '\t' -> pos++
                else -> {
                    errors++
                    pos++
                }
            }
        }
        return out to errors
    }
}

enum class St { START, IN_WORD, IN_NUM, DONE }

fun shape(src: String): String {
    var st = St.START
    val sb = StringBuilder()
    for (ch in src) {
        st = when (st) {
            St.START -> when (ch) {
                in 'a'..'z' -> {
                    sb.append('w')
                    St.IN_WORD
                }
                in '0'..'9' -> {
                    sb.append('n')
                    St.IN_NUM
                }
                ';' -> St.DONE
                else -> St.START
            }
            St.IN_WORD -> if (ch.isLetterOrDigit()) St.IN_WORD else {
                sb.append('|')
                if (ch == ';') St.DONE else St.START
            }
            St.IN_NUM -> when {
                ch.isDigit() -> St.IN_NUM
                ch == ';' -> St.DONE
                else -> {
                    sb.append('|')
                    St.START
                }
            }
            St.DONE -> St.DONE
        }
    }
    return sb.toString() + ":" + st.name
}

fun evalTokens(toks: List<Tok>, env: Map<String, Long>): Long? {
    val out = ArrayList<Long>()
    val ops = ArrayList<Tok>()
    fun prec(c: Char) = if (c == '+' || c == '-') 1 else 2
    fun apply(c: Char): Boolean {
        if (out.size < 2) return false
        val b = out.removeAt(out.size - 1)
        val a = out.removeAt(out.size - 1)
        out += when (c) {
            '+' -> a + b
            '-' -> a - b
            '*' -> a * b
            '/' -> if (b == 0L) return false else a / b
            '%' -> if (b == 0L) return false else a % b
            else -> return false
        }
        return true
    }
    for (t in toks) {
        when (t) {
            is Tok.Num -> out += t.v
            is Tok.Ident -> out += env[t.name] ?: return null
            is Tok.Op -> {
                while (ops.isNotEmpty()) {
                    val top = ops.last()
                    if (top is Tok.Op && prec(top.c) >= prec(t.c)) {
                        ops.removeAt(ops.size - 1)
                        if (!apply(top.c)) return null
                    } else break
                }
                ops += t
            }
            Tok.LParen -> ops += t
            Tok.RParen -> {
                while (true) {
                    val top = ops.removeAt(ops.size - 1)
                    if (top == Tok.LParen) break
                    if (top !is Tok.Op || !apply(top.c)) return null
                }
            }
        }
    }
    while (ops.isNotEmpty()) {
        val top = ops.removeAt(ops.size - 1)
        if (top !is Tok.Op || !apply(top.c)) return null
    }
    return out.singleOrNull()
}

fun main() {
    val srcs = listOf(
        "1 + 2 * 3",
        "(1 + 2) * 3",
        "x * (y - 4) % 7",
        "100 / (z - 5)",
        "q + 1",
        "7 # 2 - 1",
        "((8))",
    )
    val env = mapOf("x" to 6L, "y" to 10L, "z" to 5L)
    for (s in srcs) {
        val (toks, errs) = Lexer(s).tokens()
        val value = evalTokens(toks, env)
        println("${s.padEnd(18)} toks=${toks.size} errs=$errs value=$value")
    }
    println(Lexer("abc_1 9").tokens().first)
    println(shape("ab12;x"))
    println(shape("12 ab c3"))
    println(shape("  ;zz"))
    println(shape("q9q"))
    println(Tok.Op('+') == Tok.Op('+'), )
    println(Tok.Num(4L).copy(v = 9L))
    println(listOf(Tok.LParen, Tok.RParen).map { it.toString() })
}
