sealed class Token {
    data class Num(val value: Double) : Token()
    data class Ident(val name: String) : Token()
    data class Op(val symbol: Char) : Token()
    object LParen : Token()
    object RParen : Token()
    override fun toString(): String = when (this) {
        is Num -> "Num($value)"
        is Ident -> "Ident($name)"
        is Op -> "Op($symbol)"
        LParen -> "("
        RParen -> ")"
    }
}

fun tokenize(src: String): List<Token> {
    val out = mutableListOf<Token>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> i++
            c.isDigit() || c == '.' -> {
                val start = i
                while (i < src.length && (src[i].isDigit() || src[i] == '.')) i++
                out += Token.Num(src.substring(start, i).toDouble())
            }
            c.isLetter() -> {
                val start = i
                while (i < src.length && src[i].isLetterOrDigit()) i++
                out += Token.Ident(src.substring(start, i))
            }
            c == '(' -> { out += Token.LParen; i++ }
            c == ')' -> { out += Token.RParen; i++ }
            c in "+-*/^" -> { out += Token.Op(c); i++ }
            else -> throw IllegalArgumentException("bad char '$c' at $i")
        }
    }
    return out
}

sealed interface Expr
data class Lit(val v: Double) : Expr
data class Var(val name: String) : Expr
data class Bin(val op: Char, val l: Expr, val r: Expr) : Expr
data class Neg(val e: Expr) : Expr

class Parser(private val toks: List<Token>) {
    private var pos = 0

    private fun peek(): Token? = toks.getOrNull(pos)

    private fun next(): Token = toks.getOrNull(pos++) ?: error("unexpected end")

    fun parse(): Expr {
        val e = expr()
        check(pos == toks.size) { "trailing tokens at $pos" }
        return e
    }

    private fun expr(): Expr {
        var left = term()
        while (true) {
            val t = peek()
            if (t is Token.Op && (t.symbol == '+' || t.symbol == '-')) {
                pos++
                left = Bin(t.symbol, left, term())
            } else return left
        }
    }

    private fun term(): Expr {
        var left = factor()
        while (true) {
            val t = peek() as? Token.Op ?: break
            if (t.symbol != '*' && t.symbol != '/') break
            pos++
            left = Bin(t.symbol, left, factor())
        }
        return left
    }

    private fun factor(): Expr {
        val base = unary()
        val t = peek()
        if (t is Token.Op && t.symbol == '^') {
            pos++
            return Bin('^', base, factor())
        }
        return base
    }

    private fun unary(): Expr {
        val t = peek()
        if (t is Token.Op && t.symbol == '-') {
            pos++
            return Neg(unary())
        }
        return primary()
    }

    private fun primary(): Expr = when (val t = next()) {
        is Token.Num -> Lit(t.value)
        is Token.Ident -> Var(t.name)
        Token.LParen -> {
            val inner = expr()
            val close = next()
            if (close != Token.RParen) throw IllegalStateException("expected )")
            inner
        }
        else -> throw IllegalStateException("unexpected $t")
    }
}

fun eval(e: Expr, env: Map<String, Double>): Double = when (e) {
    is Lit -> e.v
    is Var -> env[e.name] ?: throw NoSuchElementException("unbound ${e.name}")
    is Neg -> -eval(e.e, env)
    is Bin -> {
        val a = eval(e.l, env)
        val b = eval(e.r, env)
        when (e.op) {
            '+' -> a + b
            '-' -> a - b
            '*' -> a * b
            '/' -> if (b == 0.0) Double.NaN else a / b
            '^' -> Math.pow(a, b)
            else -> error("op ${e.op}")
        }
    }
}

fun show(e: Expr): String = when (e) {
    is Lit -> if (e.v == Math.floor(e.v)) e.v.toLong().toString() else e.v.toString()
    is Var -> e.name
    is Neg -> "(-${show(e.e)})"
    is Bin -> "(${show(e.l)} ${e.op} ${show(e.r)})"
}

fun depth(e: Expr): Int = when (e) {
    is Lit, is Var -> 1
    is Neg -> 1 + depth(e.e)
    is Bin -> 1 + maxOf(depth(e.l), depth(e.r))
}

fun main() {
    val env = mapOf("x" to 3.0, "y" to 0.5, "zero" to 0.0)
    val inputs = listOf(
        "1 + 2 * 3",
        "(1 + 2) * 3",
        "2 ^ 3 ^ 2",
        "-x * -(y + 1)",
        "x / zero",
        "10 - 4 - 3",
        "w + 1",
        "3 $ 4",
        "(2 + 3",
        "1.5 * 4 + x",
    )
    for (src in inputs) {
        try {
            val toks = tokenize(src)
            val ast = Parser(toks).parse()
            println("${show(ast)} depth=${depth(ast)} = ${eval(ast, env)}")
        } catch (e: RuntimeException) {
            println("error in '$src': ${e::class.simpleName}: ${e.message}")
        }
    }
    println(tokenize("a+(2)"))
    println(Token.LParen)
}
