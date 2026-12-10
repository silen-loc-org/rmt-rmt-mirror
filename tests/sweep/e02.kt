// A tiny expression parser and evaluator: a sealed tree, a lexer and a recursive-descent parser over
// Char tests, a custom exception with a position, and when over sealed and enum values.
class ParseException(message: String, val position: Int) : Exception("$message at $position")

sealed class Expr {
    data class Num(val value: Long) : Expr()
    data class Var(val name: String) : Expr()
    data class Bin(val op: Char, val left: Expr, val right: Expr) : Expr()
    data class Neg(val inner: Expr) : Expr()
}

enum class TokenKind { NUM, IDENT, OP, LPAREN, RPAREN, END }

data class Token(val kind: TokenKind, val text: String, val pos: Int)

class Lexer(private val src: String) {
    private var i = 0

    fun tokens(): List<Token> {
        val out = ArrayList<Token>()
        while (i < src.length) {
            val c = src[i]
            when {
                c.isWhitespace() -> i++
                c.isDigit() -> {
                    val start = i
                    while (i < src.length && src[i].isDigit()) i++
                    out.add(Token(TokenKind.NUM, src.substring(start, i), start))
                }
                c.isLetter() -> {
                    val start = i
                    while (i < src.length && src[i].isLetterOrDigit()) i++
                    out.add(Token(TokenKind.IDENT, src.substring(start, i), start))
                }
                c == '(' -> {
                    out.add(Token(TokenKind.LPAREN, "(", i))
                    i++
                }
                c == ')' -> {
                    out.add(Token(TokenKind.RPAREN, ")", i))
                    i++
                }
                c in "+-*/%" -> {
                    out.add(Token(TokenKind.OP, c.toString(), i))
                    i++
                }
                else -> throw ParseException("bad char '$c'", i)
            }
        }
        out.add(Token(TokenKind.END, "", src.length))
        return out
    }
}

class Parser(private val toks: List<Token>) {
    private var p = 0
    private fun peek(): Token = toks[p]
    private fun next(): Token = toks[p++]

    fun parse(): Expr {
        val e = expr()
        if (peek().kind != TokenKind.END) throw ParseException("trailing ${peek().text}", peek().pos)
        return e
    }

    private fun expr(): Expr {
        var left = term()
        while (peek().kind == TokenKind.OP && (peek().text == "+" || peek().text == "-")) {
            val op = next().text[0]
            left = Expr.Bin(op, left, term())
        }
        return left
    }

    private fun term(): Expr {
        var left = unary()
        while (peek().kind == TokenKind.OP && peek().text in listOf("*", "/", "%")) {
            val op = next().text[0]
            left = Expr.Bin(op, left, unary())
        }
        return left
    }

    private fun unary(): Expr {
        val t = peek()
        if (t.kind == TokenKind.OP && t.text == "-") {
            next()
            return Expr.Neg(unary())
        }
        return atom()
    }

    private fun atom(): Expr {
        val t = next()
        return when (t.kind) {
            TokenKind.NUM -> Expr.Num(t.text.toLong())
            TokenKind.IDENT -> Expr.Var(t.text)
            TokenKind.LPAREN -> {
                val inner = expr()
                if (next().kind != TokenKind.RPAREN) throw ParseException("expected )", t.pos)
                inner
            }
            else -> throw ParseException("unexpected ${t.kind}", t.pos)
        }
    }
}

fun eval(e: Expr, env: Map<String, Long>): Long = when (e) {
    is Expr.Num -> e.value
    is Expr.Var -> env[e.name] ?: throw ParseException("unbound ${e.name}", -1)
    is Expr.Neg -> -eval(e.inner, env)
    is Expr.Bin -> {
        val a = eval(e.left, env)
        val b = eval(e.right, env)
        when (e.op) {
            '+' -> a + b
            '-' -> a - b
            '*' -> a * b
            '/' -> a / b
            else -> a % b
        }
    }
}

fun show(e: Expr): String = when (e) {
    is Expr.Num -> e.value.toString()
    is Expr.Var -> e.name
    is Expr.Neg -> "(-${show(e.inner)})"
    is Expr.Bin -> "(${show(e.left)} ${e.op} ${show(e.right)})"
}

fun depth(e: Expr): Int = when (e) {
    is Expr.Num, is Expr.Var -> 1
    is Expr.Neg -> 1 + depth(e.inner)
    is Expr.Bin -> 1 + maxOf(depth(e.left), depth(e.right))
}

fun main() {
    val env = mapOf("x" to 7L, "y" to -3L, "zed" to 100L)
    val inputs = listOf(
        "1 + 2 * 3", "(1 + 2) * 3", "x * x - y", "-x % 4", "zed / (x - 7 + 1)",
        "2 * (3 + 4", "x + $", "q + 1", "10 - 4 - 3", "--5",
    )
    for (src in inputs) {
        try {
            val tree = Parser(Lexer(src).tokens()).parse()
            println("$src => ${show(tree)} depth=${depth(tree)}")
            println("  value=${eval(tree, env)}")
        } catch (e: ParseException) {
            println("$src !! ${e.message} (pos ${e.position})")
        } catch (e: ArithmeticException) {
            println("$src !! arithmetic ${e.message}")
        }
    }
    val tokens = Lexer("a1 + 22").tokens()
    println(tokens.map { "${it.kind}:${it.text}" })
    println(Expr.Bin('+', Expr.Num(1), Expr.Var("v")) == Expr.Bin('+', Expr.Num(1), Expr.Var("v")))
    println(Expr.Neg(Expr.Num(4)).copy(inner = Expr.Num(9)))
    println(eval(Parser(Lexer("(x + 1) * (y - 2)").tokens()).parse(), env))
}
