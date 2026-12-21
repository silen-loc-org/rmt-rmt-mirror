sealed class Token {
    data class Num(val value: Int) : Token()
    data class Op(val symbol: Char) : Token()
    object LParen : Token()
    object RParen : Token()
}

class ParseException(message: String) : Exception(message)

fun tokenize(src: String): List<Token> {
    val out = mutableListOf<Token>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> i++
            c.isDigit() -> {
                var n = 0
                while (i < src.length && src[i].isDigit()) {
                    n = n * 10 + (src[i] - '0')
                    i++
                }
                out.add(Token.Num(n))
            }
            c == '(' -> { out.add(Token.LParen); i++ }
            c == ')' -> { out.add(Token.RParen); i++ }
            c in "+-*/%" -> { out.add(Token.Op(c)); i++ }
            else -> throw ParseException("unexpected '$c' at $i")
        }
    }
    return out
}

class Parser(private val tokens: List<Token>) {
    private var pos = 0

    private fun peek(): Token? = tokens.getOrNull(pos)

    private fun next(): Token {
        val t = peek() ?: throw ParseException("unexpected end")
        pos++
        return t
    }

    fun parse(): Int {
        val v = expr()
        if (pos != tokens.size) throw ParseException("trailing tokens at $pos")
        return v
    }

    private fun expr(): Int {
        var v = term()
        while (true) {
            val t = peek()
            if (t is Token.Op && (t.symbol == '+' || t.symbol == '-')) {
                pos++
                val rhs = term()
                v = if (t.symbol == '+') v + rhs else v - rhs
            } else break
        }
        return v
    }

    private fun term(): Int {
        var v = factor()
        while (true) {
            val t = peek()
            if (t is Token.Op && t.symbol in "*/%") {
                pos++
                val rhs = factor()
                v = when (t.symbol) {
                    '*' -> v * rhs
                    '/' -> v / rhs
                    else -> v % rhs
                }
            } else break
        }
        return v
    }

    private fun factor(): Int {
        return when (val t = next()) {
            is Token.Num -> t.value
            is Token.Op -> if (t.symbol == '-') -factor() else throw ParseException("bad op ${t.symbol}")
            Token.LParen -> {
                val v = expr()
                if (next() != Token.RParen) throw ParseException("expected )")
                v
            }
            Token.RParen -> throw ParseException("unexpected )")
        }
    }
}

fun evaluate(src: String): String = try {
    Parser(tokenize(src)).parse().toString()
} catch (e: ParseException) {
    "error: ${e.message}"
} catch (e: ArithmeticException) {
    "math error: ${e.message}"
}

fun main() {
    val inputs = listOf(
        "1 + 2 * 3",
        "(1 + 2) * 3",
        "10 / (5 - 5)",
        "-4 * (2 + 7) % 5",
        "2 * (3 + 4",
        "8 $ 2",
        "100 - 7 - 3",
        "((42))"
    )
    for (src in inputs) {
        println("$src = ${evaluate(src)}")
    }
    println(tokenize("3+4").size)
    println(tokenize("(9)"))
}
