// A tokenizer and recursive-descent calculator: char classes, when over chars, and a small error type.
sealed class Token {
    data class Num(val value: Long) : Token()
    data class Sym(val ch: Char) : Token()
    object End : Token()
}

class ParseError(msg: String, val pos: Int) : RuntimeException("$msg at $pos")

fun tokenize(src: String): List<Token> {
    val out = mutableListOf<Token>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> i++
            c.isDigit() -> {
                var v = 0L
                while (i < src.length && src[i].isDigit()) {
                    v = v * 10 + (src[i] - '0')
                    i++
                }
                out.add(Token.Num(v))
            }
            c in "+-*/()" -> {
                out.add(Token.Sym(c))
                i++
            }
            else -> throw ParseError("unexpected '$c'", i)
        }
    }
    out.add(Token.End)
    return out
}

class Parser(private val toks: List<Token>) {
    private var pos = 0

    private fun peek(): Token = toks[pos]

    private fun next(): Token = toks[pos++]

    fun parse(): Long {
        val v = expr()
        if (peek() != Token.End) throw ParseError("trailing input", pos)
        return v
    }

    private fun expr(): Long {
        var v = term()
        while (true) {
            val t = peek()
            if (t is Token.Sym && (t.ch == '+' || t.ch == '-')) {
                next()
                val r = term()
                v = if (t.ch == '+') v + r else v - r
            } else break
        }
        return v
    }

    private fun term(): Long {
        var v = factor()
        while (true) {
            val t = peek()
            if (t is Token.Sym && (t.ch == '*' || t.ch == '/')) {
                next()
                val r = factor()
                v = if (t.ch == '*') v * r else v / r
            } else break
        }
        return v
    }

    private fun factor(): Long = when (val t = next()) {
        is Token.Num -> t.value
        is Token.Sym -> if (t.ch == '(') {
            val v = expr()
            val close = next()
            if (close != Token.Sym(')')) throw ParseError("expected )", pos)
            v
        } else if (t.ch == '-') {
            -factor()
        } else {
            throw ParseError("bad symbol", pos)
        }
        Token.End -> throw ParseError("unexpected end", pos)
    }
}

fun calc(src: String): String = try {
    Parser(tokenize(src)).parse().toString()
} catch (e: ParseError) {
    "error: ${e.message}"
} catch (e: ArithmeticException) {
    "math: ${e.message}"
}

fun main() {
    println(tokenize("12+3").size)
    println(calc("1 + 2 * 3"))
    println(calc("(1 + 2) * 3"))
    println(calc("-(4 - 10) / 4"))
    println(calc("2 * (3 + 4) * 5"))
    println(calc("7 / (3 - 3)"))
    println(calc("4 $ 4"))
    println(calc("(1 + 2"))
    println(calc("1 2"))
    println(calc("99999999999 * 10"))
    println(Token.End == Token.End)
    println(Token.Num(5))
}
